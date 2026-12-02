//! The editor's state, and the one way it changes.
//!
//! Everything that changes the document is a [`Command`]. The panel, the
//! mouse in the view and the MCP tools all make commands and hand them to
//! [`Editor::apply`], so each behaviour (settling a form, undo) is
//! written once and is the same from every direction.

pub mod materials;
pub mod saves;
pub mod scene;
pub mod stage;

use crate::editor::stage::stands;
use crate::text;
use brickwright_core::brick::shape::compose;
use brickwright_core::document::overlap;
use brickwright_core::document::{kept, microbricks, Document, Grid, Placed, Turn, CELLS, UPRIGHT};
use brickwright_core::form::{Form, UNPAINTED};
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Quat, Vec3};
use std::collections::{BTreeSet, HashMap};

/// The most documents kept for undo. A document is small, but an undo
/// history must not grow for ever.
const MOST_UNDO: usize = 200;

/// The gap left between a new form and the forms already on its grid, in
/// cells: 4 microbricks.
const GAP: i32 = 8;
/// How far above the ground a new form with dots under its feet is set
/// down, in cells: 8 microbricks, room for the dots to be seen and taken
/// hold of.
const LIFT: i32 = 16;

#[expect(
    clippy::large_enum_variant,
    reason = "made once for each thing the user does and never kept in bulk, so a form held in place costs nothing, where a Box would cost an allocation each time"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// A new form with its usual settings, by key. On `grid`, it is set
    /// down at `at` on that grid, or clear of the forms there if `at` is
    /// not given. With no grid, it gets a level grid of its own at `at`.
    Add {
        form: String,
        grid: Option<u32>,
        at: Option<[i32; 3]>,
    },
    Remove {
        id: u32,
    },
    /// One setting of a form, by key.
    Set {
        id: u32,
        key: String,
        value: i64,
    },
    /// Several settings of a form at once: the form as it is to be. It is
    /// settled once, so a note about one setting is not lost to the next.
    Shape {
        id: u32,
        form: Form,
    },
    /// A form's place on its grid. Refused where it would overlap another
    /// form on its grid (see `brickwright_core::document::overlap`).
    Move {
        id: u32,
        at: [i32; 3],
    },
    /// Several forms' places on their grids at once, as forms selected
    /// together are dragged: refused where one would overlap a form that
    /// is not moved with it, and never for meeting one that is.
    MoveMany(Vec<(u32, [i32; 3])>),
    /// A form turned on its grid by `by`, one of the game's 24
    /// orientations, about the middle of its box.
    Turn {
        id: u32,
        by: u8,
    },
    /// A form's orientation on its grid: one of the game's 24.
    Orient {
        id: u32,
        quarter: u8,
    },
    /// Which of its own axes a form is flipped along, as bits: 1 for x, 2
    /// for y, 4 for z.
    Fold {
        id: u32,
        flip: u8,
    },
    Paint {
        id: u32,
        colour: [u8; 4],
    },
    /// A form's material, as its place in the list export has of them.
    Material {
        id: u32,
        material: u8,
    },
    /// A grid's place in the world.
    MoveGrid {
        grid: u32,
        at: [f32; 3],
    },
    /// A grid's turn. Any turn at all: a grid is free.
    TurnGrid {
        grid: u32,
        turn: Turn,
    },
    /// A grid put back level: on the world's own grid.
    LevelGrid {
        grid: u32,
    },
    /// A form moved onto a grid of its own, where it stands: the new grid
    /// has the old one's place and turn, so nothing moves.
    OwnGrid {
        id: u32,
    },
    Select(Option<u32>),
    /// More forms selected with those that are: each of `ids` is added,
    /// or with `toggle` taken out if it was in.
    Choose {
        ids: Vec<u32>,
        toggle: bool,
    },
    /// The selected forms are kept for pasting: with `whole`, each one's
    /// whole grid.
    Copy {
        whole: bool,
    },
    /// What was copied is added beside where it was copied from.
    Paste,
    /// Another document's grids and forms are added to this one, where
    /// they stand: a file opened.
    Insert(Document),
    Undo,
    Redo,
    /// Another document in place of this one: a save opened.
    Open(Document),
}

/// A build ready to leave the editor: bricks on the world's grid, and
/// turned grids, each with its own bricks.
#[derive(Clone, Debug, Default)]
pub struct Build {
    pub bricks: Vec<Brick>,
    pub turned: Vec<Turned>,
    /// The forms it was built from, as a save's text: what the editor
    /// opens the file by. Empty for bricks that came from no forms.
    pub record: String,
}

/// A turned grid in a [`Build`]: its bricks as they stand on it, and how
/// its origin is placed and turned.
#[derive(Clone, Debug)]
pub struct Turned {
    pub at: [f32; 3],
    pub turn: Turn,
    /// The lowest point of its box in the world, in microbricks.
    pub foot: f32,
    pub bricks: Vec<Brick>,
}

impl Turned {
    /// The grid that a matrix stands in the world, with bricks on it.
    fn standing(stands: Mat4, bricks: Vec<Brick>) -> Turned {
        let (_, turn, at) = stands.to_scale_rotation_translation();
        // The lowest corner of its bricks' box, as it stands.
        let ends = |pick: fn(&Brick) -> [i32; 3], best: fn(i32, i32) -> i32| {
            let all = bricks.iter().map(pick);
            all.reduce(|a, b| [0, 1, 2].map(|i| best(a[i], b[i]))).unwrap_or([0; 3])
        };
        let (low, high) = (ends(|b| b.min, i32::min), ends(Brick::max, i32::max));
        let corner = |c: usize| {
            let on_grid = [0, 1, 2].map(|a| if c >> a & 1 == 1 { high[a] } else { low[a] } as f32);
            stands.transform_point3(Vec3::from(on_grid)).z
        };
        let foot = (0..8).map(corner).fold(f32::INFINITY, f32::min);
        Turned { at: at.to_array(), turn: turn.to_array(), foot, bricks }
    }

    /// What grids that can be one grid have in common: the turn, and
    /// where the lattice lies, which is the origin's place in the grid's
    /// own frame, in cells, less its whole cells. Both are held to a
    /// thousandth, so that grids a hair apart are still alike.
    fn lattice(&self) -> ([i32; 4], [i32; 3]) {
        let turn = Quat::from_array(self.turn);
        // A turn and its negative are the one turn.
        let turn = if turn.w < 0.0 { -turn } else { turn };
        let own = turn.inverse() * Vec3::from(self.at) * CELLS as f32;
        let held = |v: f32| (v * 1000.0).round() as i32;
        (turn.to_array().map(held), (own - own.round()).to_array().map(|v| held(v).rem_euclid(1000)))
    }
}

impl Build {
    /// A build of bricks on the world's grid alone.
    pub fn of(bricks: Vec<Brick>) -> Build {
        Build { bricks, ..Build::default() }
    }

    /// How many bricks it has in all.
    pub fn len(&self) -> usize {
        self.bricks.len() + self.turned.iter().map(|turned| turned.bricks.len()).sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The build with its grids that are alike made one. Grids are alike
    /// if they are turned the same and their lattices lie on each other:
    /// a brick of one is then a brick of the other, some whole number of
    /// cells along. The game is given fewer grids, each of more
    /// bricks. Each grid is looked up by what it has in common with its
    /// like, so the work grows with the number of grids and no faster.
    fn merged(mut self) -> Build {
        let mut kept: Vec<Turned> = Vec::new();
        let mut known: HashMap<([i32; 4], [i32; 3]), usize> = HashMap::new();
        for turned in self.turned {
            let Some(&first) = known.get(&turned.lattice()) else {
                known.insert(turned.lattice(), kept.len());
                kept.push(turned);
                continue;
            };
            let into = &mut kept[first];
            // How far along the first grid's lattice this one's origin
            // is, in cells.
            let back = Quat::from_array(into.turn).inverse();
            let along = (back * (Vec3::from(turned.at) - Vec3::from(into.at)) * CELLS as f32).round();
            let along = along.to_array().map(|v| v as i32);
            into.bricks.extend(
                turned
                    .bricks
                    .into_iter()
                    .map(|brick| Brick { min: [0, 1, 2].map(|a| brick.min[a] + along[a]), ..brick }),
            );
            into.foot = into.foot.min(turned.foot);
        }
        self.turned = kept;
        self
    }
}

#[derive(Default)]
pub struct Editor {
    pub document: Document,
    /// The form whose settings the panel shows and whose dots the view
    /// does.
    pub selected: Option<u32>,
    /// The other forms selected with it. A form that is gone may linger
    /// here: [`Editor::chosen`] leaves it out.
    also: BTreeSet<u32>,
    /// What was copied: each grid as it stood, with the forms copied from
    /// it, and whether whole grids were copied.
    copied: (Vec<(Grid, Vec<Placed>)>, bool),
    /// Bricks shown with the document but not part of it: a raw brick file
    /// or a test scene from the launch arguments.
    pub backdrop: Vec<Brick>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// What each form starts as when it is added, and how its picture is
    /// taken (see [`crate::panel::previews`]).
    pub previews: crate::panel::previews::Previews,
}

impl Editor {
    /// An editor that starts with a document and a backdrop, and nothing
    /// to undo.
    pub fn new(document: Document, backdrop: Vec<Brick>) -> Editor {
        // The first form starts selected, so its settings are there to see.
        let selected = document.forms().first().map(|placed| placed.id);
        Editor { document, backdrop, selected, ..Default::default() }
    }

    pub fn selected(&self) -> Option<&Placed> {
        self.selected.and_then(|id| self.document.get(id))
    }

    /// Every form that is selected.
    pub fn chosen(&self) -> BTreeSet<u32> {
        let all = self.also.iter().copied().chain(self.selected);
        all.filter(|id| self.document.get(*id).is_some()).collect()
    }

    /// What selecting a form selects: the form, or where whole grids are
    /// worked on, every form on its grid.
    pub fn group(&self, id: u32, whole: bool) -> Vec<u32> {
        match self.document.get(id).filter(|_| whole) {
            Some(placed) => self.document.on_grid(placed.grid).map(|placed| placed.id).collect(),
            None => vec![id],
        }
    }

    /// What a click on form `id`, or on nothing, selects: the one rule for
    /// a click in the view and a click on a row of the panel's Grids list.
    /// With `more` (Shift held, or the Multi-select tool on), the form is
    /// added to the selection, or taken out if it was in; a click on
    /// nothing then leaves the selection as it is. Without, the form alone
    /// is selected, or nothing is. Where whole grids are worked on, a form
    /// stands for every form on its grid (see [`Editor::group`]).
    pub fn click(&mut self, id: Option<u32>, more: bool, whole: bool) {
        let command = match id.map(|id| self.group(id, whole)) {
            Some(ids) if more => Command::Choose { ids, toggle: true },
            None if more => return,
            _ => Command::Select(id),
        };
        // Selecting is never refused.
        let _ = self.apply(command);
        // A whole grid: the rest of its forms with the one clicked.
        if let Some(ids) = id.filter(|_| !more && whole).map(|id| self.group(id, true)) {
            let _ = self.apply(Command::Choose { ids, toggle: false });
        }
    }

    /// The selected forms alone, as they go to the game.
    pub fn build_chosen(&self) -> Build {
        let chosen = self.chosen();
        let mut document = self.document.clone();
        let others: Vec<u32> = document.forms().iter().map(|placed| placed.id).collect();
        for id in others.into_iter().filter(|id| !chosen.contains(id)) {
            document.remove(id);
        }
        Editor::built(&document, Vec::new())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What is exported: the backdrop's bricks and the level grids' on the
    /// world's grid, and each turned grid with its own. A form's parts
    /// are each a turned grid too. Grids that are alike are made one.
    pub fn build(&self) -> Build {
        Editor::built(&self.document, self.backdrop.clone())
    }

    fn built(document: &Document, mut bricks: Vec<Brick>) -> Build {
        bricks.extend(document.bricks());
        let grids = document
            .grids()
            .iter()
            .filter(|grid| !grid.is_level())
            .map(|grid| Turned::standing(stands(grid, [0; 3], None), document.grid_bricks(grid.id)));
        let parts = document.forms().iter().flat_map(|placed| {
            let grid = *document.grid(placed.grid).expect("a form's grid is there");
            let standing = move |(frame, bricks)| Turned::standing(stands(&grid, placed.at, Some(&frame)), bricks);
            placed.parts().into_iter().map(standing)
        });
        // A grid with no bricks, as a form of parts alone leaves its own,
        // is not a grid of the game's.
        let turned = grids.chain(parts).filter(|turned| !turned.bricks.is_empty()).collect();
        let record = crate::editor::saves::to_json(document).to_string();
        Build { bricks, turned, record }.merged()
    }

    /// Carries out a command as one step of undo. Returns the id of a form
    /// added, or says in words why the command could not be done.
    pub fn apply(&mut self, command: Command) -> Result<Option<u32>, String> {
        self.change(command, true)
    }

    /// Carries out a command as part of the step before it: the next value
    /// of a slider still being dragged. One undo then takes back the whole
    /// drag.
    pub fn apply_more(&mut self, command: Command) -> Result<Option<u32>, String> {
        self.change(command, false)
    }

    /// Does `work`, and if it fails puts everything back as it was: the
    /// forms, the selection and the history. For a request made
    /// of several commands, which must do all it was asked or nothing.
    pub fn all_or_nothing<T>(&mut self, work: impl FnOnce(&mut Editor) -> Result<T, String>) -> Result<T, String> {
        let kept = (self.document.clone(), self.selected, self.undo.clone(), self.redo.clone());
        let done = work(self);
        if done.is_err() {
            (self.document, self.selected, self.undo, self.redo) = kept;
        }
        done
    }

    /// Carries out a command as a step of undo, or as part of the step
    /// before it.
    pub fn change_as(&mut self, command: Command, step: bool) -> Result<Option<u32>, String> {
        self.change(command, step)
    }

    fn change(&mut self, command: Command, step: bool) -> Result<Option<u32>, String> {
        let before = self.document.clone();
        let missing = |id: u32| text::words!("editor", "no_form", id = id);
        let no_grid = |grid: u32| text::words!("editor", "no_grid", grid = grid);
        let mut added = None;
        match command {
            Command::Select(id) => {
                self.selected = id.filter(|id| self.document.get(*id).is_some());
                self.also.clear();
                return Ok(None);
            },
            Command::Choose { ids, toggle } => {
                let mut chosen = self.chosen();
                for id in ids.iter().filter(|id| self.document.get(**id).is_some()) {
                    if !(toggle && chosen.remove(id)) {
                        chosen.insert(*id);
                    }
                }
                // The panel shows the last form chosen, or failing that
                // one that still is.
                let last = ids.iter().rev().find(|id| chosen.contains(id));
                self.selected = last.or(chosen.iter().next_back()).copied();
                self.also = chosen;
                return Ok(None);
            },
            Command::Copy { whole } => {
                let chosen = self.chosen();
                let of = |grid: &Grid| -> Vec<Placed> {
                    let on = self.document.on_grid(grid.id);
                    on.filter(|placed| whole || chosen.contains(&placed.id)).copied().collect()
                };
                let touched = |grid: &&Grid| self.document.on_grid(grid.id).any(|placed| chosen.contains(&placed.id));
                let grids = self.document.grids().iter().filter(touched);
                self.copied = (grids.map(|grid| (*grid, of(grid))).collect(), whole);
                return Ok(None);
            },
            command @ (Command::Paste | Command::Insert(_)) => {
                // A document comes in whole, grid by grid, where it stands.
                // What was copied goes beside where it was copied from.
                let (copied, whole, beside) = match command {
                    Command::Insert(other) => {
                        let on = |grid: &Grid| other.on_grid(grid.id).copied().collect();
                        (other.grids().iter().map(|grid| (*grid, on(grid))).collect(), true, 0)
                    },
                    _ => (self.copied.0.clone(), self.copied.1, 1),
                };
                // Along x, with a gap, by an even number of cells: whole
                // microbricks, so that each copy stands on the lattice its
                // form stood on, half a microbrick over if it was.
                let ends = copied.iter().flat_map(|(_, forms)| forms).map(|placed| {
                    let (low, high) = placed.bounds();
                    (low[0] + placed.at[0], high[0] + placed.at[0])
                });
                let Some((low, high)) = ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
                    return Ok(None);
                };
                let span = high - low;
                let along = (span + span.rem_euclid(CELLS) + GAP) * beside;
                let mut pasted = BTreeSet::new();
                for (grid, forms) in copied {
                    // Forms go on the grid they came from, if it is still
                    // there. A whole grid is a new grid beside the old.
                    let own = self.document.grid(grid.id).filter(|_| !whole).map(|grid| grid.id);
                    let (on, aside) = own.map_or_else(
                        || {
                            let at = [grid.at[0] + microbricks(along), grid.at[1], grid.at[2]];
                            (self.document.add_grid(at, grid.turn), 0)
                        },
                        |on| (on, along),
                    );
                    for placed in forms {
                        let at = [placed.at[0] + aside, placed.at[1], placed.at[2]];
                        let Some(id) = self.document.add(placed.form, on, at, placed.colour) else {
                            self.document = before;
                            return Err(text::words!("editor", "full"));
                        };
                        self.document.change(id, |new| {
                            (new.quarter, new.flip, new.material) = (placed.quarter, placed.flip, placed.material)
                        });
                        pasted.insert(id);
                    }
                }
                // Set down where others are, it stands on top of them.
                pasted.iter().for_each(|id| overlap::raise_clear(&mut self.document, *id));
                // What was pasted is selected, to be moved where it is wanted.
                self.selected = pasted.iter().next_back().copied();
                self.also = pasted;
            },
            Command::Undo | Command::Redo => {
                let (from, to) = if command == Command::Undo {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                let Some(document) = from.pop() else { return Ok(None) };
                to.push(std::mem::replace(&mut self.document, document));
                self.selected = self.selected.filter(|id| self.document.get(*id).is_some());
                return Ok(None);
            },
            Command::Open(document) => {
                self.document = document;
                self.selected = None;
            },
            Command::Add { form, grid, at } => {
                let made = self
                    .previews
                    .form(&form)
                    .ok_or_else(|| text::words!("editor", "not_a_form", form = form, forms = Form::KEYS.join(", ")))?;
                // A form with dots under its feet is set down above the
                // ground, which would hide them.
                let under = made.handles().iter().any(|dot| dot.aside.is_some() && dot.axis == 2 && !dot.high);
                let lift = if under && at.is_none() { LIFT } else { 0 };
                let (grid, at) = match grid {
                    Some(grid) => {
                        let bounds = self.document.grid_bounds(grid).ok_or_else(|| no_grid(grid))?;
                        // Beside what is on the grid, along x, with a gap:
                        // the form's own box is in microbricks.
                        let clear = [bounds.1[0] + GAP - made.bounds().0[0] * CELLS, 0, lift];
                        (grid, at.unwrap_or(clear))
                    },
                    None => {
                        let at = at.unwrap_or([0; 3]).map(microbricks);
                        (self.document.add_grid(at, UPRIGHT), [0, 0, lift])
                    },
                };
                let id = self.document.add(made, grid, at, UNPAINTED).ok_or_else(|| text::words!("editor", "full"))?;
                // Set down where others are, it stands on top of them.
                overlap::raise_clear(&mut self.document, id);
                (self.selected, self.also) = (Some(id), BTreeSet::new());
                added = Some(id);
            },
            Command::Remove { id } => {
                if !self.document.remove(id) {
                    return Err(missing(id));
                }
                self.selected = self.selected.filter(|selected| *selected != id);
            },
            Command::Shape { id, form } => {
                // The form stays resting where it was: a new shape whose
                // foot is higher or lower in its own frame, as a bell's
                // is than a vase's, would else float or sink.
                let foot = |document: &Document| document.get(id).map(|placed| placed.bounds().0[2]);
                let was = foot(&self.document).ok_or_else(|| missing(id))?;
                self.document.change(id, |placed| placed.form = form);
                let now = foot(&self.document).unwrap_or(was);
                self.document.change(id, |placed| placed.at[2] += was - now);
                overlap::push_away(&mut self.document, id);
            },
            Command::Set { id, key, value } => {
                let form = self.document.get(id).ok_or_else(|| missing(id))?.form;
                let index = form.index(&key).ok_or_else(|| no_setting(&form, &key))?;
                let mut changed = form;
                changed.set(index, value);
                // A band's section rounded, by its Cross-Section, is round
                // only as deep as it is thick: its depth is made its
                // thickness. Made square again, its depth is what the form
                // starts as. A band of a microbrick's depth, as a path
                // starts, would show no rounding at all.
                let profile = |form: &Form| form.index("profile").map(|at| form.get(at));
                let (depth, thick) = (form.index("depth"), form.index("thickness"));
                if let (Some(depth), Some(thick), true) = (depth, thick, profile(&changed) != profile(&form)) {
                    let square = profile(&changed) == Some(brickwright_core::form::profile::NONE);
                    let start = self.previews.form(form.key()).map_or(form.get(depth), |start| start.get(depth));
                    changed.set(depth, if square { start } else { changed.get(thick) });
                }
                self.document.change(id, |placed| placed.form = changed);
                overlap::push_away(&mut self.document, id);
            },
            command @ (Command::Move { .. } | Command::MoveMany(_)) => {
                let moves = match command {
                    Command::Move { id, at } => vec![(id, at)],
                    Command::MoveMany(moves) => moves,
                    _ => unreachable!("matched above"),
                };
                for &(id, at) in &moves {
                    if self.document.change(id, |placed| placed.at = at).is_none() {
                        self.document = before;
                        return Err(missing(id));
                    }
                }
                let ids: Vec<u32> = moves.iter().map(|(id, _)| *id).collect();
                if ids.iter().any(|id| overlap::clash(&self.document, *id, &ids).is_some()) {
                    self.document = before;
                    return Err(text::words!("editor", "overlap"));
                }
            },
            Command::Turn { id, by } => {
                // A form turns about the middle of its box, not about its
                // origin, so it stays where it stands. Its box is whole
                // microbricks, an even number of cells, so its middle is
                // on a cell and the form turns exactly about it.
                let turn = |placed: &mut Placed| {
                    let (low, high) = placed.bounds();
                    placed.quarter = compose(placed.quarter, by);
                    let (new_low, new_high) = placed.bounds();
                    for a in 0..3 {
                        placed.at[a] += (low[a] + high[a] - new_low[a] - new_high[a]) / 2;
                    }
                };
                self.document.change(id, turn).ok_or_else(|| missing(id))?;
                overlap::push_away(&mut self.document, id);
            },
            Command::Orient { id, quarter } => {
                self.document.change(id, |placed| placed.quarter = quarter).ok_or_else(|| missing(id))?;
                overlap::push_away(&mut self.document, id);
            },
            Command::Fold { id, flip } => {
                let fold = |placed: &mut Placed| placed.flip = flip;
                self.document.change(id, fold).ok_or_else(|| missing(id))?;
                overlap::push_away(&mut self.document, id);
            },
            Command::Paint { id, colour } => {
                self.document.change(id, |placed| placed.colour = colour).ok_or_else(|| missing(id))?;
            },
            Command::Material { id, material } => {
                self.document.change(id, |placed| placed.material = material).ok_or_else(|| missing(id))?;
            },
            Command::MoveGrid { grid, at } => {
                if !self.document.change_grid(grid, |g| g.at = at) {
                    return Err(no_grid(grid));
                }
            },
            Command::TurnGrid { grid, turn } => {
                if !self.document.change_grid(grid, |g| g.turn = turn) {
                    return Err(no_grid(grid));
                }
            },
            Command::LevelGrid { grid } => {
                // A grid is turned about the middle of what is on it, and
                // is levelled about it too: the middle stays where it is.
                // Levelled about its origin, a grid that was turned would
                // be left wherever the turning had carried its origin,
                // which is off the ground it stood on.
                let was = *self.document.grid(grid).ok_or_else(|| no_grid(grid))?;
                let middle = self.document.grid_bounds(grid).map(|(low, high)| {
                    let local: [f32; 3] = std::array::from_fn(|a| (microbricks(low[a]) + microbricks(high[a])) / 2.0);
                    (local, was.in_world(local))
                });
                // On the world's cells: the world's own grid again.
                self.document.change_grid(grid, |g| {
                    g.turn = UPRIGHT;
                    if let Some((local, world)) = middle {
                        g.at = std::array::from_fn(|a| world[a] - local[a]);
                    }
                    g.at = kept(UPRIGHT, g.at);
                });
            },
            Command::OwnGrid { id } => {
                let placed = *self.document.get(id).ok_or_else(|| missing(id))?;
                let old = *self.document.grid(placed.grid).expect("a form's grid is there");
                if self.document.on_grid(old.id).count() > 1 {
                    let new = self.document.add_grid(old.at, old.turn);
                    self.document.change(id, |placed| placed.grid = new);
                }
            },
        }
        if step && self.document != before {
            self.undo.push(before);
            if self.undo.len() > MOST_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        Ok(added)
    }
}

/// Why a form has no setting `key`, with the settings it has: the same
/// from the panel's commands and the MCP tools.
pub fn no_setting(form: &Form, key: &str) -> String {
    let keys: Vec<&str> = form.settings().iter().map(|s| s.key).collect();
    text::words!("editor", "no_setting", form = form.key(), key = key, settings = keys.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::brick::shape::quarter;

    /// Adds a form: on a grid of its own, or on `grid`.
    fn add(editor: &mut Editor, form: &str, grid: Option<u32>) -> u32 {
        editor.apply(Command::Add { form: form.into(), grid, at: None }).unwrap().unwrap()
    }

    fn set(id: u32, key: &str, value: i64) -> Command {
        Command::Set { id, key: key.into(), value }
    }

    /// A band's Cross-Section rounded makes it as deep as it is thick, and
    /// made square again it is as deep as it starts: a path, which starts
    /// a microbrick deep, would show no rounding otherwise.
    #[test]
    fn a_rounded_band_is_as_deep_as_it_is_thick() {
        for key in ["spline", "bezier", "arch", "circle"] {
            let mut editor = Editor::default();
            let id = add(&mut editor, key, None);
            let get = |editor: &Editor, name: &str| {
                let form = editor.document.get(id).unwrap().form;
                form.get(form.index(name).unwrap())
            };
            let (thick, deep) = (get(&editor, "thickness"), get(&editor, "depth"));
            for profile in [1, 2] {
                editor.apply(set(id, "profile", profile)).unwrap();
                assert_eq!(get(&editor, "depth"), get(&editor, "thickness"), "{key} {profile}");
                assert_eq!(get(&editor, "thickness"), thick.max(3), "{key}");
            }
            editor.apply(set(id, "profile", 0)).unwrap();
            assert_eq!((get(&editor, "thickness"), get(&editor, "depth")), (thick.max(3), deep), "{key}");
        }
    }

    /// A form given a new shape stays resting where it was. A revolve is
    /// added as a vase, whose foot is 2 above its own origin; made a bell,
    /// whose foot is at its origin, it is on the ground as the vase was.
    #[test]
    fn a_new_shape_rests_where_the_old_one_did() {
        use brickwright_core::form::{revolve::PRESETS, Form};
        let mut editor = Editor::default();
        let id = add(&mut editor, "revolve", None);
        let foot = |editor: &Editor| {
            let placed = editor.document.get(id).unwrap();
            (placed.at[2] + placed.bounds().0[2], placed.bounds().0[2])
        };
        let (rests, own) = foot(&editor);
        let Form::Revolve(vase) = editor.document.get(id).unwrap().form else { panic!() };
        let bell = PRESETS.iter().find(|preset| preset.0 == "bell").unwrap().1;
        editor.apply(Command::Shape { id, form: Form::Revolve(vase.preset(bell)) }).unwrap();
        assert_ne!(foot(&editor).1, own, "a bell's foot is not where a vase's is");
        assert_eq!(foot(&editor).0, rests);
    }

    /// Two pyramids on triangles, a whole number of microbricks apart
    /// along x, are twelve grids: for each side of each, a face and a
    /// triangle of the floor. The parts of the two sides that lie along x
    /// are turned alike and their microbricks line up, so the two faces
    /// go to the game as one grid and the two floors as another. The
    /// other sides lie across x, where a whole microbrick along x is no
    /// whole number on their own grids.
    #[test]
    fn grids_that_are_alike_are_made_one() {
        let mut editor = Editor::default();
        // On a triangle, 24 wide and 16 high, with its floor.
        let size = |editor: &mut Editor, id: u32| {
            for (key, value) in [("kind", 1), ("width", 24), ("height", 16), ("hollow", 0)] {
                editor.apply(set(id, key, value)).unwrap();
            }
        };
        let first = add(&mut editor, "pyramid", None);
        size(&mut editor, first);
        let one = editor.build();
        assert_eq!((one.bricks.len(), one.turned.len(), one.len()), (0, 6, 12));
        let second = add(&mut editor, "pyramid", Some(0));
        size(&mut editor, second);
        let two = editor.build();
        assert_eq!((two.turned.len(), two.len()), (10, 24), "no brick lost");
        let sizes: Vec<usize> = two.turned.iter().map(|grid| grid.bricks.len()).collect();
        assert_eq!(sizes.iter().filter(|size| **size == 4).count(), 2, "{sizes:?}");
        // A merged grid's bricks are where they were: the second form's
        // are as far along the first's lattice as the forms are apart.
        let apart = editor.document.get(second).unwrap().at[0];
        let merged = two.turned.iter().find(|grid| grid.bricks.len() == 4).unwrap();
        let mut lows: Vec<i32> = merged.bricks.iter().map(|brick| brick.min[0]).collect();
        lows.sort();
        assert_eq!(lows[2] - lows[0], apart, "{lows:?}");
        // Half a microbrick off, the lattices no longer lie on each other.
        let grid = editor.document.get(first).unwrap().grid;
        editor.apply(Command::OwnGrid { id: second }).unwrap();
        let own = editor.document.get(second).unwrap().grid;
        assert_ne!(grid, own);
        editor.apply(Command::TurnGrid { grid: own, turn: [0.0, 0.0, 0.1, 0.995] }).unwrap();
        assert_eq!(editor.build().turned.len(), 12);
    }

    /// Forms are selected together, copied and pasted: within a grid the
    /// copies go on the grids the forms came from, and for whole grids
    /// each grid is copied with everything on it.
    #[test]
    fn selected_forms_are_copied_and_pasted() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let arch = add(&mut editor, "arch", Some(0));
        let circle = add(&mut editor, "circle", None);
        editor.apply(set(arch, "span", 20)).unwrap();
        // One of the two on the first grid, and the one on the second.
        editor.apply(Command::Select(Some(arch))).unwrap();
        editor.apply(Command::Choose { ids: vec![circle], toggle: true }).unwrap();
        assert_eq!(editor.chosen().into_iter().collect::<Vec<_>>(), [arch, circle]);
        assert_eq!(editor.build_chosen().len(), editor.build().len() - 1, "all but the cube");
        editor.apply(Command::Copy { whole: false }).unwrap();
        editor.apply(Command::Paste).unwrap();
        let pasted: Vec<Placed> = editor.chosen().iter().map(|id| *editor.document.get(*id).unwrap()).collect();
        let was = |id: u32| *editor.document.get(id).unwrap();
        assert_eq!(pasted.len(), 2);
        assert_eq!((pasted[0].form, pasted[0].grid), (was(arch).form, was(arch).grid));
        assert_eq!((pasted[1].form, pasted[1].grid), (was(circle).form, was(circle).grid));
        assert!(pasted[0].at[0] > was(arch).at[0], "beside what was copied");
        assert_eq!((editor.document.forms().len(), editor.document.grids().len()), (5, 2));
        // One undo takes the whole paste back.
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.forms().len(), 3);
        // Chosen again, a form is let go; the panel shows one still chosen.
        editor.apply(Command::Select(Some(arch))).unwrap();
        editor.apply(Command::Choose { ids: vec![circle], toggle: true }).unwrap();
        editor.apply(Command::Choose { ids: vec![circle], toggle: true }).unwrap();
        assert_eq!((editor.chosen().len(), editor.selected), (1, Some(arch)));
        // A whole grid: the cube comes with the arch, on a new grid.
        assert_eq!(editor.group(arch, true), [cube, arch]);
        editor.apply(Command::Copy { whole: true }).unwrap();
        editor.apply(Command::Paste).unwrap();
        assert_eq!((editor.document.forms().len(), editor.document.grids().len()), (5, 3));
        assert_eq!(editor.chosen().len(), 2);
        // A form that is gone is selected no more.
        let gone = editor.selected.unwrap();
        editor.apply(Command::Remove { id: gone }).unwrap();
        assert_eq!(editor.chosen().len(), 1);
    }

    /// Copies pasted beside what was copied keep each form's place on its
    /// lattice: moved along x by whole microbricks, an even number of
    /// cells, so a form half a microbrick over stays half a microbrick
    /// over, and the copies stand apart as the forms did. So do the forms
    /// of a whole grid pasted as a new grid.
    #[test]
    fn copies_keep_their_forms_half_offsets() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let arch = add(&mut editor, "arch", Some(0));
        // Apart by an odd number of cells along each axis, and so is the
        // span from the cube's low side to the arch's high one.
        editor.apply(Command::Move { id: cube, at: [1, 0, 1] }).unwrap();
        editor.apply(Command::Move { id: arch, at: [120, -3, 0] }).unwrap();
        let (low, high) = (editor.document.get(cube).unwrap(), editor.document.get(arch).unwrap());
        assert_eq!((high.bounds().1[0] + high.at[0] - low.bounds().0[0] - low.at[0]) % 2, 1, "an odd span");
        for whole in [false, true] {
            editor.apply(Command::Choose { ids: vec![cube, arch], toggle: false }).unwrap();
            editor.apply(Command::Copy { whole }).unwrap();
            editor.apply(Command::Paste).unwrap();
            let copies: Vec<Placed> = editor.chosen().iter().map(|id| *editor.document.get(*id).unwrap()).collect();
            let grid_x = |placed: &Placed| editor.document.grid(placed.grid).unwrap().at[0];
            let was = [cube, arch].map(|id| *editor.document.get(id).unwrap());
            for (copy, was) in copies.iter().zip(&was) {
                // Where the copy stands in the world, in cells along x.
                let along = copy.at[0] - was.at[0] + 2 * (grid_x(copy) - grid_x(was)) as i32;
                assert!(along > 0 && along % CELLS == 0, "moved {along} cells, whole {whole}");
                assert_eq!(&copy.at[1..], &was.at[1..], "and not across or up, whole {whole}");
            }
            editor.apply(Command::Undo).unwrap();
        }
    }

    #[test]
    fn undo_and_redo_walk_the_documents_history() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let started = editor.document.get(cube).unwrap().form.get(0);
        editor.apply(set(cube, "width", 40)).unwrap();
        editor.apply(Command::Move { id: cube, at: [5, 6, 7] }).unwrap();
        let end = editor.document.clone();

        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().at, [0; 3]);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), started);
        editor.apply(Command::Undo).unwrap();
        assert!(editor.document.forms().is_empty() && !editor.can_undo());
        assert_eq!(editor.selected, None, "a form that is gone is not selected");
        for _ in 0..3 {
            editor.apply(Command::Redo).unwrap();
        }
        assert_eq!(editor.document, end);
        // A new change after an undo drops what could have been redone.
        editor.apply(Command::Undo).unwrap();
        editor.apply(set(cube, "depth", 3)).unwrap();
        assert!(!editor.can_redo());
    }

    #[test]
    fn a_drag_is_one_step_of_undo() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let started = editor.document.get(cube).unwrap().form.get(0);
        editor.apply(set(cube, "width", started + 1)).unwrap();
        for width in started + 2..60 {
            editor.apply_more(set(cube, "width", width)).unwrap();
        }
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 59);
        editor.apply(Command::Undo).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), started);
    }

    #[test]
    fn a_change_that_changes_nothing_is_no_step() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let started = editor.document.get(cube).unwrap().form.get(0);
        editor.apply(set(cube, "width", started)).unwrap();
        editor.apply(Command::Select(Some(cube))).unwrap();
        editor.apply(Command::Undo).unwrap();
        assert!(editor.document.forms().is_empty(), "the one step was adding the cube");
    }

    #[test]
    fn a_form_added_to_a_grid_is_set_down_clear_of_the_others_on_it() {
        let mut editor = Editor::default();
        let first = add(&mut editor, "cube", None);
        let grid = editor.document.get(first).unwrap().grid;
        let second = add(&mut editor, "circle", Some(grid));
        let third = add(&mut editor, "cube", None);
        let placed = |id: u32| *editor.document.get(id).unwrap();
        assert_eq!(placed(second).grid, grid);
        assert_ne!(placed(third).grid, grid, "with no grid named, a grid of its own");
        // The two on one grid do not overlap along x.
        let ends = |id: u32| {
            let (low, high) = placed(id).bounds();
            (low[0] + placed(id).at[0], high[0] + placed(id).at[0])
        };
        assert!(ends(second).0 >= ends(first).1 + GAP, "{:?} then {:?}", ends(first), ends(second));
    }

    #[test]
    fn grids_turn_freely_level_out_and_split() {
        let mut editor = Editor::default();
        let first = add(&mut editor, "cube", None);
        let grid = editor.document.get(first).unwrap().grid;
        let second = add(&mut editor, "cube", Some(grid));
        // Any turn at all, and any place once turned.
        let turn = [0.1, 0.2, 0.3, 0.927];
        editor.apply(Command::TurnGrid { grid, turn }).unwrap();
        editor.apply(Command::MoveGrid { grid, at: [1.25, -7.5, 3.125] }).unwrap();
        let turned = *editor.document.grid(grid).unwrap();
        assert!(!turned.is_level() && turned.at == [1.25, -7.5, 3.125]);
        let build = editor.build();
        assert_eq!((build.bricks.len(), build.turned.len()), (0, 1), "both forms go on the one turned grid");
        assert_eq!(build.turned[0].bricks.len(), 2);

        // A form given a grid of its own stays where it stands.
        editor.apply(Command::OwnGrid { id: second }).unwrap();
        let own = editor.document.get(second).unwrap().grid;
        assert_ne!(own, grid);
        assert_eq!(
            (editor.document.grid(own).unwrap().at, editor.document.grid(own).unwrap().turn),
            (turned.at, turned.turn)
        );
        editor.apply(Command::OwnGrid { id: second }).unwrap();
        assert_eq!(editor.document.get(second).unwrap().grid, own, "alone on its grid already");

        // A grid turned about the middle of what is on it and then levelled
        // is back where it stood: on the ground, not above it.
        let mut stood = Editor::default();
        let cube = add(&mut stood, "cube", None);
        let home = stood.document.get(cube).unwrap().grid;
        let before = *stood.document.grid(home).unwrap();
        let (low, high) = stood.document.grid_bounds(home).unwrap();
        let middle: [f32; 3] = std::array::from_fn(|a| (microbricks(low[a]) + microbricks(high[a])) / 2.0);
        let turn = [0.6, 0.0, 0.0, 0.8];
        stood.apply(Command::TurnGrid { grid: home, turn }).unwrap();
        let tilted = *stood.document.grid(home).unwrap();
        // As the rings do: moved so that the middle stays.
        let carried = tilted.in_world(middle);
        let at = std::array::from_fn(|a| tilted.at[a] + middle[a] - carried[a]);
        stood.apply(Command::MoveGrid { grid: home, at }).unwrap();
        stood.apply(Command::LevelGrid { grid: home }).unwrap();
        assert_eq!(*stood.document.grid(home).unwrap(), before);

        // Levelled, a grid is the world's again, on the world's cells.
        editor.apply(Command::LevelGrid { grid }).unwrap();
        let level = *editor.document.grid(grid).unwrap();
        assert!(level.is_level() && level.at.iter().all(|v| (v * CELLS as f32).fract() == 0.0), "{level:?}");
        assert_eq!(editor.build().bricks.len(), 1);
    }

    #[test]
    fn a_form_is_turned_on_its_grid_by_quarter_turns_only() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        editor.apply(set(cube, "width", 6)).unwrap();
        let was = *editor.document.get(cube).unwrap();
        editor.apply(Command::Turn { id: cube, by: quarter(2) }).unwrap();
        let before = *editor.document.get(cube).unwrap();
        editor.apply(Command::Undo).unwrap();
        editor.apply(Command::Redo).unwrap();
        let placed = *editor.document.get(cube).unwrap();
        assert_eq!(placed, before);
        assert_eq!(placed.bounds().1[1] - placed.bounds().0[1], 6 * CELLS, "its length now runs along y");
        // It turned about the middle of its box exactly: the box is whole
        // microbricks, so its middle is on a cell. Its middle was at 0, 0.
        let middle = |placed: Placed, a: usize| placed.bounds().0[a] + placed.bounds().1[a] + 2 * placed.at[a];
        assert!((0..3).all(|a| middle(placed, a) == middle(was, a)), "{placed:?}");
        // So four quarter turns bring it back to where it stood, about each
        // axis, from a place on a cell half a microbrick over.
        for by in [quarter(0), quarter(1), quarter(2)] {
            editor.apply(Command::Move { id: cube, at: [3, -1, 5] }).unwrap();
            let was = *editor.document.get(cube).unwrap();
            for _ in 0..4 {
                editor.apply(Command::Turn { id: cube, by }).unwrap();
                let now = *editor.document.get(cube).unwrap();
                assert!((0..3).all(|a| middle(now, a) == middle(was, a)), "{now:?}");
            }
            assert_eq!(*editor.document.get(cube).unwrap(), was, "four quarter turns about axis {by}");
        }
        editor.apply(Command::Orient { id: cube, quarter: 250 }).unwrap();
        assert!(editor.document.get(cube).unwrap().quarter < 24, "held to the 24 there are");
    }

    #[test]
    fn wrong_commands_are_refused_in_words_and_change_nothing() {
        let mut editor = Editor::default();
        let cube = add(&mut editor, "cube", None);
        let before = editor.document.clone();
        let wrong = [
            Command::Add { form: "dodecahedron".into(), grid: None, at: None },
            Command::Add { form: "cube".into(), grid: Some(99), at: None },
            Command::Remove { id: 99 },
            set(99, "width", 3),
            set(cube, "radius", 3),
            Command::Move { id: 99, at: [0; 3] },
            Command::Paint { id: 99, colour: [0; 4] },
            Command::Turn { id: 99, by: 2 },
            Command::Fold { id: 99, flip: 1 },
            Command::MoveGrid { grid: 99, at: [0.0; 3] },
            Command::TurnGrid { grid: 99, turn: UPRIGHT },
            Command::OwnGrid { id: 99 },
        ];
        for command in wrong {
            let said = editor.apply(command.clone()).expect_err("refused");
            assert!(said.len() > 20, "{command:?}: {said}");
        }
        assert_eq!(editor.document, before);
        // Hostile values are held to the setting's range, not refused.
        editor.apply(set(cube, "width", i64::MAX)).unwrap();
        assert_eq!(editor.document.get(cube).unwrap().form.get(0), 4000);
    }
}
