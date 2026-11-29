//! The view: the mouse and keys in it, and what is drawn over the scene.
//!
//! One place handles every click and drag in the view, so the camera, the
//! forms and their handles never disagree about whose drag it is. A press
//! takes hold of the first of these it finds under it:
//!
//! 1. a ring of the gyroscope, shown while the turning key is held where
//!    whole grids are worked on: turns the selected grid, and every form
//!    on it, by any angle;
//! 2. an arrow, shown while its key is held: within a grid, moves the
//!    selected forms along one of the grid's axes by whole microbricks;
//!    for whole grids, moves the grid along one of the world's axes;
//! 3. a blue dot of the selected form: moves one side of it, or with
//!    Shift resizes the form evenly;
//! 4. a form: moves it on its grid, along the ground, or up and down with
//!    Shift;
//! 5. nothing.
//!
//! A press that lets go without moving is a click, which selects. The
//! other buttons are the camera's: a right-drag turns it, a middle-drag
//! slides it, and the wheel brings it nearer what the pointer is on.
//!
//! A grid is free: it stands at any place and any angle. A form keeps to
//! its grid's lattice: whole microbricks and quarter turns. So the rings,
//! which turn by any angle, act on whole grids alone. Within a grid, the
//! arrows and a drag of a form move forms by whole microbricks; for whole
//! grids, they move the grid.
//!
//! The arrows and rings are red, green and blue for x, y and z. They are
//! drawn by egui over the scene, at the screen places of points of the
//! world: they are few, and always in front. The dots and the rulers'
//! lines are marks, which the renderer draws in the scene, hidden where a
//! brick stands in front of them (see `brickwright_render::Mark`).
//!
//! Within a grid, the turning key turns the selected form on its grid, by
//! quarter turns: a tap about the upright, and a hold by the face of a
//! box the cursor chooses (see [`crate::turning`]).
//!
//! The keys are those of the controls table (see [`crate::controls`]).

use crate::controls::{Action, Controls};
use crate::editor::{Command, Editor};
use crate::fly::Fly;
use crate::panel::Panel;
use crate::slice::{Slicing, Step};
use crate::stage::{Hit, Stage, CARRIED};
use crate::turning::{about_upright, along, face_at, standing, up_of, FACES, HOLD};
use crate::view::View;
use brickwright_core::document::{kept, Document, Grid, Placed, UPRIGHT};
use brickwright_core::form::{Form, Handle, Kind};
use brickwright_core::overlap::raised;
use brickwright_render::glam::{Quat, Vec2, Vec3};
use brickwright_render::{ball, line, Mark};

/// How near a press must be to a dot, an arrow or a ring to take hold of
/// it, in points.
const REACH: f32 = 10.0;
/// How far a press may move and still be a click, in points.
const CLICK: f32 = 4.0;
/// How long an arrow is, and how wide a ring, as a share of the distance
/// from the eye: they stay the same size on the screen at any zoom.
const ARROW: f32 = 0.13;
const RING: f32 = 0.10;
/// How far the box of faces stands off the form's own box, in microbricks.
const CASE: f32 = 0.5;
/// How far off the camera takes the scene to be where the pointer is on
/// nothing, in microbricks: for sliding and for the wheel.
const FAR: f32 = 100.0;
/// How far the wheel scrolls for one notch, in points.
const NOTCH: f32 = 50.0;

/// How wide the lines of a grid's frame are, in points, while grids are
/// looked into.
const FRAME: f32 = 2.0;

/// A dot on a form: its radius in points of the screen, and its colour
/// and how opaque it is, first as it stands and then with the pointer
/// over it.
const DOT: f32 = 9.0;
/// How far a dot's middle is from its side of the form, in points.
const DOT_OFF: f32 = 20.0;
const DOT_LOOKS: [([u8; 3], f32); 2] = [([60, 130, 255], 0.8), ([150, 200, 255], 1.0)];
/// The same for a dot that sets a size of the whole form, where the
/// form's other dots are control points: orange, to be told from them.
const SIZING_LOOKS: [([u8; 3], f32); 2] = [([255, 140, 40], 0.8), ([255, 195, 130], 1.0)];
/// The double arrow over the chosen control point, which shows its pull:
/// how far each of its heads is from the point with no pull, and how much
/// further for each hundredth of pull, in microbricks.
const PULL_ARROW: [f32; 2] = [1.5, 0.08];
const WHITE: egui::Color32 = egui::Color32::from_rgb(245, 245, 245);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 30, 30);
/// The cube of faces: the face chosen, the others, and the outline of the
/// way the form's top faces now.
/// Both are 30% there, so the form shows through its box.
const CHOSEN: egui::Color32 = egui::Color32::from_rgba_premultiplied(72, 52, 8, 77);
const OTHER: egui::Color32 = egui::Color32::from_rgba_premultiplied(12, 13, 16, 77);
const NOW: egui::Color32 = egui::Color32::from_rgb(90, 170, 255);
/// Red for x, green for y, blue for z.
const AXIS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(225, 65, 55),
    egui::Color32::from_rgb(70, 185, 75),
    egui::Color32::from_rgb(65, 120, 235),
];
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// The keys that fly the camera, each with its direction: right, forward, up.
const FLY: [(Action, [f32; 3]); 6] = [
    (Action::Right, [1.0, 0.0, 0.0]),
    (Action::Left, [-1.0, 0.0, 0.0]),
    (Action::Forward, [0.0, 1.0, 0.0]),
    (Action::Back, [0.0, -1.0, 0.0]),
    (Action::Up, [0.0, 0.0, 1.0]),
    (Action::Down, [0.0, 0.0, -1.0]),
];

/// How a form stands in the world: its grid's turn, and where the form's
/// own origin is.
#[derive(Clone, Copy)]
struct Stand {
    turn: Quat,
    origin: Vec3,
}

impl Stand {
    fn of(grid: &Grid, placed: &Placed) -> Stand {
        let turn = Quat::from_array(grid.turn);
        Stand { turn, origin: Vec3::from(grid.at) + turn * vec3(placed.at) }
    }

    /// A point of the form's own frame, in the world.
    fn point(&self, local: Vec3) -> Vec3 {
        self.origin + self.turn * local
    }

    /// Where a handle's dot is in the world, the direction its side moves
    /// outward, and the direction it stands clear of the form in.
    fn side(&self, placed: &Placed, handle: Handle) -> (Vec3, Vec3, Vec3) {
        let (low, high) = placed.bounds();
        let (low, high) = (vec3(low), vec3(high));
        let mut at = (low + high) / 2.0;
        let inset = handle.inset as f32;
        at[handle.axis] =
            if handle.high { high[handle.axis] - inset } else { low[handle.axis] + inset };
        if let Some((axis, end, halves)) = handle.aside {
            let inset = halves as f32 / 2.0;
            at[axis] = if end { high[axis] - inset } else { low[axis] + inset };
        }
        let out = |axis: usize, high: bool| AXES[axis] * if high { 1.0 } else { -1.0 };
        let outward = out(handle.axis, handle.high);
        let clear = handle.stands.map_or(outward, |(axis, end)| {
            at[axis] = if end { high[axis] } else { low[axis] };
            out(axis, end)
        });
        (self.point(at), self.turn * outward, self.turn * clear)
    }
}

impl Stand {
    /// The box drawn round the form while the turning key is held: its
    /// middle in the world, and half its size along each axis of the grid.
    /// It is the form's own box and a little more, so that it covers the
    /// form whatever the form's shape.
    fn case(&self, placed: &Placed) -> (Vec3, Vec3) {
        let (low, high) = placed.bounds();
        let (low, high) = (vec3(low), vec3(high));
        (self.point((low + high) / 2.0), (high - low) / 2.0 + Vec3::splat(CASE))
    }

    /// Which way of the form's grid the cursor's ray chooses on that box.
    fn face(&self, placed: &Placed, view: &View, ray: Vec3) -> usize {
        let (middle, half) = self.case(placed);
        let back = self.turn.inverse();
        face_at(back * (view.eye - middle), back * ray, half)
    }

    /// How far the pointer has pulled a handle's dot: along the dot's own
    /// axis, outward; along its second axis if it has one, towards where
    /// that makes its second setting more; and away from the point the
    /// form grows from (see [`Stand::grows_from`]).
    fn pulled(&self, view: &View, placed: &Placed, handle: Handle, at: Vec2) -> [f32; 3] {
        let (dot, outward, _) = self.side(placed, handle);
        let second = handle.also.map_or(0.0, |(_, axis, more)| {
            let way = self.turn * AXES[axis] * if more { 1.0 } else { -1.0 };
            view.along(at, dot, way)
        });
        let away = (dot - self.grows_from()).try_normalize().unwrap_or(outward);
        [view.along(at, dot, outward), second, view.along(at, dot, away)]
    }

    /// The point a form grows from when it is resized in proportion: its
    /// own origin, which is a revolve's axis at the ground, and a circle's
    /// and a pyramid's middle at their foot.
    fn grows_from(&self) -> Vec3 {
        self.point(Vec3::ZERO)
    }

    /// Where a handle's dot is: off the middle of its side, clear of the
    /// form, so that it is not half sunk in it nor mistaken for part of it.
    ///
    /// A control point's dot, one that moves two ways, is on its point,
    /// which is on the form's surface: it is drawn as far towards the eye
    /// from there. Along the line from the point to the eye it is over the
    /// point on the screen wherever the camera is, and in front of the
    /// surface, so it is seen and taken hold of. Pushed square to the
    /// surface it would stand off the point, too far where the surface
    /// curves and into the ground under a foot that leans out.
    fn dot(&self, view: &View, placed: &Placed, handle: Handle) -> Vec3 {
        let (on_side, _, clear) = self.side(placed, handle);
        let clear = match handle.also {
            Some(_) => (view.eye - on_side).normalize_or_zero(),
            None => clear,
        };
        on_side + clear * DOT_OFF * view.span(on_side)
    }

    /// The handle whose dot is under a point of the screen, if it can be
    /// seen there: a dot behind the form is not taken hold of through it.
    /// Of several dots within reach it is the nearest, so that of a
    /// spline's dots close together the one pointed at is taken.
    fn dot_under(
        &self,
        view: &View,
        stage: &Stage,
        placed: &Placed,
        chosen: Option<(u32, usize)>,
        at: Vec2,
    ) -> Option<Handle> {
        let off = |handle: &Handle| {
            let dot = self.dot(view, placed, *handle);
            let far = view.on_screen(dot).map(|p| (p - at).length())?;
            (far <= REACH.max(DOT) && !Stand::hidden(view, stage, dot)).then_some(far)
        };
        let within =
            dots(placed, chosen).into_iter().filter_map(|handle| Some((off(&handle)?, handle)));
        within.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, handle)| handle)
    }

    /// Whether a point of the world is hidden from the eye by a brick.
    fn hidden(view: &View, stage: &Stage, at: Vec3) -> bool {
        let (ray, far) = ((at - view.eye).normalize(), (at - view.eye).length());
        // A dot sits on the form's own face, so a brick must be clearly
        // nearer than it to hide it.
        stage.pick(view.eye, ray).is_some_and(|hit| hit.far < far - 0.5) || under(view, at)
    }
}

/// Whether the ground hides a point from the eye: the point is under it
/// and the eye above. From under the ground, the ground is not drawn.
fn under(view: &View, at: Vec3) -> bool {
    view.eye.z > 0.0 && at.z < -0.05
}

/// Every form selected, each with its grid and how it stands: the one
/// whose settings the panel shows last, so that it is drawn over the rest
/// and taken hold of first where two are under the pointer alike.
fn active(editor: &Editor) -> Vec<(Placed, Grid, Stand)> {
    let others = editor.chosen().into_iter().filter(|id| Some(*id) != editor.selected);
    let stands = |id: u32| {
        let placed = *editor.document.get(id)?;
        let grid = *editor.document.grid(placed.grid)?;
        Some((placed, grid, Stand::of(&grid, &placed)))
    };
    others.chain(editor.selected).filter_map(stands).collect()
}

/// The selected form, its grid, and how it stands.
#[cfg(feature = "dev")]
fn selected(editor: &Editor) -> Option<(Placed, Grid, Stand)> {
    let placed = *editor.selected()?;
    let grid = *editor.document.grid(placed.grid)?;
    Some((placed, grid, Stand::of(&grid, &placed)))
}

/// The middle of everything on a grid: on the grid, and in the world. The
/// arrows and rings stand here, and the rings turn the grid about it.
fn hub(document: &Document, grid: &Grid) -> Option<(Vec3, Vec3)> {
    let (low, high) = document.grid_bounds(grid.id)?;
    let middle = (vec3(low) + vec3(high)) / 2.0;
    Some((middle, Vec3::from(grid.in_world(middle.to_array()))))
}

/// The grids of the forms selected, each once, by id.
fn chosen_grids(editor: &Editor) -> Vec<Grid> {
    let mut grids: Vec<u32> =
        editor.chosen().iter().filter_map(|id| Some(editor.document.get(*id)?.grid)).collect();
    grids.sort_unstable();
    grids.dedup();
    grids.into_iter().filter_map(|grid| editor.document.grid(grid).copied()).collect()
}

/// The other forms selected with the one a drag has hold of, or where
/// whole grids are worked on the other grids selected with its grid, as
/// they were when the drag began: the drag moves, turns or resizes them
/// all alike. Each form has the turn from the world to its grid with it.
/// A drag of a form or grid that is not selected has none with it.
#[derive(Default)]
struct Others {
    forms: Vec<(Placed, Quat)>,
    grids: Vec<Grid>,
}

impl Others {
    /// Those with the form `id`, or with grid `grid` for whole grids.
    fn of(editor: &Editor, whole: bool, id: Option<u32>, grid: Option<u32>) -> Others {
        let chosen = editor.chosen();
        if whole {
            let grids = chosen_grids(editor);
            if !grids.iter().any(|g| Some(g.id) == grid) {
                return Others::default();
            }
            return Others {
                grids: grids.into_iter().filter(|g| Some(g.id) != grid).collect(),
                forms: Vec::new(),
            };
        }
        if !id.is_some_and(|id| chosen.contains(&id)) {
            return Others::default();
        }
        let back = |placed: &Placed| {
            let grid = editor.document.grid(placed.grid)?;
            Some((*placed, Quat::from_array(grid.turn).inverse()))
        };
        let forms = chosen.iter().filter(|other| Some(**other) != id);
        Others {
            forms: forms.filter_map(|id| back(editor.document.get(*id)?)).collect(),
            grids: Vec::new(),
        }
    }

    /// Each moved by `by` in the world from where it was: a form by whole
    /// microbricks along its grid, a grid anywhere. The forms go in one
    /// command with `main`, the form the drag has hold of, so that none is
    /// stopped by another moving with it; where one would overlap a form
    /// that is not moving, none of them moves.
    fn moved(
        &self,
        editor: &mut Editor,
        begun: &mut bool,
        by: Vec3,
        main: Option<(u32, [i32; 3])>,
    ) {
        let others = self.forms.iter().map(|(placed, back)| {
            let to = (vec3(placed.at) + *back * by).round();
            (placed.id, [0, 1, 2].map(|a| to[a] as i32))
        });
        let moves: Vec<(u32, [i32; 3])> = main.into_iter().chain(others).collect();
        if !moves.is_empty() {
            change(editor, begun, Command::MoveMany(moves));
        }
        for grid in &self.grids {
            let to = kept(grid.turn, (Vec3::from(grid.at) + by).to_array());
            change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
        }
    }

    /// Each grid turned by `by` about `centre` in the world, from how it
    /// stood.
    fn turned(&self, editor: &mut Editor, begun: &mut bool, by: Quat, centre: Vec3) {
        for grid in &self.grids {
            let turn = (by * Quat::from_array(grid.turn)).normalize();
            change(editor, begun, Command::TurnGrid { grid: grid.id, turn: turn.to_array() });
            let to =
                kept(turn.to_array(), (centre + by * (Vec3::from(grid.at) - centre)).to_array());
            change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
        }
    }

    /// Each form resized evenly, `times` what it was: the settings that
    /// resize it with no stretch, which are those of its dot that changes
    /// the most of them with Shift, and its stretches. Where that dot
    /// keeps the opposite side, the form's middle stays where it was;
    /// otherwise it grows about its origin, as it does dragged itself.
    fn resized(&self, editor: &mut Editor, begun: &mut bool, times: f64) {
        for (placed, _) in &self.forms {
            let handles = placed.handles();
            let Some(even) = handles.iter().max_by_key(|handle| handle.even.len()) else {
                continue;
            };
            let stretches = placed.form.settings().iter().enumerate();
            let stretches = stretches.filter(|(_, s)| matches!(s.kind, Kind::Plus { .. }));
            let settings = even.even.iter().map(|(setting, _)| *setting);
            let mut form = placed.form;
            for setting in settings.chain(stretches.map(|(i, _)| i)) {
                form.set(setting, (placed.form.get(setting) as f64 * times).round() as i64);
            }
            change(editor, begun, Command::Shape { id: placed.id, form });
            if even.anchored {
                let Some(grown) = editor.document.get(placed.id).copied() else { continue };
                let at = middle_kept(placed, &grown);
                change(editor, begun, Command::Move { id: placed.id, at });
            }
        }
    }
}

/// Where a form resized evenly from `was` to `grown` stands so that its
/// middle stays where it was: every side moves out as far as the one
/// opposite it, the foot as far as the top.
fn middle_kept(was: &Placed, grown: &Placed) -> [i32; 3] {
    let (before, after) = (was.bounds(), grown.bounds());
    std::array::from_fn(|a| {
        was.at[a] + (before.0[a] + before.1[a] - after.0[a] - after.1[a]).div_euclid(2)
    })
}

/// What a press in the view has taken hold of.
#[derive(Clone, Copy, Default)]
enum Drag {
    #[default]
    Nothing,
    /// Nothing, and how far the pointer has moved since the press: a
    /// press that does not move is a click on nothing.
    Empty { moved: f32 },
    /// A rectangle drawn with the panel's tool, from where it was pressed:
    /// the forms in it are selected with those that are.
    Box { from: Vec2, moved: f32 },
    /// A form by its bricks: along the ground, or up and down. `grab` is the
    /// point of it that was pressed, `was` where it stood on its grid, and
    /// `back` the turn from the world to its grid.
    Form {
        id: u32,
        upright: bool,
        grab: Vec3,
        from: f32,
        was: [i32; 3],
        back: Quat,
        /// Its grid as it was, where whole grids are worked on: the drag
        /// then moves the grid.
        alone: Option<Grid>,
        moved: f32,
        begun: bool,
    },
    /// A grid by an arrow, along one axis of the world. `was` is the grid
    /// at the press and `centre` where the arrows stood.
    /// `along` is the way the arrow points in the world. With `form`, the
    /// arrow moves that form along its grid's axis by whole microbricks;
    /// with none, it moves the grid.
    Arrow {
        was: Grid,
        form: Option<Placed>,
        centre: Vec3,
        axis: usize,
        along: Vec3,
        from: f32,
        begun: bool,
    },
    /// A grid by a ring, about one axis of the world through `centre`.
    /// `middle` is that centre on the grid, and `from` the angle of the press.
    Ring { was: Grid, middle: Vec3, centre: Vec3, axis: usize, from: f32, begun: bool },
    /// A side of a form by its blue dot. With Shift held, the form is
    /// resized evenly. `from` is where along the dot's axis it was taken
    /// hold of, and where along its second axis if it has one.
    Side { handle: Handle, from: [f32; 3], was: Placed, stand: Stand, begun: bool },
}

/// The flip key held: where the axes stand, which the pointer is over,
/// and whether one was clicked while the key was down.
#[derive(Clone, Copy, Default)]
struct Flipping {
    at: Option<egui::Pos2>,
    over: Option<usize>,
    clicked: bool,
}

#[derive(Default)]
pub struct Viewport {
    /// The lines and dots over the selected form, for the renderer to draw
    /// in the frame being made.
    pub marks: Vec<Mark>,
    /// The forms for the stage to make glow: those selected together,
    /// and those of the grid pointed at while grids are looked into.
    pub glowing: Vec<u32>,
    /// The form carried in from the panel's list, as it would be placed
    /// if let go now, with the grid it would stand on: for the stage to
    /// show in the frame being made.
    pub carried: Option<(Placed, Grid)>,
    drag: Drag,
    /// What is selected with what the drag has hold of.
    others: Others,
    /// The slice tool, while it is on (see [`crate::slice`]).
    slicing: Option<Slicing>,
    /// The form the slice tool is cutting and how it is shown, for the
    /// stage to show in the frame being made.
    pub sliced: Option<(u32, brickwright_render::Slice)>,
    /// The brick the rulers are along, in place of the whole form: the
    /// one double-clicked while they were on, with the form as it was
    /// then. It is measured until the form is clicked or changed.
    measured: Option<(Placed, Hit)>,
    /// When the turning key went down, while it is down.
    turning: Option<f64>,
    /// While the flip key is held, where the pointer was when it went
    /// down: the axes to flip the selected forms along are shown there.
    flipping: Option<Flipping>,
    /// How far off the scene was under the pointer when the middle button
    /// went down: a slide keeps that point under the pointer.
    depth: f32,
    /// The control point chosen, by taking hold of its dot: its form, and
    /// the setting the dot moves. A double arrow over it shows its pull,
    /// which the wheel changes.
    chosen: Option<(u32, usize)>,
    /// How far the wheel has turned towards the chosen point's next
    /// step, in notches.
    turned: f32,
}

/// The dots of a form that are shown and can be taken hold of: all of
/// them, but that a dot folded away is there only while the dot it is
/// tied to is the one chosen.
fn dots(placed: &Placed, chosen: Option<(u32, usize)>) -> Vec<Handle> {
    let shown = |handle: &Handle| {
        !handle.folded || handle.tied.is_some_and(|tied| chosen == Some((placed.id, tied)))
    };
    placed.handles().into_iter().filter(shown).collect()
}

/// The chosen control point's dot, if its form is one of those selected.
fn chosen_dot(editor: &Editor, chosen: Option<(u32, usize)>) -> Option<(Placed, Stand, Handle)> {
    let (id, setting) = chosen?;
    let (placed, _, stand) = active(editor).into_iter().find(|(placed, ..)| placed.id == id)?;
    let is = |handle: &Handle| handle.setting == setting && handle.wheel.is_some();
    Some((placed, stand, placed.handles().into_iter().find(is)?))
}

/// The two heads of the double arrow over a control point's dot, in the
/// world. It lies along the line between the control points either side
/// of its own, which is the way the curve runs past the point, and is the
/// longer the more the point's pull.
fn arrow(view: &View, placed: &Placed, stand: &Stand, handle: Handle) -> Option<[Vec3; 2]> {
    let points: Vec<Handle> =
        placed.handles().into_iter().filter(|handle| handle.wheel.is_some()).collect();
    let at = points.iter().position(|point| *point == handle)?;
    let dot = |at: usize| stand.dot(view, placed, points[at]);
    let along = dot((at + 1).min(points.len() - 1)) - dot(at.saturating_sub(1));
    let pull = placed.form.get(handle.wheel?.0) as f32;
    let reach = along.try_normalize().unwrap_or(Vec3::X) * (PULL_ARROW[0] + PULL_ARROW[1] * pull);
    Some([dot(at) - reach, dot(at) + reach])
}

fn vec3(v: [i32; 3]) -> Vec3 {
    Vec3::from(v.map(|c| c as f32))
}

/// The twelve edges of a box on a grid, from `low` to `high`, as white
/// lines in the world.
fn frame(grid: Grid, low: [i32; 3], high: [i32; 3]) -> impl Iterator<Item = Mark> {
    // Corner `c` is at the high side along each axis whose bit of `c` is set.
    let corner = move |c: usize| {
        let on_grid = [0, 1, 2].map(|a| if c >> a & 1 == 1 { high[a] } else { low[a] } as f32);
        Vec3::from(grid.in_world(on_grid))
    };
    // An edge joins two corners that differ along one axis.
    let edges =
        (0..8).flat_map(|c| (0..3).filter(move |a| c >> a & 1 == 0).map(move |a| (c, c | 1 << a)));
    edges.map(move |(a, b)| line(corner(a), corner(b), FRAME, [255; 3]))
}

/// Where a form let go at a point of the screen would stand: the form as
/// it would be placed, with its id [`CARRIED`], and the grid it would
/// stand on. It stands with its middle under the pointer and its foot on
/// the plane of the grid it goes `onto`, or on the ground where it gets a
/// grid of its own. It is the form as it starts (see [`crate::previews`]).
/// Nothing, if the pointer is not over that plane.
fn landing(onto: Option<&Grid>, view: &View, form: Form, at: Vec2) -> Option<(Placed, Grid)> {
    let placed = *Document::of(form).forms().first()?;
    let (low, high) = placed.bounds();
    // A new grid is level, and where it stands is where the form does.
    let ground = Grid { id: 0, at: [0.0; 3], turn: UPRIGHT };
    let grid = onto.copied().unwrap_or(ground);
    let turn = Quat::from_array(grid.turn);
    let met = view.on_plane(at, Vec3::from(grid.at), turn * Vec3::Z)?;
    let on_grid = turn.inverse() * (met - Vec3::from(grid.at));
    let middle = (vec3(low) + vec3(high)) / 2.0;
    let place =
        [(on_grid.x - middle.x).round() as i32, (on_grid.y - middle.y).round() as i32, -low[2]];
    Some((Placed { id: CARRIED, at: place, ..placed }, grid))
}

/// How near the pointer is to a corner of a form's box, in points, for the
/// corner to be the place chosen for its picture; and, failing a corner,
/// to an edge for the edge to be. Failing both, the face it is over.
#[cfg(feature = "dev")]
const CORNER_REACH: f32 = 16.0;
#[cfg(feature = "dev")]
const EDGE_REACH: f32 = 10.0;

/// The colour of the place on a form's box the pointer is over while its
/// picture's place is chosen.
#[cfg(feature = "dev")]
const GLOW: [u8; 3] = [255, 196, 64];

/// While the place the selected form's picture is taken from is chosen
/// (see [`crate::previews`]): its box is drawn, the face, edge or corner
/// the pointer is over glows, and a click on it is the place. A click on
/// nothing, or Escape, stops. Returns whether the pointer is the
/// chooser's: the view does nothing else with it then.
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "dev")]
fn choose_preview(
    ctx: &egui::Context,
    rect: egui::Rect,
    marks: &mut Vec<Mark>,
    editor: &mut Editor,
    panel: &mut Panel,
    view: &View,
    at: Option<Vec2>,
    pressed: bool,
) -> bool {
    let Some((placed, _, stand)) = selected(editor).filter(|_| panel.previewing) else {
        panel.previewing = false;
        return false;
    };
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        panel.previewing = false;
        return true;
    }
    let (low, high) = placed.bounds();
    let (middle, half) = ((vec3(low) + vec3(high)) / 2.0, (vec3(high) - vec3(low)) / 2.0);
    // A place's point, a box's corner or the middle of one of its edges
    // or faces, in the world and on the screen.
    let world = |place: [i8; 3]| stand.point(middle + half * Vec3::from(place.map(f32::from)));
    let screen = |place: [i8; 3]| view.on_screen(world(place));
    // The corners each place is between: an edge's two ends, and a face's
    // four corners in turn round it.
    let corners = |place: [i8; 3]| -> Vec<[i8; 3]> {
        let free: Vec<usize> = (0..3).filter(|a| place[*a] == 0).collect();
        let turn: &[(i8, i8)] = match free.len() {
            1 => &[(-1, 0), (1, 0)],
            _ => &[(-1, -1), (1, -1), (1, 1), (-1, 1)],
        };
        let corner = |&(u, w): &(i8, i8)| {
            let mut corner = place;
            corner[free[0]] = u;
            if let Some(&second) = free.get(1) {
                corner[second] = w;
            }
            corner
        };
        turn.iter().map(corner).collect()
    };
    let set = |place: &[i8; 3]| place.iter().filter(|way| **way != 0).count();
    let all: Vec<[i8; 3]> = crate::previews::places().collect();
    let of = |count: usize| all.iter().copied().filter(move |place| set(place) == count);
    let nearest = |reach: f32, far: &dyn Fn([i8; 3], Vec2) -> Option<f32>, count: usize| {
        let at = at?;
        let near = of(count).filter_map(|place| Some((place, far(place, at)?)));
        near.filter(|(_, far)| *far < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(place, _)| place)
    };
    let to_corner = |place: [i8; 3], at: Vec2| Some(screen(place)?.distance(at));
    let to_edge = |place: [i8; 3], at: Vec2| {
        let ends = corners(place);
        Some(from_segment(at, screen(ends[0])?, screen(ends[1])?))
    };
    // A face the pointer is within, the nearest to the eye of those.
    let within = |place: [i8; 3], at: Vec2| {
        let round: Option<Vec<Vec2>> = corners(place).into_iter().map(screen).collect();
        let round = round?;
        let sides = (0..4).map(|k| (round[(k + 1) % 4] - round[k]).perp_dot(at - round[k]));
        let sides: Vec<f32> = sides.collect();
        let inside = sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
        inside.then(|| world(place).distance(view.eye))
    };
    let lit = nearest(CORNER_REACH, &to_corner, 3)
        .or_else(|| nearest(EDGE_REACH, &to_edge, 2))
        .or_else(|| nearest(f32::INFINITY, &within, 1));
    // The box, and the place glowing.
    for edge in of(2) {
        let ends = corners(edge);
        marks.push(line(world(ends[0]), world(ends[1]), FRAME, [255; 3]));
    }
    if let Some(place) = lit {
        let glow = |from, to| line(world(from), world(to), 3.0 * FRAME, GLOW);
        match set(&place) {
            3 => marks.push(ball(world(place), 4.0 * DOT, GLOW, 1.0)),
            2 => marks.push(glow(corners(place)[0], corners(place)[1])),
            _ => {
                let round = corners(place);
                marks.extend((0..4).map(|k| glow(round[k], round[(k + 1) % 4])));
                marks.extend([glow(round[0], round[2]), glow(round[1], round[3])]);
            }
        }
    }
    let corner = rect.left_bottom() + egui::vec2(14.0, -14.0);
    let words =
        egui::RichText::new(crate::text::console("preview_hint")).color(egui::Color32::WHITE);
    crate::ui::hint(ctx, egui::Align2::LEFT_BOTTOM, corner, words);
    if pressed {
        panel.previewing = false;
        if let Some(place) = lit {
            let (index, said) = crate::previews::make(editor, place);
            panel.thumbs[index] = None;
            panel.notices.done(said);
        }
    }
    true
}

/// The points of a ring about `axis` round `centre`, for drawing and for
/// finding whether the pointer is on it.
fn ring(centre: Vec3, axis: usize, radius: f32) -> impl Iterator<Item = Vec3> {
    let (u, w) = (AXES[(axis + 1) % 3], AXES[(axis + 2) % 3]);
    (0..=48).map(move |k| {
        let (sin, cos) = (k as f32 * std::f32::consts::TAU / 48.0).sin_cos();
        centre + (u * cos + w * sin) * radius
    })
}

/// The angle of the pointer round `centre` about `axis`: where the ray
/// through it meets the ring's plane.
fn angle(view: &View, at: Vec2, centre: Vec3, axis: usize) -> Option<f32> {
    let hit = view.on_plane(at, centre, AXES[axis])? - centre;
    Some(hit.dot(AXES[(axis + 2) % 3]).atan2(hit.dot(AXES[(axis + 1) % 3])))
}

/// How far a point of the screen is from a line between two others.
fn from_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + (b - a) * along)).length()
}

/// Hands the editor one change of a drag. The first that changes anything
/// is a step of undo; the rest are more of that step, so one undo takes
/// back the whole drag.
fn change(editor: &mut Editor, begun: &mut bool, command: Command) {
    let before = editor.document.clone();
    // A drag's commands are made from what is there, so none is refused.
    let _ = if *begun { editor.apply_more(command) } else { editor.apply(command) };
    *begun |= editor.document != before;
}

impl Viewport {
    /// Handles this frame's mouse and keys in the view and draws what
    /// stands over the scene. `rect` is the part of the window the panel
    /// leaves. With `keys` off, the keys do nothing: the controls menu is
    /// open and is reading them.
    ///
    /// Returns whether the camera is flying or coming to rest. A key held down sends no
    /// events of its own, so whoever draws the frames must draw the next
    /// one without waiting for an event, or the flight stops and starts.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: &mut Editor,
        stage: &Stage,
        fly: &mut Fly,
        panel: &mut Panel,
        controls: &Controls,
        keys: bool,
        seconds: f32,
    ) -> bool {
        // The view is the whole window as the renderer draws it; the panel
        // covers its left edge.
        let screen = ctx.viewport_rect();
        let view = View::new(&fly.camera(), Vec2::new(screen.width(), screen.height()));
        let pointer = ctx.input(|input| input.pointer.clone());
        let at = pointer.latest_pos().map(|p| Vec2::new(p.x, p.y));
        let over_view = pointer.latest_pos().is_some_and(|p| rect.contains(p))
            && !ctx.egui_wants_pointer_input();

        // Keys typed into a box of the panel are not the view's.
        let keys = keys && !ctx.egui_wants_keyboard_input();
        let held = |action: Action| keys && ctx.input(|input| controls.held(input, action));
        let arrows = held(Action::Arrows);
        // Whether whole grids are worked on, or the forms within one.
        let whole = panel.whole;
        // The turning key: a tap is a quarter turn, and a hold shows the
        // gyroscope and the cube of faces (see `crate::turning`).
        let (now, shift) = ctx.input(|input| (input.time, input.modifiers.shift));
        let ray = at.map(|at| view.ray(at));
        self.marks.clear();
        // While grids are looked into, the grid of the form under the
        // pointer: its forms glow, and its box is drawn.
        let pointed =
            ray.filter(|_| panel.debug && over_view).and_then(|ray| stage.pick(view.eye, ray));
        let pointed = pointed.and_then(|hit| editor.document.get(hit.id));
        // Forms selected show it by their dots alone, and do not glow.
        // Where whole grids are worked on, the grids selected are shown by
        // their boxes: a grid is what is selected, not its forms.
        self.glowing = Vec::new();
        if panel.whole {
            for grid in chosen_grids(editor) {
                if let Some((low, high)) = editor.document.grid_bounds(grid.id) {
                    self.marks.extend(frame(grid, low, high));
                }
            }
        }
        if let Some(grid) = pointed.and_then(|placed| editor.document.grid(placed.grid)) {
            if let Some((low, high)) = editor.document.grid_bounds(grid.id) {
                self.marks.extend(frame(*grid, low, high));
            }
            self.glowing.extend(editor.document.on_grid(grid.id).map(|placed| placed.id));
        }
        let since = match (held(Action::Rings), self.turning) {
            (true, None) => *self.turning.insert(now),
            (true, Some(since)) => since,
            (false, Some(since)) => {
                self.turning = None;
                // Every form selected is turned, each by its own box.
                let forms = if whole { Vec::new() } else { active(editor) };
                let turns = forms.into_iter().filter_map(|(placed, _, stand)| {
                    let by = match (now - since < HOLD, ray) {
                        // A tap: clockwise seen from above, or the other
                        // way with Shift.
                        (true, _) => about_upright(!shift),
                        (false, Some(ray)) => {
                            standing(up_of(placed.quarter), stand.face(&placed, &view, ray))
                        }
                        (false, None) => return None,
                    };
                    Some(Command::Turn { id: placed.id, by })
                });
                let mut first = true;
                for turn in turns.collect::<Vec<_>>() {
                    // Not refused: the form is there, and any turn is one.
                    // One step of undo for them all.
                    let _ = if std::mem::take(&mut first) {
                        editor.apply(turn)
                    } else {
                        editor.apply_more(turn)
                    };
                }
                now
            }
            (false, None) => now,
        };
        // Held, the key shows the rings that turn a whole grid, or the box
        // whose faces stand a form another way on its grid.
        let holding = self.turning.is_some() && now - since >= HOLD;
        let rings = holding && whole;
        // The flip key: while it is held, the three axes show where the
        // pointer was when it went down, and a click on one flips every
        // selected form along that axis of its grid, as one step. They go
        // when the key is let go.
        // Let go over a button, it flips along that axis too, unless a
        // click already flipped while the key was down: a click on X and
        // letting go over X is one flip, not two that undo each other.
        let mut flip = None;
        match (held(Action::Flip), self.flipping) {
            (true, None) => {
                self.flipping = Some(Flipping { at: pointer.latest_pos(), ..Flipping::default() })
            }
            (false, Some(flipping)) => {
                self.flipping = None;
                flip = flipping.over.filter(|_| !flipping.clicked);
            }
            _ => {}
        }
        let chosen = !editor.chosen().is_empty();
        if let Some(flipping) = self.flipping.as_mut().filter(|_| chosen) {
            let at = flipping.at.unwrap_or(rect.center());
            let (clicked, over) = crate::ui::axes(ctx, at, &crate::text::panel("flip_title"));
            flipping.over = over;
            flipping.clicked |= clicked.is_some();
            flip = flip.or(clicked);
        }
        if let Some(axis) = flip {
            for (n, id) in editor.chosen().into_iter().enumerate() {
                if let Some(placed) = editor.document.get(id).copied() {
                    // Not refused: any form can be flipped.
                    let _ = editor.change_as(crate::console::flipped(&placed, axis), n == 0);
                }
            }
        }
        let flying = keys && self.keys(ctx, editor, fly, panel, controls, seconds);
        // How far off the scene is under the pointer, and the way to it.
        let under = |at: Vec2| {
            let ray = view.ray(at);
            (ray, stage.pick(view.eye, ray).map_or(FAR, |hit| hit.far))
        };
        // The slice tool, started and stopped by its button, has the
        // pointer's presses, the wheel while it puts a plane, and Escape.
        match (panel.slicing, &self.slicing) {
            (true, None) => self.slicing = editor.selected.map(Slicing::new),
            (false, Some(_)) => self.slicing = None,
            _ => {}
        }
        let scroll = ctx.input(|input| input.smooth_scroll_delta.y);
        // A press the tool used is not used again below; one that left the
        // tool, on another form or on the ground, is a click as any other.
        let mut used = false;
        if let Some(slicing) = &mut self.slicing {
            let pressed = pointer.primary_pressed() && over_view;
            // A right click, not a right drag, which turns the camera.
            let skip = pointer.button_clicked(egui::PointerButton::Secondary) && over_view;
            let notches = if over_view && slicing.placing() { scroll / NOTCH } else { 0.0 };
            let escape = keys && ctx.input(|input| input.key_pressed(egui::Key::Escape));
            let place = at.filter(|_| over_view);
            match slicing.frame(editor, stage, &view, place, pressed, skip, notches, escape) {
                Step::Going(slice) => {
                    self.sliced = Some((slicing.id(), slice));
                    used = pressed;
                }
                Step::Done(cut) => {
                    if let Some(cut) = cut {
                        let _ = editor.apply(*cut);
                    }
                    self.slicing = None;
                    used = pressed;
                }
                Step::Left => self.slicing = None,
            }
        }
        panel.slicing = self.slicing.is_some();
        // Whether the tool is on, and whether it is putting a plane.
        let slicing = self.slicing.as_ref().map(Slicing::placing);
        if let (true, Some(at)) = (over_view, at) {
            // While a control point is chosen the wheel changes its pull,
            // wherever the pointer is, and the view stays where it is.
            let pulled = chosen_dot(editor, self.chosen);
            match pulled {
                Some((placed, _, handle)) if scroll != 0.0 => {
                    self.turned += scroll / NOTCH;
                    let (steps, (setting, gain)) =
                        (self.turned.trunc(), handle.wheel.expect("a chosen dot has a wheel"));
                    self.turned -= steps;
                    let mut form = placed.form;
                    form.set(setting, form.get(setting) + gain * steps as i64);
                    match &mut self.drag {
                        // A drag goes on from the form as it is now pulled.
                        Drag::Side { was, .. } => was.form.set(setting, form.get(setting)),
                        _ => {
                            let _ = editor.apply(Command::Shape { id: placed.id, form });
                        }
                    }
                }
                None if scroll != 0.0 && slicing != Some(true) => {
                    let (ray, depth) = under(at);
                    fly.zoom_by(scroll / NOTCH, ray, depth);
                }
                _ => {}
            }
            if pointer.button_pressed(egui::PointerButton::Middle) {
                self.depth = under(at).1;
            }
            let delta = pointer.delta();
            if pointer.secondary_down() {
                fly.turn_by(delta.x, delta.y);
            }
            if pointer.middle_down() {
                fly.slide_by(delta.x, delta.y, self.depth, screen.height());
            }
        }

        // While the slice tool is on, a press is its own.
        let pressed = pointer.primary_pressed() && over_view && slicing.is_none() && !used;
        // While a form's picture is being placed (`/set_preview`, in a
        // build for development), a press is the chooser's.
        #[cfg(feature = "dev")]
        let previewing =
            choose_preview(ctx, rect, &mut self.marks, editor, panel, &view, at, pressed);
        #[cfg(not(feature = "dev"))]
        let previewing = false;
        if let (true, Some(at)) = (pressed && !previewing, at) {
            // A click puts the rulers back along the whole form.
            self.measured = None;
            // With the panel's tool on, a rectangle to select with, before
            // any dot, arrow or form under the pointer.
            self.drag = match panel.selecting {
                true => Drag::Box { from: at, moved: 0.0 },
                false => press(editor, stage, &view, self.chosen, at, shift, whole, arrows, rings),
            };
            let (id, grid) = match self.drag {
                Drag::Form { id, alone, .. } => (Some(id), alone.map(|grid| grid.id)),
                Drag::Arrow { was, form, .. } => (form.map(|placed| placed.id), Some(was.id)),
                Drag::Ring { was, .. } => (None, Some(was.id)),
                Drag::Side { was, .. } => (Some(was.id), None),
                _ => (None, None),
            };
            self.others = Others::of(editor, whole, id, grid);
            // A control point's dot, taken hold of, is the point chosen:
            // a dot that moves two ways, or one of the dots tied to it
            // and shown with it, as a path's handles are. A press on
            // anything else lets the point go: its handles are put away,
            // and the wheel moves the view again.
            (self.chosen, self.turned) = match self.drag {
                Drag::Side { handle, was, .. } if handle.folded => {
                    (handle.tied.map(|anchor| (was.id, anchor)), 0.0)
                }
                Drag::Side { handle, was, .. } if handle.also.is_some() => {
                    (Some((was.id, handle.setting)), 0.0)
                }
                _ => (None, 0.0),
            };
        }
        if let (true, Some(at)) = (pointer.primary_down(), at) {
            let delta = pointer.delta();
            self.dragged(editor, &view, at, Vec2::new(delta.x, delta.y), shift);
        }
        if pointer.primary_released() {
            if let Some(at) = at {
                match self.drag {
                    Drag::Empty { moved } | Drag::Form { moved, .. } | Drag::Box { moved, .. }
                        if moved < CLICK =>
                    {
                        click(editor, stage, &view, panel, at, shift)
                    }
                    // The forms whose middles are in the rectangle, or
                    // for whole grids every form of theirs.
                    Drag::Box { from, .. } => {
                        let (low, high) = (from.min(at), from.max(at));
                        let within = |placed: &&Placed| {
                            let Some(grid) = editor.document.grid(placed.grid) else {
                                return false;
                            };
                            let (a, b) = placed.bounds();
                            let middle = (vec3(a) + vec3(b)) / 2.0 + vec3(placed.at);
                            let seen = view.on_screen(Vec3::from(grid.in_world(middle.to_array())));
                            seen.is_some_and(|p| p.cmpge(low).all() && p.cmple(high).all())
                        };
                        let inside = editor.document.forms().iter().filter(within);
                        let ids =
                            inside.flat_map(|placed| editor.group(placed.id, whole)).collect();
                        let _ = editor.apply(Command::Choose { ids, toggle: false });
                        // The tool is for the one rectangle.
                        panel.selecting = false;
                    }
                    _ => {}
                }
            }
            self.drag = Drag::Nothing;
        }

        // A form carried from the panel's list is shown where it would
        // stand, and is added there when it is let go. Not yet over the
        // view, it is its picture under the pointer. Let go anywhere but
        // over the view, it is not added.
        if let Some((form, dropped)) = panel.carried {
            let over = at.filter(|at| rect.contains(egui::pos2(at.x, at.y)));
            let onto = panel.onto(editor).and_then(|id| editor.document.grid(id));
            let started = editor.previews.form(form);
            let landed =
                over.zip(started).and_then(|(at, started)| landing(onto, &view, started, at));
            // On a grid with forms, it is shown set down clear of them, as
            // it will be added.
            let clear = |(placed, grid): (Placed, Grid)| match onto {
                Some(on) => (raised(&editor.document, Placed { grid: on.id, ..placed }), grid),
                None => (placed, grid),
            };
            match landed.map(clear) {
                Some((placed, _)) if dropped => panel.add(editor, form, Some(placed.at)),
                Some(landed) => self.carried = Some(landed),
                None => {
                    panel.thumb(form).into_iter().for_each(|form| crate::ui::carried(ctx, form))
                }
            }
            if dropped || !pointer.primary_down() {
                panel.carried = None;
            }
        }

        // Over the view and not over the panel.
        let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(rect);
        if let (Drag::Box { from, .. }, Some(at)) = (self.drag, at) {
            let drawn =
                egui::Rect::from_two_pos(egui::pos2(from.x, from.y), egui::pos2(at.x, at.y));
            let stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
            painter.rect_stroke(drawn, 0.0, stroke, egui::StrokeKind::Middle);
        }
        let scale = ctx.pixels_per_point();
        // The dot the pointer is over, or the one being dragged: it is
        // lit, and the pointer shows that it can be taken hold of.
        // What the pointer has hold of, or would take hold of if pressed:
        // a ring, an arrow or a dot. The pointer shows which way it moves,
        // and a dot is lit.
        let held = match (self.drag, at) {
            (Drag::Nothing, Some(at)) if over_view => {
                grip(editor, stage, &view, self.chosen, at, whole, arrows, rings)
                    .map(|grip| (grip, false))
            }
            (Drag::Side { .. } | Drag::Arrow { .. } | Drag::Ring { .. }, _) => {
                Some((self.drag, true))
            }
            _ => None,
        };
        // Over a form, or dragging one, the pointer is the move arrows:
        // a form is moved by taking hold of it. A dot, an arrow or a ring
        // under the pointer shows its own way instead.
        let on_form = match (self.drag, ray) {
            (Drag::Form { .. }, _) => true,
            (Drag::Nothing, Some(ray)) if over_view => stage.pick(view.eye, ray).is_some(),
            _ => false,
        };
        let icon = held.and_then(|(grip, _)| pointer_for(&view, &grip, at));
        if let Some(icon) = icon.or(on_form.then_some(egui::CursorIcon::Move)) {
            ctx.set_cursor_icon(icon);
        }
        let lit = match held {
            Some((Drag::Side { handle, was, .. }, _)) => Some((was.id, handle)),
            _ => None,
        };
        let rulers = panel.rulers;
        // A double click on a brick, with the rulers on, puts them along
        // that brick alone. Its first click selected the brick's form.
        let twice = pointer.button_double_clicked(egui::PointerButton::Primary) && over_view;
        if let (true, true, Some(ray)) = (twice, rulers, ray) {
            let hit = stage.pick(view.eye, ray);
            self.measured = hit.and_then(|hit| Some((*editor.document.get(hit.id)?, hit)));
        }
        // The brick is the one measured only while its form is selected
        // and as it was.
        let now = editor.selected().copied();
        self.measured = self.measured.filter(|(placed, _)| rulers && now == Some(*placed));
        let brick = self.measured.map(|(_, hit)| hit);
        let chosen = chosen_dot(editor, self.chosen).map(|(.., handle)| handle);
        let picked = self.chosen;
        let shown = Shown { whole, rulers, brick, arrows, rings, picked };
        // The slice tool's form shows its lines and no dots.
        if slicing.is_none() {
            draw(&painter, &mut self.marks, scale, lit, &view, editor, stage, shown);
        }
        if holding && !whole {
            faces(&painter, &view, editor, ray);
        }
        // While the slice tool is on, what to do next.
        if let Some(slicing) = &self.slicing {
            let corner = rect.right_bottom() - egui::vec2(14.0, 14.0);
            crate::ui::note(ctx, egui::Align2::RIGHT_BOTTOM, corner, &slicing.words(editor));
            if on_form {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        } else if let Drag::Form { upright, moved, .. } = self.drag {
            if moved >= CLICK {
                let key = if upright { "drag_level" } else { "drag_upright" };
                let corner = rect.right_bottom() - egui::vec2(14.0, 14.0);
                let words =
                    egui::RichText::new(crate::text::panel(key)).color(egui::Color32::WHITE);
                crate::ui::hint(ctx, egui::Align2::RIGHT_BOTTOM, corner, words);
            }
        } else if chosen.is_some() && !whole {
            // With a control point chosen, what the wheel does to it.
            let corner = rect.right_bottom() - egui::vec2(14.0, 14.0);
            let words =
                egui::RichText::new(crate::text::panel("pull_hint")).color(egui::Color32::WHITE);
            crate::ui::hint(ctx, egui::Align2::RIGHT_BOTTOM, corner, words);
        }
        flying
    }

    /// The keys of this frame. Returns whether a key that flies the camera
    /// is down.
    fn keys(
        &mut self,
        ctx: &egui::Context,
        editor: &mut Editor,
        fly: &mut Fly,
        panel: &mut Panel,
        controls: &Controls,
        seconds: f32,
    ) -> bool {
        let mut flying = false;
        let pressed: Vec<Action> = ctx.input(|input| {
            // The keys held, added up: two that are opposite come to none.
            let held = FLY.iter().filter(|(action, _)| controls.held(input, *action));
            let wish = held.fold([0.0; 3], |sum, (_, way)| [0, 1, 2].map(|a| sum[a] + way[a]));
            // Shift is the faster of its two speeds, as in the game.
            flying = fly.fly(wish, input.modifiers.shift, seconds);
            let once = [
                Action::Undo,
                Action::Redo,
                Action::Remove,
                Action::Copy,
                Action::Paste,
                Action::Console,
            ];
            once.into_iter().filter(|action| controls.pressed(input, *action)).collect()
        });
        for action in pressed {
            let id = editor.selected;
            let command = match (action, id) {
                (Action::Undo, _) => Command::Undo,
                (Action::Redo, _) => Command::Redo,
                // Every selected form, as one step.
                (Action::Remove, _) => {
                    for (n, id) in editor.chosen().into_iter().enumerate() {
                        let _ = editor.change_as(Command::Remove { id }, n == 0);
                    }
                    continue;
                }
                (Action::Copy, _) => {
                    let _ = editor.apply(Command::Copy { whole: panel.whole });
                    // And to the clipboard as a prefab, for the game.
                    #[cfg(not(target_arch = "wasm32"))]
                    if !editor.chosen().is_empty() {
                        let copied = crate::export::clipboard::copy(&editor.build_chosen());
                        let refused =
                            |why: String| crate::text::words!("panel", "not_done", why = why);
                        panel.notices.result(copied.map_err(refused));
                    }
                    continue;
                }
                // A prefab or a world copied in Explorer is opened. With
                // none there, what was copied here is pasted.
                (Action::Paste, _) => {
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(file) = crate::export::clipboard::file().filter(|file| !own(file)) {
                        panel.open(&file);
                        continue;
                    }
                    Command::Paste
                }
                (Action::Console, _) => {
                    panel.console.open();
                    continue;
                }
                _ => continue,
            };
            // None of these is refused: each acts on what is there, or
            // does nothing.
            let _ = editor.apply(command);
        }
        flying
    }

    /// One frame of the drag in hand. `shift` is whether Shift is down now:
    /// it is read every frame, so pressing it or letting it go part-way
    /// through a drag takes effect from there.
    fn dragged(&mut self, editor: &mut Editor, view: &View, at: Vec2, delta: Vec2, shift: bool) {
        // A form's place on its grid is in whole microbricks.
        let whole = |v: Vec3| -> [i32; 3] { std::array::from_fn(|a| v[a].round() as i32) };
        match &mut self.drag {
            Drag::Nothing => {}
            Drag::Empty { moved } | Drag::Box { moved, .. } => *moved += delta.length(),
            Drag::Form { id, upright, grab, from, was, back, alone, moved, begun } => {
                *moved += delta.length();
                if *moved < CLICK {
                    return;
                }
                // A form dragged is the form being edited. Dragged with
                // others selected, it is shown, and they stay selected.
                let others = &mut self.others;
                let together = !others.forms.is_empty() || !others.grids.is_empty();
                let _ = match together {
                    true => editor.apply(Command::Choose { ids: vec![*id], toggle: false }),
                    false => editor.apply(Command::Select(Some(*id))),
                };
                if *upright != shift {
                    // Those with it go on from where they are now, too.
                    for (placed, _) in &mut others.forms {
                        *placed = editor.document.get(placed.id).copied().unwrap_or(*placed);
                    }
                    for grid in &mut others.grids {
                        *grid = editor.document.grid(grid.id).copied().unwrap_or(*grid);
                    }
                    // Shift changed: the drag goes on from where the form
                    // is now, the other way. The point held has moved with
                    // the form.
                    let now = editor.document.get(*id).map_or(*was, |placed| placed.at);
                    *grab += back.inverse() * (vec3(now) - vec3(*was));
                    if let Some(grid) = alone {
                        let now = editor.document.grid(grid.id).map_or(grid.at, |grid| grid.at);
                        *grab += Vec3::from(now) - Vec3::from(grid.at);
                        grid.at = now;
                    }
                    (*was, *upright, *from) = (now, shift, view.along(at, *grab, Vec3::Z));
                    if !shift {
                        // Along the ground, the pointer is where it holds
                        // the form from here on.
                        *grab = view.on_level(at, grab.z).unwrap_or(*grab);
                    }
                }
                let by = if *upright {
                    Vec3::Z * (view.along(at, *grab, Vec3::Z) - *from)
                } else {
                    view.on_level(at, grab.z).map_or(Vec3::ZERO, |now| now - *grab)
                };
                let main = match alone {
                    // A whole grid goes where the pointer does in the
                    // world, with everything on it.
                    Some(grid) => {
                        let to = kept(grid.turn, (Vec3::from(grid.at) + by).to_array());
                        change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
                        None
                    }
                    // The pointer's move in the world, as a move on the grid.
                    None => Some((*id, whole(vec3(*was) + *back * by))),
                };
                others.moved(editor, begun, by, main);
            }
            Drag::Arrow { was, form, centre, axis, along, from, begun } => {
                let far = view.along(at, *centre, *along) - *from;
                // Within its grid by whole microbricks; a grid to any
                // place at all, where a level grid then keeps to whole
                // microbricks. Those selected with it go as far.
                let far = if form.is_some() { far.round() } else { far };
                let main = form.map(|placed| {
                    let mut to = placed.at;
                    to[*axis] += far as i32;
                    (placed.id, to)
                });
                if main.is_none() {
                    let to = kept(was.turn, (Vec3::from(was.at) + *along * far).to_array());
                    change(editor, begun, Command::MoveGrid { grid: was.id, at: to });
                }
                self.others.moved(editor, begun, *along * far, main);
            }
            Drag::Ring { was, middle, centre, axis, from, begun } => {
                let Some(now) = angle(view, at, *centre, *axis) else { return };
                let by = Quat::from_axis_angle(AXES[*axis], now - *from);
                let turn = (by * Quat::from_array(was.turn)).normalize();
                change(editor, begun, Command::TurnGrid { grid: was.id, turn: turn.to_array() });
                // The grid turns about the middle of what is on it, not
                // about its origin: it is moved so that the middle stays.
                let to = kept(turn.to_array(), (*centre - turn * *middle).to_array());
                change(editor, begun, Command::MoveGrid { grid: was.id, at: to });
                // The grids selected with it turn as far about the same
                // centre.
                self.others.turned(editor, begun, by, *centre);
            }
            Drag::Side { handle, from, was, stand, begun } => {
                let now = stand.pulled(view, was, *handle, at);
                let [cells, second] = [0, 1].map(|way| (now[way] - from[way]).round() as i64);
                // How far the dot is from the point the form grows from,
                // and how much further the pointer has taken it.
                let reach = (stand.side(was, *handle).0 - stand.grows_from()).length();
                let away = now[2] - from[2];
                // The dot's own setting, or with Shift the settings that
                // resize the form evenly: each by its own gain. They are
                // set together, so the form is settled once.
                let own = [(handle.setting, handle.gain)];
                let changed = if shift { handle.even } else { &own };
                // A dot whose own setting is not among those is a stretch:
                // resized evenly, the form is first as it is unstretched,
                // so a stretched circle becomes a circle and then grows.
                let stretch = changed.iter().all(|(setting, _)| *setting != handle.setting);
                let mut from = was.form.unstretched().filter(|_| stretch).unwrap_or(was.form);
                // And the settings that are to be alike are made so.
                for &setting in handle.alike.iter().filter(|_| shift) {
                    from.set(setting, from.get(handle.setting));
                }
                let mut form = from;
                if shift && handle.scaled {
                    // In proportion, about the point the form grows from:
                    // as many times what it was as the dot is now further
                    // from that point. A drag away from it is larger and
                    // towards it smaller, whichever way that is on the
                    // screen.
                    let times = ((reach + away) / reach.max(1.0)).max(0.05) as f64;
                    for &(setting, _) in changed {
                        form.set(setting, (from.get(setting) as f64 * times).round() as i64);
                    }
                } else {
                    for &(setting, gain) in changed {
                        form.set(setting, from.get(setting) + gain * cells);
                    }
                }
                if let Some((setting, ..)) = handle.also.filter(|_| !shift) {
                    form.set(setting, from.get(setting) + second);
                }
                let id = was.id;
                change(editor, begun, Command::Shape { id, form });
                let Some(grown) = editor.document.get(id).copied() else { return };
                let (before, after) = (was.bounds(), grown.bounds());
                if handle.anchored {
                    let to = match shift {
                        // Evenly: the middle of the form stays where it was.
                        true => middle_kept(was, &grown),
                        // The opposite side stays where it was: the form
                        // is moved by however far that side would have gone.
                        false => {
                            let (mut to, a) = (was.at, handle.axis);
                            to[a] += if handle.high {
                                before.0[a] - after.0[a]
                            } else {
                                before.1[a] - after.1[a]
                            };
                            to
                        }
                    };
                    change(editor, begun, Command::Move { id, at: to });
                }
                // With Shift, the forms selected with it are resized as
                // many times what they were as it is, along the dot's axis.
                if shift {
                    let a = handle.axis;
                    let size = |b: ([i32; 3], [i32; 3])| (b.1[a] - b.0[a]).max(1) as f64;
                    self.others.resized(editor, begun, size(after) / size(before));
                }
            }
        }
    }
}

/// What is drawn over the selected form.
#[derive(Clone, Copy)]
struct Shown {
    /// Whether whole grids are worked on, and not the forms within one.
    whole: bool,
    rulers: bool,
    /// The one brick the rulers are along, if not the whole form.
    brick: Option<Hit>,
    arrows: bool,
    rings: bool,
    /// The control point chosen, by its form and its dot's setting: a
    /// double arrow shows its pull, and the dots folded away with it are
    /// shown.
    picked: Option<(u32, usize)>,
}

/// Where the arrows stand and the three ways they point. For a whole grid
/// they stand at the middle of what is on it and point along the world's
/// axes. For a form within a grid they stand at the form's middle and
/// point along the grid's axes, which the form keeps to.
fn pointers(
    editor: &Editor,
    whole: bool,
    placed: &Placed,
    grid: &Grid,
    stand: &Stand,
) -> Option<(Vec3, [Vec3; 3])> {
    if whole {
        return hub(&editor.document, grid).map(|(_, centre)| (centre, AXES));
    }
    let (low, high) = placed.bounds();
    Some((stand.point((vec3(low) + vec3(high)) / 2.0), AXES.map(|axis| stand.turn * axis)))
}

/// The pointer to show over a ring, an arrow or a dot: the resize arrows
/// that lie nearest the way it moves on the screen. An arrow moves along
/// a line, and so does a dot with one setting; a ring moves along itself,
/// round its middle. A dot that moves two ways, as a spline's control
/// point does, shows the four arrows of a move.
fn pointer_for(view: &View, grip: &Drag, at: Option<Vec2>) -> Option<egui::CursorIcon> {
    let (from, along) = match *grip {
        Drag::Side { handle, .. } if handle.also.is_some() => return Some(egui::CursorIcon::Move),
        Drag::Side { handle, was, stand, .. } => {
            let (from, along, _) = stand.side(&was, handle);
            (from, along)
        }
        Drag::Arrow { centre, along, .. } => (centre, along),
        Drag::Ring { centre, axis, .. } => {
            let out = view.on_plane(at?, centre, AXES[axis])? - centre;
            (centre + out, AXES[axis].cross(out).normalize_or_zero())
        }
        _ => return None,
    };
    // A step along it that is small beside its distance, so that both of
    // its ends are in front of the eye.
    let step = along * (from - view.eye).length() * 0.05;
    let way = view.on_screen(from + step)? - view.on_screen(from)?;
    // The screen's y runs downward. Eighths of a turn, from level.
    let eighth = (way.y.atan2(way.x) / std::f32::consts::FRAC_PI_4).round() as i32;
    Some(match eighth.rem_euclid(4) {
        0 => egui::CursorIcon::ResizeHorizontal,
        1 => egui::CursorIcon::ResizeNwSe,
        2 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeNeSw,
    })
}

/// The ring, arrow or dot of the selected form that a press at `at` takes
/// hold of, if it is on one.
fn grip(
    editor: &Editor,
    stage: &Stage,
    view: &View,
    chosen: Option<(u32, usize)>,
    at: Vec2,
    whole: bool,
    arrows: bool,
    rings: bool,
) -> Option<Drag> {
    let on_screen = |world: Vec3| view.on_screen(world);
    let all = active(editor);
    let &(_, grid, _) = all.last()?;
    // Of the rings, or of the arrows, the one nearest the press is taken:
    // two of them often cross on the screen.
    let nearest = |distances: [Option<f32>; 3]| {
        let within = distances.into_iter().enumerate().filter_map(|(axis, d)| Some((axis, d?)));
        within.filter(|(_, d)| *d <= REACH).min_by(|a, b| a.1.total_cmp(&b.1))
    };
    // The rings turn the selected form's grid.
    if let Some((middle, centre)) = hub(&editor.document, &grid).filter(|_| rings) {
        let size = (centre - view.eye).length();
        let distance = |axis: usize| {
            let points: Vec<Vec2> = ring(centre, axis, RING * size).filter_map(on_screen).collect();
            points.windows(2).map(|pair| from_segment(at, pair[0], pair[1])).min_by(f32::total_cmp)
        };
        if let Some((axis, _)) = nearest([0, 1, 2].map(distance)) {
            if let Some(from) = angle(view, at, centre, axis) {
                return Some(Drag::Ring { was: grid, middle, centre, axis, from, begun: false });
            }
        }
    }
    // The arrows of the selected form's grid, or within a grid those of
    // every form selected: the nearest.
    let forms = if whole { &all[all.len() - 1..] } else { &all[..] };
    if arrows {
        let near = forms.iter().filter_map(|(placed, grid, stand)| {
            let (centre, ways) = pointers(editor, whole, placed, grid, stand)?;
            let size = (centre - view.eye).length();
            let distance = |axis: usize| {
                let (a, b) = (on_screen(centre)?, on_screen(centre + ways[axis] * ARROW * size)?);
                Some(from_segment(at, a, b))
            };
            let (axis, far) = nearest([0, 1, 2].map(distance))?;
            let (along, form) = (ways[axis], (!whole).then_some(*placed));
            let from = view.along(at, centre, along);
            Some((far, Drag::Arrow { was: *grid, form, centre, axis, along, from, begun: false }))
        });
        if let Some((_, drag)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some(drag);
        }
    }
    // A whole grid has no dots: they are a form's. Of the dots of every
    // form selected, the nearest.
    if whole {
        return None;
    }
    let near = all.iter().filter_map(|(placed, _, stand)| {
        let handle = stand.dot_under(view, stage, placed, chosen, at)?;
        let far = on_screen(stand.dot(view, placed, handle))?.distance(at);
        let from = stand.pulled(view, placed, handle, at);
        Some((far, Drag::Side { handle, from, was: *placed, stand: *stand, begun: false }))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, drag)| drag)
}

/// What a press at `at` takes hold of (see the top of this file).
fn press(
    editor: &Editor,
    stage: &Stage,
    view: &View,
    chosen: Option<(u32, usize)>,
    at: Vec2,
    shift: bool,
    whole: bool,
    arrows: bool,
    rings: bool,
) -> Drag {
    if let Some(grip) = grip(editor, stage, view, chosen, at, whole, arrows, rings) {
        return grip;
    }
    let ray = view.ray(at);
    let hit = stage.pick(view.eye, ray).and_then(|hit| {
        let placed = editor.document.get(hit.id)?;
        Some((placed, editor.document.grid(placed.grid)?, hit.far))
    });
    match hit {
        Some((placed, grid, far)) => {
            let grab = view.eye + ray * far;
            Drag::Form {
                id: placed.id,
                upright: shift,
                grab,
                from: view.along(at, grab, Vec3::Z),
                was: placed.at,
                back: Quat::from_array(grid.turn).inverse(),
                alone: whole.then_some(*grid),
                moved: 0.0,
                begun: false,
            }
        }
        None => Drag::Empty { moved: 0.0 },
    }
}

/// Whether a file on the clipboard is the prefab this editor put there by
/// its own Copy: then what was copied is pasted as forms, beside where it
/// was copied from, and the file is not opened over them.
#[cfg(not(target_arch = "wasm32"))]
fn own(file: &std::path::Path) -> bool {
    crate::export::clipboard::prefab_path().is_ok_and(|ours| ours == file)
}

/// A click in the view: on a form, selects it, or takes its colour for the
/// selected form if the panel's pick is on; on nothing, selects nothing.
/// With the panel's tool on, or Shift held, the form is selected with
/// those that are, and is the one whose settings the panel shows; or, if
/// it was selected, no longer. Where whole grids are worked on, a form
/// stands for every form on its grid.
fn click(
    editor: &mut Editor,
    stage: &Stage,
    view: &View,
    panel: &mut Panel,
    at: Vec2,
    shift: bool,
) {
    let more = panel.selecting || shift;
    let hit = stage.pick(view.eye, view.ray(at)).map(|hit| hit.id);
    let colour = hit.and_then(|id| editor.document.get(id)).map(|placed| placed.colour);
    let group = hit.map(|id| editor.group(id, panel.whole));
    let command = match (std::mem::take(&mut panel.picking), editor.selected, colour, group) {
        (true, Some(id), Some(colour), _) => Command::Paint { id, colour },
        (_, _, _, Some(ids)) if more => Command::Choose { ids, toggle: true },
        // With the tool, a click on nothing leaves what is selected.
        (_, _, _, None) if more => return,
        _ => Command::Select(hit),
    };
    let _ = editor.apply(command);
    // A whole grid: the rest of its forms with the one clicked.
    if let Some(ids) = hit.filter(|_| !more && panel.whole).map(|id| editor.group(id, true)) {
        let _ = editor.apply(Command::Choose { ids, toggle: false });
    }
}

/// What stands over the selected form: its white dots, its rulers if they
/// are on, and its grid's arrows and rings while their keys are held.
#[allow(clippy::too_many_arguments)]
fn draw(
    painter: &egui::Painter,
    marks: &mut Vec<Mark>,
    scale: f32,
    lit: Option<(u32, Handle)>,
    view: &View,
    editor: &Editor,
    stage: &Stage,
    shown: Shown,
) {
    let Shown { whole, rulers, brick, arrows, rings, picked } = shown;
    let all = active(editor);
    let Some(&(placed, grid, stand)) = all.last() else { return };
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    if rulers {
        // Along the whole form, or along the one brick being measured.
        let (low, high) = brick.map_or(placed.bounds(), |hit| (hit.brick.min, hit.brick.max()));
        let world = |local: Vec3| match brick {
            Some(hit) => hit.model.transform_point3(local),
            None => stand.point(local),
        };
        let place = |local: Vec3| point(world(local));
        // Only the numbers are asked about one at a time: a ray each.
        let seen = |local: Vec3| {
            let at = world(local);
            point(at).filter(|_| !Stand::hidden(view, stage, at))
        };
        crate::ruler::draw(painter, marks, scale, world, place, seen, view.eye, low, high);
    }
    // The dots of every form selected: balls the card draws, and hides
    // where a form is in front. The one under the pointer is lit.
    for (placed, _, stand) in all.iter().filter(|_| !whole) {
        let dots = dots(placed, picked);
        for handle in &dots {
            let looks = if handle.sizing { SIZING_LOOKS } else { DOT_LOOKS };
            let (colour, opaque) = looks[(Some((placed.id, *handle)) == lit) as usize];
            marks.push(ball(stand.dot(view, placed, *handle), 2.0 * DOT * scale, colour, opaque));
        }
        // The thin lines that tie one dot to another: a spline's control
        // points in turn, which its curve is drawn towards and not
        // through, and a path's handles to their anchors.
        let dot = |handle: &Handle| point(stand.dot(view, placed, *handle));
        for handle in &dots {
            let other = dots.iter().find(|other| Some(other.setting) == handle.tied);
            if let Some((from, to)) = other.and_then(|other| Some((dot(handle)?, dot(other)?))) {
                painter.line_segment([from, to], egui::Stroke::new(1.0, WHITE.gamma_multiply(0.6)));
            }
        }
    }
    // The chosen point's double arrow.
    if let Some((placed, stand, handle)) = chosen_dot(editor, picked).filter(|_| !whole) {
        let middle = point(stand.dot(view, &placed, handle));
        let heads = middle.zip(arrow(view, &placed, &stand, handle));
        if let Some((middle, [from, to])) = heads {
            for head in [from, to].into_iter().filter_map(point) {
                painter.arrow(middle, head - middle, egui::Stroke::new(2.5, WHITE));
            }
        }
    }
    // The arrows of the selected form's grid, or within a grid those of
    // every form selected.
    let forms = if whole { &all[all.len() - 1..] } else { &all[..] };
    for (placed, grid, stand) in forms.iter().filter(|_| arrows) {
        let Some((centre, ways)) = pointers(editor, whole, placed, grid, stand) else { continue };
        let size = (centre - view.eye).length();
        for axis in 0..3 {
            let (Some(a), Some(b)) = (point(centre), point(centre + ways[axis] * ARROW * size))
            else {
                continue;
            };
            painter.line_segment([a, b], egui::Stroke::new(5.0, INK));
            painter.line_segment([a, b], egui::Stroke::new(3.0, AXIS[axis]));
            // The head: a triangle at the far end, pointing along the arrow.
            let along = (b - a).normalized();
            let across = egui::vec2(-along.y, along.x);
            let head = vec![b + along * 12.0, b + across * 6.0, b - across * 6.0];
            painter.add(egui::Shape::convex_polygon(head, AXIS[axis], egui::Stroke::new(1.0, INK)));
        }
    }
    let Some((_, centre)) = hub(&editor.document, &grid) else { return };
    let size = (centre - view.eye).length();
    if rings {
        for axis in 0..3 {
            let points: Vec<egui::Pos2> =
                ring(centre, axis, RING * size).filter_map(point).collect();
            painter.add(egui::Shape::line(points.clone(), egui::Stroke::new(5.0, INK)));
            painter.add(egui::Shape::line(points, egui::Stroke::new(3.0, AXIS[axis])));
        }
    }
}

/// The box of faces, drawn round the selected form while the turning key
/// is held: a face for each of the six ways the form's top may face in its
/// grid, the one the cursor chooses lit and named, the one it
/// faces now outlined.
fn faces(painter: &egui::Painter, view: &View, editor: &Editor, ray: Option<Vec3>) {
    for (placed, _, stand) in active(editor) {
        faces_of(painter, view, &placed, &stand, ray);
    }
}

/// The box of faces round one form (see [`faces`]).
fn faces_of(
    painter: &egui::Painter,
    view: &View,
    placed: &Placed,
    stand: &Stand,
    ray: Option<Vec3>,
) {
    let placed = *placed;
    let (middle, half) = stand.case(&placed);
    // With no cursor in the view, the way it faces now is the one chosen.
    let now = up_of(placed.quarter);
    let chosen = ray.map_or(now, |ray| stand.face(&placed, view, ray));
    // A face's middle and its four corners, in the world.
    let face = |f: usize| {
        let (n, u, v) = (along(f), Vec3::AXES[(f / 2 + 1) % 3], Vec3::AXES[(f / 2 + 2) % 3]);
        let at = |a: f32, b: f32| middle + stand.turn * ((n + u * a + v * b) * half);
        (at(0.0, 0.0), [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, b)| at(a, b)))
    };
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    // The far faces first, so that the near ones are painted over them.
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|a, b| {
        let far = |f: &usize| (face(*f).0 - view.eye).length_squared();
        far(b).total_cmp(&far(a))
    });
    for f in order {
        let Some(corners) = face(f).1.iter().map(|c| point(*c)).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let fill = if f == chosen { CHOSEN } else { OTHER };
        let stroke =
            if f == now { egui::Stroke::new(2.5, NOW) } else { egui::Stroke::new(1.0, WHITE) };
        painter.add(egui::Shape::convex_polygon(corners, fill, stroke));
    }
    if let Some(at) = point(face(chosen).0) {
        let face = FACES[chosen];
        let said = match chosen == now {
            true => crate::text::words!("turning", "already", face = face),
            false => crate::text::words!("turning", "let_go", face = face),
        };
        // A dark copy under the light one reads against bricks and sky alike.
        let font = egui::FontId::proportional(14.0);
        let above = egui::Align2::CENTER_BOTTOM;
        painter.text(at + egui::vec2(1.0, 1.0), above, &said, font.clone(), INK);
        painter.text(at, above, said, font, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: egui::Vec2 = egui::vec2(1200.0, 800.0);

    /// An editor with one selected cube, a camera on it, and the pieces a
    /// frame needs. The mouse and keys are driven by `frame`.
    struct Rig {
        context: egui::Context,
        viewport: Viewport,
        editor: Editor,
        fly: Fly,
        panel: Panel,
        controls: Controls,
        /// The time egui is told, which each frame moves on.
        clock: f64,
        /// The pointer the last frame asked for.
        icon: egui::CursorIcon,
    }

    impl Rig {
        fn new() -> Rig {
            let editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
            let fly = Fly::framing(Vec3::splat(-10.0), Vec3::splat(25.0), [35.0, 30.0, 1.0]);
            Rig {
                context: egui::Context::default(),
                viewport: Viewport::default(),
                editor,
                fly,
                panel: Panel::default(),
                controls: Controls::default(),
                clock: 0.0,
                icon: egui::CursorIcon::Default,
            }
        }

        fn view(&self) -> View {
            View::new(&self.fly.camera(), Vec2::new(SIZE.x, SIZE.y))
        }

        /// Where a point of the world is in the window.
        fn at(&self, world: Vec3) -> egui::Pos2 {
            let p = self.view().on_screen(world).expect("in view");
            egui::pos2(p.x, p.y)
        }

        /// One frame with these events and no others. Returns whether the
        /// view says the camera is flying.
        fn frame(&mut self, events: Vec<egui::Event>, shift: bool) -> bool {
            self.frame_with(events, egui::Modifiers { shift, ..Default::default() })
        }

        fn frame_with(&mut self, mut events: Vec<egui::Event>, modifiers: egui::Modifiers) -> bool {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
            self.clock += 0.016;
            let time = Some(self.clock);
            let input =
                egui::RawInput { screen_rect: Some(rect), events, time, ..Default::default() };
            let stage = Stage::built(&self.editor);
            let Rig { context, viewport, editor, fly, panel, controls, icon, .. } = self;
            let mut flying = false;
            let mut output = context.run_ui(input, |ui| {
                flying =
                    viewport.show(ui.ctx(), rect, editor, &stage, fly, panel, controls, true, 0.016)
            });
            *icon = output.platform_output.cursor_icon;
            // No card here: the panel's textures are not made.
            output.textures_delta.clear();
            flying
        }

        /// Holds a key down from now on, or lets it go.
        fn key(&mut self, key: egui::Key, pressed: bool) -> bool {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            self.frame(vec![event], false)
        }

        /// Lets a third of a second go by: long enough that a key held
        /// is a hold and not a tap.
        fn wait(&mut self) {
            for _ in 0..20 {
                self.frame(Vec::new(), false);
            }
        }

        /// Presses at `from`, moves to `to` in steps, and lets go.
        fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, shift: bool) {
            self.drag_as(egui::PointerButton::Primary, from, to, shift)
        }

        fn drag_with(&mut self, button: egui::PointerButton, from: egui::Pos2, to: egui::Pos2) {
            self.drag_as(button, from, to, false)
        }

        fn drag_as(
            &mut self,
            with: egui::PointerButton,
            from: egui::Pos2,
            to: egui::Pos2,
            shift: bool,
        ) {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: with,
                pressed,
                modifiers: egui::Modifiers { shift, ..Default::default() },
            };
            self.frame(vec![egui::Event::PointerMoved(from)], shift);
            self.frame(vec![button(from, true)], shift);
            for step in 1..=8 {
                let pos = from + (to - from) * (step as f32 / 8.0);
                self.frame(vec![egui::Event::PointerMoved(pos)], shift);
            }
            self.frame(vec![button(to, false)], shift);
        }

        fn cube(&self) -> Placed {
            self.editor.document.forms()[0]
        }

        /// The form's settings, in its table's order.
        fn settings<const N: usize>(&self) -> [i64; N] {
            std::array::from_fn(|i| self.cube().form.get(i))
        }

        /// Drags the dot that `is` picks, `by` microbricks outward.
        fn pull(&mut self, is: impl Fn(&Handle) -> bool, by: f32, shift: bool) {
            let placed = self.cube();
            let handle = placed.handles().into_iter().find(is).expect("such a dot");
            let (dot, outward) = self.dot(&placed, handle);
            let (from, to) = (self.at(dot), self.at(dot + outward * by));
            self.drag(from, to, shift);
        }

        fn grid(&self) -> Grid {
            self.editor.document.grids()[0]
        }

        fn stand(&self) -> Stand {
            Stand::of(&self.grid(), &self.cube())
        }

        /// Where a handle's dot is drawn, and the way its side moves out.
        fn dot(&self, placed: &Placed, handle: Handle) -> (Vec3, Vec3) {
            let stand = self.stand();
            (stand.dot(&self.view(), placed, handle), stand.side(placed, handle).1)
        }

        /// The middle of what is on the cube's grid, in the world.
        fn centre(&self) -> Vec3 {
            hub(&self.editor.document, &self.grid()).unwrap().1
        }

        /// A point on the cube's top, in the world, clear of the white dot
        /// in the top's middle: a point of its bricks that the camera sees.
        fn top(&self) -> Vec3 {
            let high = vec3(self.cube().bounds().1);
            self.stand().point(Vec3::new(4.5, 3.5, high.z))
        }
    }

    /// A form carried from the panel's list and let go over the view is
    /// added with its middle under the pointer: on the same grid, whether
    /// or not a form is selected, or on a grid of its own where the panel
    /// says a new grid. Until it is let go it is shown in that same place
    /// and is not added, and one no longer held is carried no more.
    #[test]
    fn a_form_let_go_over_the_view_is_added_under_the_pointer() {
        for (selected, new_grid) in [(true, false), (false, false), (false, true)] {
            let mut rig = Rig::new();
            rig.panel.new_grid = new_grid;
            if !selected {
                rig.editor.apply(Command::Select(None)).unwrap();
            }
            let ground = Vec3::new(40.0, -30.0, 0.0);
            let over = egui::Event::PointerMoved(rig.at(ground));
            rig.panel.carried = Some(("circle", true));
            rig.frame(vec![over.clone()], false);
            let [_, added] = *rig.editor.document.forms() else { panic!("one form added") };
            let grid = *rig.editor.document.grid(added.grid).unwrap();
            assert_eq!(grid.id == rig.grid().id, !new_grid, "selected {selected}");
            let (low, high) = added.bounds();
            let middle = (vec3(low) + vec3(high)) / 2.0 + vec3(added.at);
            let stands =
                Vec3::from(grid.in_world([middle.x, middle.y, (low[2] + added.at[2]) as f32]));
            assert!((stands - ground).abs().max_element() <= 0.5, "{stands} is not {ground}");
            assert_eq!(rig.panel.carried, None);

            // Carried and not let go, it is shown there and not added: on
            // the same grid, set down on the one just added there.
            rig.panel.carried = Some(("circle", false));
            rig.frame(vec![over], false);
            let (shown, on) = rig.viewport.carried.expect("shown where it would stand");
            assert_eq!((shown.id, shown.form), (CARRIED, added.form));
            if new_grid {
                // A grid of its own again, on the ground, where it stands.
                assert_eq!((on.at, shown.at[2]), ([0.0; 3], 0));
            } else {
                assert_eq!(shown.at[..2], added.at[..2]);
                let depth = added.bounds().1[2] - added.bounds().0[2];
                assert_eq!(shown.at[2], added.at[2] + depth, "on top of the circle added there");
                assert_eq!((on.at, on.turn), (grid.at, grid.turn));
            }
            assert_eq!((rig.editor.document.forms().len(), rig.panel.carried), (2, None));
        }
    }

    /// A form carried over another on the grid it goes on is shown set
    /// down on top of it, where it will be added, and not inside it.
    #[test]
    fn a_form_carried_over_another_is_shown_and_added_on_top_of_it() {
        let mut rig = Rig::new();
        let cube = rig.cube();
        let top = cube.at[2] + cube.bounds().1[2];
        let over = egui::Event::PointerMoved(rig.at(Vec3::new(8.0, 8.0, 0.0)));
        rig.panel.carried = Some(("circle", false));
        rig.frame(vec![over.clone()], false);
        let (shown, _) = rig.viewport.carried.expect("shown where it would stand");
        assert!(shown.at[2] + shown.bounds().0[2] >= top, "shown on top: {:?}", shown.at);
        rig.panel.carried = Some(("circle", true));
        rig.frame(vec![over], false);
        let added = *rig.editor.document.forms().last().unwrap();
        assert_eq!(added.at, shown.at, "added where it was shown");
    }

    /// The flip key held shows the three axes where the pointer was, at
    /// once, and a click on one flips the selected form along that axis of
    /// its grid. Let go, the axes are gone: a click there is the view's
    /// again. The key never moves the camera.
    #[test]
    fn the_flip_key_held_shows_the_axes_to_flip_along() {
        let mut rig = Rig::new();
        let camera = rig.fly.camera();
        rig.key(egui::Key::F, true);
        rig.key(egui::Key::F, false);
        assert!(!rig.panel.fit, "a tap does not fit");
        // Off the cube, where a click that misses the axes flips nothing,
        // and far enough from the edges for the axes to stand round it.
        let place = egui::pos2(SIZE.x / 2.0, 40.0);
        let click = |rig: &mut Rig| {
            for pressed in [true, false] {
                let button = egui::PointerButton::Primary;
                let modifiers = Default::default();
                let event = egui::Event::PointerButton { pos: place, button, pressed, modifiers };
                rig.frame(vec![event], false);
            }
        };
        rig.frame(vec![egui::Event::PointerMoved(place)], false);
        rig.key(egui::Key::F, true);
        // A frame for egui to lay the axes out, and they are there.
        rig.frame(Vec::new(), false);
        let before = rig.cube();
        // The middle of the three is Y.
        click(&mut rig);
        let Command::Fold { flip, .. } = crate::console::flipped(&before, 1) else { panic!() };
        assert_eq!(rig.cube().flip, flip, "flipped along y");
        // Let go over the button just clicked: no second flip.
        rig.key(egui::Key::F, false);
        assert_eq!(rig.cube().flip, flip, "one flip for a click and a let go");
        assert!(!rig.panel.fit, "a hold does not fit");
        click(&mut rig);
        assert_eq!(rig.cube().flip, flip, "the axes are gone");
        // That click, on the view, let the cube go: chosen again, held
        // again with the pointer on Y, and let go, it flips back.
        rig.editor.apply(Command::Select(Some(before.id))).unwrap();
        rig.key(egui::Key::F, true);
        rig.frame(vec![egui::Event::PointerMoved(place)], false);
        // A few frames held, as a hand holds a key: egui finds what is
        // under the pointer from the frame before.
        rig.wait();
        rig.key(egui::Key::F, false);
        assert_eq!(rig.cube().flip, before.flip, "let go over Y, it flipped back");
        assert_eq!(rig.fly.camera().eye, camera.eye, "the camera stayed");
    }

    #[test]
    fn dragging_a_form_moves_it_along_the_ground_as_one_undo() {
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(10.0, -6.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!(rig.cube().at, [10, -6, 0]);
        assert_eq!(rig.grid().at, [0.0; 3], "the form moved on its grid; the grid stood still");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube().at, [0, 0, 0], "the whole drag is one step");
    }

    /// A spline's dot moves its point both ways, and however far it is
    /// pulled the spline has the points it had: none is added or moved
    /// but the one. Taking hold of the dot chooses its point. The wheel
    /// then changes that point's pull, wherever the pointer is, and the
    /// view stays where it is. A press on anything else lets the point
    /// go, and the wheel moves the view as before.
    #[test]
    fn a_splines_point_is_chosen_by_its_dot_and_pulled_by_the_wheel() {
        let mut rig = Rig::new();
        rig.editor = Editor::new(Document::of(Form::new("spline").unwrap()), Vec::new());
        let before = rig.cube();
        rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
        // The second point's x, with its y after it and then its pull.
        let second = 6 + 3;
        let wheel = |notches: f32| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, notches * NOTCH),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        // Until a point is chosen, the wheel moves the view.
        let handle = before.handles().into_iter().find(|h| h.setting == second).unwrap();
        let at = rig.at(rig.dot(&before, handle).0);
        let eye = rig.view().eye;
        rig.frame(vec![egui::Event::PointerMoved(at)], false);
        rig.frame(vec![wheel(-2.0)], false);
        for _ in 0..30 {
            rig.frame(Vec::new(), false);
        }
        assert_eq!(rig.cube().form, before.form);
        assert_ne!(rig.view().eye, eye, "the view moved");
        // A pull of the dot moves the point alone, and chooses it.
        rig.pull(|h| h.setting == second, 12.0, false);
        let pulled = rig.cube();
        assert_eq!(pulled.form.get(5), 6, "as many points as it had");
        assert!(pulled.form.get(second) > before.form.get(second) + 8);
        let others =
            (0..6).filter(|point| *point != 1).flat_map(|point| [6 + 3 * point, 7 + 3 * point]);
        assert!(others.into_iter().all(|at| pulled.form.get(at) == before.form.get(at)));
        // The wheel at the chosen point's dot raises its pull. The camera
        // is put back round the form first: the pull took the point out
        // past the foot of the screen.
        let (low, high) = pulled.bounds();
        rig.fly = Fly::framing(vec3(low), vec3(high), [35.0, 30.0, 1.0]);
        let handle = pulled.handles().into_iter().find(|h| h.setting == second).unwrap();
        let at = rig.at(rig.dot(&pulled, handle).0);
        let eye = rig.view().eye;
        rig.frame(vec![egui::Event::PointerMoved(at)], false);
        rig.frame(vec![wheel(3.0)], false);
        for _ in 0..30 {
            rig.frame(Vec::new(), false);
        }
        let raised = rig.cube().form;
        assert!(raised.get(second + 2) > pulled.form.get(second + 2), "{}", raised.get(second + 2));
        assert_eq!((raised.get(second), rig.view().eye), (pulled.form.get(second), eye));
        // Turned back, it is lowered again.
        rig.frame(vec![wheel(-6.0)], false);
        for _ in 0..30 {
            rig.frame(Vec::new(), false);
        }
        assert!(rig.cube().form.get(second + 2) < pulled.form.get(second + 2));
        // Far from the point, the wheel is still its pull's.
        let low = rig.cube().form.get(second + 2);
        rig.frame(vec![egui::Event::PointerMoved(egui::pos2(40.0, 40.0))], false);
        rig.frame(vec![wheel(2.0)], false);
        for _ in 0..30 {
            rig.frame(Vec::new(), false);
        }
        assert!(rig.cube().form.get(second + 2) > low && rig.view().eye == eye);
        // The depth has a dot of its own. Taking hold of it lets the
        // point go: the wheel moves the view again.
        rig.pull(|h| h.sizing && h.setting == 1, 3.0, false);
        let form = rig.cube().form;
        assert_eq!(form.get(1), 4, "the depth, from 1");
        rig.frame(vec![wheel(2.0)], false);
        for _ in 0..30 {
            rig.frame(Vec::new(), false);
        }
        assert!(rig.cube().form == form && rig.view().eye != eye, "the view moved");
    }

    /// A Bezier path that is an arch through three anchors: the handle
    /// the second leaves by is 12 along x from it.
    fn arch_path() -> Form {
        let mut path = Form::new("bezier").unwrap();
        let anchors = [[-24, 0, 0, 0, 0, 12], [0, 16, -12, 0, 12, 0], [24, 0, 0, 12, 0, 0]];
        path.set(5, anchors.len() as i64);
        let settings = anchors.iter().flatten().enumerate();
        settings.for_each(|(at, value)| path.set(6 + at, *value));
        path
    }

    /// Over a dot that moves two ways, as a path's anchor does, the
    /// pointer is the four arrows of a move, and stays so while the dot
    /// is dragged. Over a dot with one setting it is the two arrows of a
    /// resize.
    #[test]
    fn over_a_dot_that_moves_two_ways_the_pointer_is_the_move_arrows() {
        let mut rig = Rig::new();
        rig.editor = Editor::new(Document::of(arch_path()), Vec::new());
        let placed = rig.cube();
        rig.editor.apply(Command::Choose { ids: vec![placed.id], toggle: false }).unwrap();
        let resizes = [
            egui::CursorIcon::ResizeHorizontal,
            egui::CursorIcon::ResizeVertical,
            egui::CursorIcon::ResizeNwSe,
            egui::CursorIcon::ResizeNeSw,
        ];
        // The sizes' dots first: the drag at the end changes the form.
        let mut handles = placed.handles();
        handles.sort_by_key(|handle| handle.also.is_some());
        for handle in handles {
            let (dot, outward) = rig.dot(&placed, handle);
            let at = rig.at(dot);
            rig.frame(vec![egui::Event::PointerMoved(at)], false);
            rig.frame(Vec::new(), false);
            match handle.also {
                Some(_) => assert_eq!(rig.icon, egui::CursorIcon::Move, "a control point"),
                None => assert!(resizes.contains(&rig.icon), "a size: {:?}", rig.icon),
            }
            if handle.also.is_some() {
                let button = egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                };
                rig.frame(vec![button], false);
                rig.frame(vec![egui::Event::PointerMoved(rig.at(dot + outward * 2.0))], false);
                assert_eq!(rig.icon, egui::CursorIcon::Move, "while it is dragged");
                break;
            }
        }
    }

    /// A path's handles are put away until their anchor is chosen: a
    /// drag where a handle's dot would be takes hold of no handle. With
    /// the anchor chosen, by taking hold of its dot, the handle's dot is
    /// there and moves the handle alone, and the anchor stays chosen. A
    /// press on another dot puts the handles away again.
    #[test]
    fn a_paths_handles_are_shown_for_the_anchor_chosen() {
        let mut rig = Rig::new();
        rig.editor = Editor::new(Document::of(arch_path()), Vec::new());
        let before = rig.cube();
        rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
        // The second anchor's x, and the x of the handle it leaves by.
        let (anchor, leaves) = (6 + 6, 6 + 6 + 4);
        let handles =
            |rig: &Rig| -> [i64; 2] { [leaves, leaves + 1].map(|at| rig.cube().form.get(at)) };
        rig.pull(|h| h.setting == leaves, 6.0, false);
        assert_eq!(handles(&rig), [12, 0], "put away, it is not taken hold of");
        rig.editor = Editor::new(Document::of(before.form), Vec::new());
        let id = rig.cube().id;
        rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
        rig.pull(|h| h.setting == anchor, 3.0, false);
        assert_eq!(handles(&rig), [12, 0], "the anchor moved, and its handles with it");
        rig.pull(|h| h.setting == leaves, 6.0, false);
        let moved = handles(&rig);
        assert!(moved[0] > 14, "the handle moved: {moved:?}");
        rig.pull(|h| h.setting == leaves, 4.0, false);
        assert!(handles(&rig)[0] > moved[0], "its anchor is still the one chosen");
        // The depth's dot is no part of the anchor: the handles go away.
        rig.pull(|h| h.sizing && h.setting == 1, 2.0, false);
        let put_away = handles(&rig);
        rig.pull(|h| h.setting == leaves, 6.0, false);
        assert_eq!(handles(&rig), put_away);
    }

    /// With Shift, a torus's side resizes all of it in proportion, made
    /// round first: its tube is then as deep as it is thick.
    #[test]
    fn with_shift_a_toruss_side_resizes_all_of_it() {
        let mut rig = Rig::new();
        let mut torus = Form::new("torus").unwrap();
        // Radius 24, a tube 8 across and 14 deep.
        [(0, 24), (1, 8), (2, 14), (5, brickwright_core::form::profile::TUBE)]
            .into_iter()
            .for_each(|(at, value)| torus.set(at, value));
        rig.editor = Editor::new(Document::of(torus), Vec::new());
        let id = rig.cube().id;
        rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
        rig.pull(|h| h.axis == 0 && h.high, 12.0, true);
        let after: [i64; 3] = std::array::from_fn(|setting| rig.cube().form.get(setting));
        assert!(after[0] > 30, "radius {}", after[0]);
        assert_eq!(after[1], after[2], "as deep as it is thick");
        let times = after[0] as f64 / 24.0;
        assert!((after[1] as f64 - 8.0 * times).abs() <= 0.5, "{after:?}");
    }

    /// With Shift, a revolve's dot resizes the whole of it: every point
    /// moves out from the axis and up from the ground in proportion.
    #[test]
    fn with_shift_a_revolves_dot_resizes_the_whole_of_it() {
        let mut rig = Rig::new();
        // A hat: a crown on the axis, and a brim that dips and turns up.
        let mut hat = Form::new("revolve").unwrap();
        let points = [0, 30, 16, 4, 30, 7, 36, 12];
        points.into_iter().enumerate().for_each(|(at, value)| hat.set(at, value));
        rig.editor = Editor::new(Document::of(hat), Vec::new());
        let before = rig.cube();
        rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
        // The last point, at the brim's rim: 36 from the axis.
        rig.pull(|h| h.setting == 6, 18.0, true);
        let after = rig.cube().form;
        let times = after.get(6) as f64 / before.form.get(6) as f64;
        assert!(times > 1.3, "{times}");
        for setting in 0..8 {
            let wanted = before.form.get(setting) as f64 * times;
            assert!((after.get(setting) as f64 - wanted).abs() <= 0.5, "setting {setting}");
        }
        assert_eq!(after.get(9), before.form.get(9), "its wall is as thick as it was");
        // Dragged towards the point it grows from, the axis at the ground,
        // it is smaller, whichever way that is on the screen: its crown's
        // dot, on the axis up top, dragged down.
        let placed = rig.cube();
        let (low, high) = placed.bounds();
        let at = vec3(placed.at);
        rig.fly = Fly::framing(vec3(low) + at, vec3(high) + at, [35.0, 30.0, 1.2]);
        let crown = placed.handles().into_iter().find(|h| h.setting == 0).unwrap();
        let (dot, _) = rig.dot(&placed, crown);
        let ground = rig.stand().point(Vec3::ZERO);
        rig.drag(rig.at(dot), rig.at(dot + (ground - dot) * 0.3), true);
        let shrunk = rig.cube().form;
        assert!(
            shrunk.get(1) < placed.form.get(1) && shrunk.get(6) < placed.form.get(6),
            "smaller"
        );
    }

    /// With Shift, a revolve's dot dragged down, towards the ground it
    /// grows from, makes it smaller: the vase's lip, out from the axis and
    /// high up, seen from above.
    #[test]
    fn with_shift_a_revolve_dragged_down_is_smaller() {
        let mut rig = Rig::new();
        let mut vase = Form::new("revolve").unwrap();
        [7, 2, 22, 32, 13, 48, 21, 60].into_iter().enumerate().for_each(|(at, v)| vase.set(at, v));
        rig.editor = Editor::new(Document::of(vase), Vec::new());
        let placed = rig.cube();
        let (low, high) = placed.bounds();
        let at = vec3(placed.at);
        rig.fly = Fly::framing(vec3(low) + at, vec3(high) + at, [35.0, 30.0, 1.2]);
        let lip = placed.handles().into_iter().find(|h| h.setting == 6).unwrap();
        let (dot, _) = rig.dot(&placed, lip);
        rig.drag(rig.at(dot), rig.at(dot - Vec3::Z * 12.0), true);
        let after = rig.cube().form;
        assert!(after.get(7) < 60 && after.get(6) < 21, "{} {}", after.get(6), after.get(7));
    }

    #[test]
    fn with_shift_a_form_is_dragged_up_and_down() {
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::Z * 7.0));
        rig.drag(from, to, true);
        assert_eq!(rig.cube().at, [0, 0, 7]);
    }

    #[test]
    fn the_tool_selects_more_forms_by_a_click_or_a_rectangle() {
        let mut rig = Rig::new();
        let add = Command::Add { form: "cube".into(), grid: Some(0), at: None };
        let second = rig.editor.apply(add).unwrap().unwrap();
        rig.editor.apply(Command::Select(Some(0))).unwrap();
        let middle = |rig: &Rig, id: u32| {
            let placed = *rig.editor.document.get(id).unwrap();
            let (low, high) = placed.bounds();
            rig.at((vec3(low) + vec3(high)) / 2.0 + vec3(placed.at))
        };
        // With the tool on, a rectangle round the second cube's middle:
        // with the first. The tool is then off again.
        let at = middle(&rig, second);
        rig.panel.selecting = true;
        rig.drag(at - egui::vec2(30.0, 30.0), at + egui::vec2(30.0, 30.0), false);
        assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [0, second]);
        assert_eq!(rig.cube().at, [0; 3], "and nothing is moved");
        assert!(!rig.panel.selecting, "it is for the one rectangle");
        // With the tool on, a click on a form lets it go again, and the
        // tool stays for the next.
        rig.panel.selecting = true;
        rig.drag(at, at, false);
        assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [0]);
        assert!(rig.panel.selecting);
        // With it off, a click selects the one form.
        rig.panel.selecting = false;
        rig.drag(at, at, false);
        assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [second]);
    }

    #[test]
    fn a_drag_moves_a_form_on_its_grids_lattice_or_the_whole_grid_anywhere() {
        let mut rig = Rig::new();
        // The grid turned 30 degrees about z: its x now points up and aside.
        let turn = Quat::from_rotation_z(30f32.to_radians());
        rig.editor.apply(Command::TurnGrid { grid: 0, turn: turn.to_array() }).unwrap();
        // Within a grid, a form moves by whole microbricks along its axes.
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + turn * Vec3::new(10.0, 0.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!(rig.cube().at, [10, 0, 0], "whole microbricks along the grid's own x");
        // So do the arrows, which point along the grid's axes.
        let (low, high) = rig.cube().bounds();
        let middle = rig.stand().point((vec3(low) + vec3(high)) / 2.0);
        let tip = middle + turn * Vec3::Y * ARROW * (middle - rig.view().eye).length() * 0.8;
        let (from, to) = (rig.at(tip), rig.at(tip + turn * Vec3::Y * 4.0));
        rig.key(egui::Key::M, true);
        rig.drag(from, to, false);
        rig.key(egui::Key::M, false);
        assert_eq!(rig.cube().at, [10, 4, 0], "the arrow along the grid's y");
        // Whole grids: the grid goes where the pointer does, and the form
        // stays where it is on it.
        rig.panel.whole = true;
        let (grab, was) = (rig.top(), rig.grid().at);
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(10.0, 0.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!(rig.cube().at, [10, 4, 0]);
        let moved = Vec3::from(rig.grid().at) - Vec3::from(was);
        assert!((moved - Vec3::new(10.0, 0.0, 0.0)).length() < 0.2, "{moved:?}");
    }

    #[test]
    fn a_click_selects_and_a_click_on_nothing_selects_nothing() {
        let mut rig = Rig::new();
        let (on_it, off_it) = (rig.at(rig.top()), egui::pos2(1150.0, 40.0));
        rig.drag(off_it, off_it, false);
        assert_eq!(rig.editor.selected, None);
        rig.drag(on_it, on_it, false);
        assert_eq!(rig.editor.selected, Some(0));
        assert_eq!(rig.cube().at, [0, 0, 0], "a click moves nothing");
    }

    #[test]
    fn a_form_not_selected_is_selected_by_dragging_it() {
        let mut rig = Rig::new();
        rig.editor.apply(Command::Select(None)).unwrap();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(4.0, 0.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!((rig.editor.selected, rig.cube().at), (Some(0), [4, 0, 0]));
    }

    #[test]
    fn the_arrows_work_only_while_their_key_is_held_and_move_the_grid_along_one_axis() {
        let mut rig = Rig::new();
        // Whole grids are worked on.
        rig.panel.whole = true;
        let centre = rig.centre();
        let size = (centre - rig.view().eye).length();
        // A point on the y arrow, dragged along y and a little aside.
        let on_arrow = centre + Vec3::Y * ARROW * size * 0.8;
        let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(1.5, 9.0, 0.0)));
        rig.key(egui::Key::M, true);
        rig.drag(from, to, false);
        let moved = rig.grid().at;
        assert!((7.0..=10.0).contains(&moved[1]), "moved along y: {moved:?}");
        assert_eq!((moved[0], moved[2]), (0.0, 0.0), "and along nothing else");
        assert_eq!(moved[1], moved[1].round(), "a level grid keeps to whole microbricks");
        assert_eq!(rig.cube().at, [0, 0, 0], "the grid moved, and the form with it");

        // Turned, the same grid stands anywhere: between microbricks too.
        let turn = Quat::from_rotation_z(0.4).to_array();
        rig.editor.apply(Command::TurnGrid { grid: 0, turn }).unwrap();
        let on_arrow = rig.centre() + Vec3::X * ARROW * size * 0.8;
        let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(4.3, 0.0, 0.0)));
        rig.drag(from, to, false);
        let freely = rig.grid().at[0] - moved[0];
        assert!((freely - 4.3).abs() < 0.2 && freely != freely.round(), "moved by {freely}");
    }

    #[test]
    fn the_rings_work_only_while_their_key_is_held_and_turn_the_grid_by_any_angle() {
        let mut rig = Rig::new();
        // Whole grids are worked on.
        rig.panel.whole = true;
        let centre = rig.centre();
        let radius = RING * (centre - rig.view().eye).length();
        // Two points of the blue ring, 37 degrees apart, clear of where the
        // other rings cross it. 37 is no multiple of any step.
        let on_ring = |degrees: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            centre + (Vec3::X * cos + Vec3::Y * sin) * radius
        };
        let (from, to) = (rig.at(on_ring(30.0)), rig.at(on_ring(67.0)));
        // With the key not held, the same drag is not a turn.
        rig.drag(from, to, false);
        assert!(rig.grid().is_level());
        rig.editor.apply(Command::Undo).unwrap();

        rig.key(egui::Key::R, true);
        rig.wait();
        rig.drag(from, to, false);
        let wanted = Quat::from_rotation_z(37f32.to_radians());
        let turned = Quat::from_array(rig.grid().turn);
        assert!(turned.angle_between(wanted) < 0.01, "37 degrees about z: {:?}", rig.grid().turn);
        let now = rig.centre();
        assert!((now - centre).length() < 0.01, "its middle stayed: {now:?} against {centre:?}");
        assert_eq!(
            rig.cube().quarter,
            brickwright_core::shape::UPRIGHT,
            "the form did not turn on its grid"
        );
        rig.editor.apply(Command::Undo).unwrap();
        assert!(rig.grid().is_level() && rig.grid().at == [0.0; 3], "one step of undo");
    }

    #[test]
    fn a_ring_turns_every_form_on_the_grid_as_one() {
        let mut rig = Rig::new();
        // Whole grids are worked on.
        rig.panel.whole = true;
        rig.editor.apply(Command::Add { form: "cube".into(), grid: Some(0), at: None }).unwrap();
        rig.editor.apply(Command::Select(Some(0))).unwrap();
        let centre = rig.centre();
        let radius = RING * (centre - rig.view().eye).length();
        let on_ring = |degrees: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            centre + (Vec3::X * cos + Vec3::Y * sin) * radius
        };
        let (from, to) = (rig.at(on_ring(30.0)), rig.at(on_ring(80.0)));
        let before = rig.editor.document.forms().to_vec();
        rig.key(egui::Key::R, true);
        rig.wait();
        rig.drag(from, to, false);
        assert!(!rig.grid().is_level());
        assert_eq!(rig.editor.document.forms(), before, "no form moved on the grid");
        assert!((rig.centre() - centre).length() < 0.01, "the grid turned about its middle");
    }

    #[test]
    fn dragging_a_side_moves_that_side_and_leaves_the_opposite_one() {
        let mut rig = Rig::new();
        // As it stands, and turned a quarter on its grid: the dots must
        // follow the turn.
        for quarter in [false, true] {
            if quarter {
                rig.editor.apply(Command::Turn { id: 0, by: about_upright(false) }).unwrap();
            }
            let before = rig.cube();
            // The dot on the cube's high x side, pulled 5 microbricks outward.
            let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
            let (dot, outward) = rig.dot(&before, handle);
            let (from, to) = (rig.at(dot), rig.at(dot + outward * 5.0));
            rig.drag(from, to, false);
            let after = rig.cube();
            let ends = |placed: &Placed| {
                let (low, high) = placed.bounds();
                (low[0] + placed.at[0], high[0] + placed.at[0])
            };
            let grew = handle.setting;
            assert_eq!(after.form.get(grew), before.form.get(grew) + 5, "that size grew by 5");
            let others = (0..3).filter(|i| *i != grew);
            assert!(
                others.clone().all(|i| after.form.get(i) == before.form.get(i)),
                "and no other"
            );
            assert_eq!(ends(&after).1, ends(&before).1 + 5, "the side dragged moved");
            assert_eq!(ends(&after).0, ends(&before).0, "the opposite side stayed");
            rig.editor.apply(Command::Undo).unwrap();
            assert_eq!(rig.cube(), before, "the whole drag is one step");
        }
    }

    #[test]
    fn with_shift_a_dot_resizes_the_form_evenly() {
        let mut rig = Rig::new();
        let before = rig.cube();
        let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
        let (dot, outward) = rig.dot(&before, handle);
        let (from, to) = (rig.at(dot), rig.at(dot + outward * 4.0));
        rig.drag(from, to, true);
        let after = rig.cube();
        assert_eq!([0, 1, 2].map(|i| after.form.get(i)), [25, 25, 25], "every side moved out by 4");
        let ends = |placed: &Placed| {
            let (low, high) = placed.bounds();
            [0, 1, 2].map(|a| (low[a] + placed.at[a], high[a] + placed.at[a]))
        };
        let (was, now) = (ends(&before), ends(&after));
        assert!((0..3).all(|a| now[a] == (was[a].0 - 4, was[a].1 + 4)), "{was:?} to {now:?}");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube(), before, "the whole drag is one step");
    }

    #[test]
    fn shift_pressed_part_way_through_a_drag_takes_effect_from_there() {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        // A dot: 3 outward plain, then with Shift held, still 3 out.
        let mut rig = Rig::new();
        let before = rig.cube();
        let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
        let (dot, outward) = rig.dot(&before, handle);
        let (from, to) = (rig.at(dot), rig.at(dot + outward * 3.0));
        rig.frame(vec![egui::Event::PointerMoved(from)], false);
        rig.frame(vec![button(from, true)], false);
        rig.frame(vec![egui::Event::PointerMoved(to)], false);
        assert_eq!([0, 1, 2].map(|i| rig.cube().form.get(i)), [20, 17, 17]);
        rig.frame(vec![egui::Event::PointerMoved(to + egui::vec2(0.5, 0.0))], true);
        assert_eq!(
            [0, 1, 2].map(|i| rig.cube().form.get(i)),
            [23, 23, 23],
            "evenly, once Shift is down"
        );
        rig.frame(vec![button(to, false)], true);
        // A form: along the ground, then with Shift up from where it is.
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, along) = (rig.at(grab), rig.at(grab + Vec3::new(8.0, 0.0, 0.0)));
        rig.frame(vec![egui::Event::PointerMoved(from)], false);
        rig.frame(vec![button(from, true)], false);
        rig.frame(vec![egui::Event::PointerMoved(along)], false);
        assert_eq!(rig.cube().at, [8, 0, 0]);
        rig.frame(vec![egui::Event::PointerMoved(along + egui::vec2(0.0, -1.0))], true);
        let up = rig.at(grab + Vec3::new(8.0, 0.0, 6.0));
        rig.frame(vec![egui::Event::PointerMoved(up)], true);
        let at = rig.cube().at;
        assert_eq!((at[0], at[1]), (8, 0), "it keeps the place it was dragged to");
        assert!((5..=7).contains(&at[2]), "and rises from there: {at:?}");
    }

    #[test]
    fn a_circle_is_stretched_by_its_side_dots_and_grown_evenly_with_shift() {
        let mut rig = Rig::new();
        rig.editor = Editor::new(Document::of(Form::new("circle").unwrap()), Vec::new());
        let circle = |rig: &Rig| rig.settings::<5>();
        assert_eq!(circle(&rig), [24, 4, 4, 0, 0]);
        // The dot on its high x side, pulled 6 outward: longer along x.
        let pull = |rig: &mut Rig, axis: usize, by: f32, shift: bool| {
            rig.pull(|h| h.axis == axis && h.high, by, shift)
        };
        pull(&mut rig, 0, 6.0, false);
        assert_eq!(
            circle(&rig),
            [24, 4, 4, 6, 0],
            "stretched along x; thickness and depth as they were"
        );
        let (low, high) = rig.cube().bounds();
        assert_eq!((low[0], high[0], low[1], high[1]), (-32, 32, -26, 26));
        // With Shift, the same dot makes it a circle again, of its longer
        // side, and grows that evenly: the radius, with no stretch left.
        pull(&mut rig, 0, 5.0, true);
        assert_eq!(circle(&rig), [35, 4, 4, 0, 0]);
        pull(&mut rig, 2, 3.0, false);
        assert_eq!(circle(&rig), [35, 4, 7, 0, 0], "the top's dot is the depth");
        assert_eq!(rig.cube().at[2], 0, "its foot stays on the ground");
        // With Shift, the foot goes down as far as the top goes up.
        pull(&mut rig, 2, 2.0, true);
        assert_eq!(circle(&rig), [35, 4, 11, 0, 0]);
        assert_eq!(rig.cube().at[2], -2);
    }

    /// Choosing where a form's picture is taken from: the corner the
    /// pointer is near, else the edge, else the face it is over, is the
    /// place, as the form's own frame has it; the chooser then stops. A
    /// click on nothing stops it with nothing chosen.
    #[cfg(feature = "dev")]
    #[test]
    fn a_pictures_place_is_chosen_on_the_forms_box() {
        let mut rig = Rig::new();
        let placed = rig.cube();
        let id = placed.id;
        rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
        let (low, high) = placed.bounds();
        let (middle, half) = ((vec3(low) + vec3(high)) / 2.0, (vec3(high) - vec3(low)) / 2.0);
        let place = |way: Vec3, rig: &Rig| rig.at(rig.stand().point(middle + half * way));
        let seen = |rig: &Rig| rig.editor.previews.view("cube", [0.0; 3], [2.0; 3]);
        for (way, view) in [
            // A corner, the middle of an edge, and a point well inside a face.
            (Vec3::new(1.0, -1.0, 1.0), [1, -1, 1]),
            (Vec3::new(1.0, -1.0, 0.0), [1, -1, 0]),
            (Vec3::new(1.0, 0.3, -0.2), [1, 0, 0]),
        ] {
            rig.panel.previewing = true;
            let at = place(way, &rig);
            rig.frame(vec![egui::Event::PointerMoved(at)], false);
            rig.drag(at, at, false);
            assert!(!rig.panel.previewing, "it stops once a place is chosen");
            let mut previews = rig.editor.previews.clone();
            previews.set(&placed.form, view);
            assert_eq!(seen(&rig), previews.view("cube", [0.0; 3], [2.0; 3]), "{way}");
            assert_eq!(rig.editor.selected, Some(id), "the click selects nothing else");
        }
        // A click on nothing stops it and changes nothing.
        rig.panel.previewing = true;
        let before = seen(&rig);
        rig.drag(egui::pos2(1150.0, 60.0), egui::pos2(1150.0, 60.0), false);
        assert!(!rig.panel.previewing);
        assert_eq!(seen(&rig), before);
    }

    /// The ground hides what is under it from an eye above it: a ruler's
    /// numbers sunk into the ground are not shown. From under the ground
    /// they are, since the ground is not drawn from there.
    #[test]
    fn the_ground_hides_what_is_under_it() {
        let above = View::new(
            &Fly::framing(Vec3::splat(-10.0), Vec3::splat(10.0), [35.0, 30.0, 1.0]).camera(),
            Vec2::new(800.0, 600.0),
        );
        let below = View::new(
            &Fly::framing(Vec3::splat(-10.0), Vec3::splat(10.0), [35.0, -30.0, 1.0]).camera(),
            Vec2::new(800.0, 600.0),
        );
        assert!(under(&above, Vec3::new(0.0, 0.0, -2.0)));
        assert!(!under(&above, Vec3::new(0.0, 0.0, 2.0)));
        assert!(!under(&below, Vec3::new(0.0, 0.0, -2.0)));
    }

    /// A control point's dot is over its point on the screen, wherever
    /// the camera is, and in front of the surface the point is on: nearer
    /// the eye than its point. So a vase's lowest point, where its wall
    /// leans out over its foot, has its dot there to be seen and taken.
    #[test]
    fn a_control_points_dot_is_over_its_point_and_nearer_the_eye() {
        let mut rig = Rig::new();
        rig.editor = Editor::new(Document::of(Form::new("revolve").unwrap()), Vec::new());
        let placed = rig.cube();
        let (view, stand) = (rig.view(), rig.stand());
        for view in [
            view,
            View::new(
                &Fly::framing(Vec3::splat(-30.0), Vec3::splat(60.0), [-120.0, 5.0, 1.0]).camera(),
                Vec2::new(1600.0, 900.0),
            ),
        ] {
            for handle in placed.handles() {
                let (point, dot) =
                    (stand.side(&placed, handle).0, stand.dot(&view, &placed, handle));
                let apart = view.on_screen(point).unwrap() - view.on_screen(dot).unwrap();
                assert!(apart.length() < 0.01, "{handle:?}: {apart} off its point on the screen");
                assert!(dot.distance(view.eye) < point.distance(view.eye) - 0.5, "{handle:?}");
            }
        }
    }

    #[test]
    fn with_shift_a_pyramid_is_resized_in_proportion() {
        let mut rig = Rig::new();
        let mut form = Form::new("pyramid").unwrap();
        [(1, 40), (2, 24), (3, 16)].into_iter().for_each(|(at, size)| form.set(at, size));
        rig.editor = Editor::new(Document::of(form), Vec::new());
        assert_eq!(rig.settings::<4>(), [0, 40, 24, 16]);
        // A side's dot pulled out: all three sizes grow alike, so the
        // shape is kept, to the nearest microbrick.
        let kept = |sizes: [i64; 4]| {
            let times = sizes[1] as f64 / 40.0;
            [24.0, 16.0]
                .iter()
                .zip(&sizes[2..])
                .all(|(was, now)| (was * times - *now as f64).abs() <= 1.0)
        };
        rig.pull(|h| h.axis == 1 && h.high, 3.0, true);
        let grown = rig.settings::<4>();
        assert!(grown[1] > 40 && kept(grown), "{grown:?}");
        // The apex's dot: larger again, every way.
        rig.pull(|h| h.axis == 2, 2.0, true);
        let again = rig.settings::<4>();
        assert!(again[1] > grown[1] && again[3] > grown[3] && kept(again), "{again:?}");
        // Without Shift a side's dot is its own size alone.
        rig.pull(|h| h.axis == 0 && h.high, 4.0, false);
        assert_eq!(rig.settings::<4>(), [0, again[1] + 4, again[2], again[3]]);
    }

    #[test]
    fn a_dot_under_either_leg_of_an_arch_is_the_length_of_both_legs() {
        let mut rig = Rig::new();
        rig.editor = Editor::default();
        rig.editor.apply(Command::Add { form: "arch".into(), grid: None, at: None }).unwrap();
        assert!(rig.cube().at[2] > 0, "set down above the ground, which would hide the dots");
        // Seen from low down: from above, each leg hides the dot under it.
        rig.fly = Fly::framing(
            Vec3::new(-25.0, -5.0, 0.0),
            Vec3::new(25.0, 5.0, 45.0),
            [35.0, -15.0, 1.0],
        );
        let top = |rig: &Rig| rig.cube().at[2] + rig.cube().bounds().1[2];
        let crown = top(&rig);
        for (high, by, legs) in [(true, 5.0, 5), (false, 3.0, 8), (true, -20.0, 0)] {
            rig.pull(|h| h.aside.is_some_and(|(_, end, _)| end == high), by, false);
            assert_eq!(rig.settings::<4>()[3], legs, "pulled down, longer; never less than none");
            assert_eq!(top(&rig), crown, "the crown stays where it is");
        }
    }

    #[test]
    fn a_left_drag_on_nothing_changes_no_form_and_leaves_the_camera() {
        let mut rig = Rig::new();
        let (document, camera) = (rig.editor.document.clone(), rig.fly);
        rig.drag(egui::pos2(1100.0, 60.0), egui::pos2(1150.0, 100.0), false);
        assert_eq!(rig.editor.document, document);
        let stands = |fly: &Fly| (fly.eye, fly.heading, fly.tilt);
        assert_eq!(stands(&rig.fly), stands(&camera));
    }

    #[test]
    fn the_right_button_turns_the_camera_and_the_middle_one_slides_it() {
        let mut rig = Rig::new();
        let (document, start) = (rig.editor.document.clone(), rig.fly);
        // Dragged up the screen again and again, it tilts up and stops at
        // straight up.
        let (low, high) = (egui::pos2(900.0, 700.0), egui::pos2(900.0, 100.0));
        for _ in 0..6 {
            rig.drag_with(egui::PointerButton::Secondary, low, high);
        }
        assert_eq!(rig.fly.eye, start.eye, "it turns where it stands");
        let straight_up = std::f32::consts::FRAC_PI_2;
        assert_eq!(
            rig.fly.tilt.abs(),
            straight_up,
            "it stops straight up or down: {}",
            rig.fly.tilt
        );

        // The middle button, pressed on the cube's top: that point follows
        // the pointer.
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab) + egui::vec2(120.0, -80.0));
        rig.drag_with(egui::PointerButton::Middle, from, to);
        assert_eq!(
            (rig.fly.heading, rig.fly.tilt),
            (start.heading, start.tilt),
            "it does not turn"
        );
        let now = rig.at(grab);
        assert!(
            (now - to).length() < 3.0,
            "the point grabbed is at {now:?}, the pointer at {to:?}"
        );
        assert_eq!(rig.editor.document, document, "neither button changes a form");
    }

    #[test]
    fn a_held_key_keeps_the_camera_flying_with_no_new_events() {
        let mut rig = Rig::new();
        let eye = |rig: &Rig| rig.view().eye;
        assert!(!rig.frame(Vec::new(), false), "still, with no key down");
        let start = eye(&rig);
        assert!(rig.key(egui::Key::W, true), "flying from the press");
        assert_eq!(eye(&rig), start, "the frame of the press only starts it: no jump");
        // The key sends nothing more while it is held: frames must follow
        // all the same, and each must move the camera, a little further
        // each time as it gathers speed.
        let mut steps = Vec::new();
        for _ in 0..4 {
            let before = eye(&rig);
            assert!(rig.frame(Vec::new(), false), "still flying");
            steps.push((eye(&rig) - before).length());
        }
        assert!(steps[0] > 0.0 && steps.windows(2).all(|pair| pair[1] > pair[0]), "{steps:?}");
        // Shift is four times the speed it is gathering.
        let slow = rig.fly;
        let mut fast = Rig::new();
        fast.key(egui::Key::W, true);
        for _ in 0..4 {
            fast.frame(Vec::new(), true);
        }
        let flown = |fly: &Fly| (fly.eye - start).length();
        assert!((flown(&fast.fly) / flown(&slow) - 4.0).abs() < 0.1, "with Shift held");
        // Let go, it comes to rest within a moment and then asks no more.
        rig.key(egui::Key::W, false);
        let mut frames = 0;
        while rig.frame(Vec::new(), false) {
            frames += 1;
            assert!(frames < 100, "it never came to rest");
        }
    }

    #[test]
    fn ctrl_z_undoes_and_does_not_turn_the_form() {
        let mut rig = Rig::new();
        rig.editor.apply(Command::Move { id: 0, at: [5, 0, 0] }).unwrap();
        let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let z = egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: ctrl,
        };
        rig.frame_with(vec![z], ctrl);
        let cube = rig.cube();
        assert_eq!((cube.at, cube.quarter), ([0, 0, 0], brickwright_core::shape::UPRIGHT));
        assert!(rig.editor.can_redo());
    }

    /// Shift and a click on a second form selects it with the first, and
    /// shows its settings; the dots of both are there to take hold of,
    /// and a tap of the turning key turns both. A click without Shift
    /// selects the one clicked alone.
    #[test]
    fn forms_selected_together_each_have_their_dots_and_turn_together() {
        let mut rig = Rig::new();
        let first = rig.cube().id;
        rig.editor.apply(Command::Choose { ids: vec![first], toggle: false }).unwrap();
        let second = rig
            .editor
            .apply(Command::Add { form: "cube".into(), grid: Some(0), at: Some([20, 0, 0]) })
            .unwrap()
            .unwrap();
        rig.editor.apply(Command::Select(Some(first))).unwrap();
        let middle = |rig: &Rig, id: u32| {
            let placed = *rig.editor.document.get(id).unwrap();
            let (low, high) = placed.bounds();
            rig.at(Stand::of(&rig.grid(), &placed).point((vec3(low) + vec3(high)) / 2.0))
        };
        let at = middle(&rig, second);
        rig.drag(at, at, true);
        assert_eq!(rig.editor.chosen(), [first, second].into_iter().collect());
        assert_eq!(rig.editor.selected, Some(second), "the latest is the one shown");
        // The first form's side dot, though its settings are not shown.
        let width = rig.cube().form.get(0);
        rig.pull(|h| h.axis == 0 && h.high, 4.0, false);
        assert_eq!(rig.cube().form.get(0), width + 4, "the first form's dot takes hold");
        assert_eq!(rig.editor.chosen().len(), 2, "still both");
        rig.key(egui::Key::R, true);
        rig.key(egui::Key::R, false);
        for id in [first, second] {
            assert_eq!(rig.editor.document.get(id).unwrap().quarter, about_upright(true), "{id}");
        }
        let at = middle(&rig, first);
        rig.drag(at, at, false);
        assert_eq!(rig.editor.chosen(), [first].into_iter().collect());
    }

    /// Forms selected together go together: a drag of one moves them all
    /// and leaves them selected, and with Shift a dot of one resizes every
    /// one in proportion. Each drag is one step of undo. Over a form the
    /// pointer is the move arrows.
    #[test]
    fn forms_selected_together_move_and_resize_together() {
        let mut rig = Rig::new();
        let first = rig.cube().id;
        let add = Command::Add { form: "cube".into(), grid: Some(0), at: Some([0, 30, 0]) };
        let second = rig.editor.apply(add).unwrap().unwrap();
        rig.editor.apply(Command::Set { id: second, key: "width".into(), value: 10 }).unwrap();
        rig.editor.apply(Command::Choose { ids: vec![first, second], toggle: false }).unwrap();
        let at = |rig: &Rig, id| rig.editor.document.get(id).unwrap().at;
        let sizes = |rig: &Rig, id| {
            let form = rig.editor.document.get(id).unwrap().form;
            [0, 1, 2].map(|i| form.get(i))
        };
        let grab = rig.top();
        rig.frame(vec![egui::Event::PointerMoved(rig.at(grab))], false);
        rig.frame(Vec::new(), false);
        assert_eq!(rig.icon, egui::CursorIcon::Move, "over a form");
        rig.drag(rig.at(grab), rig.at(grab + Vec3::new(10.0, -6.0, 0.0)), false);
        assert_eq!((at(&rig, first), at(&rig, second)), ([10, -6, 0], [10, 24, 0]));
        assert_eq!(rig.editor.chosen(), [first, second].into_iter().collect(), "both still");
        assert_eq!(rig.editor.selected, Some(first), "the one dragged is shown");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!((at(&rig, first), at(&rig, second)), ([0, 0, 0], [0, 30, 0]), "one step");
        // With Shift the first cube's dot, 4 out, makes it 25 from 17 every
        // way, and the second as many times what it was, about its middle.
        let middle = |rig: &Rig, id| {
            let placed = *rig.editor.document.get(id).unwrap();
            let (low, high) = placed.bounds();
            [0, 1, 2].map(|a| low[a] + high[a] + 2 * placed.at[a])
        };
        let (was, started) = (middle(&rig, second), sizes(&rig, second));
        rig.pull(|h| h.axis == 0 && h.high, 4.0, true);
        let times = started.map(|size| (size as f64 * 25.0 / 17.0).round() as i64);
        assert_eq!((sizes(&rig, first), sizes(&rig, second)), ([25; 3], times));
        let now = middle(&rig, second);
        assert!((0..3).all(|a| (now[a] - was[a]).abs() <= 1), "{was:?} to {now:?}");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(sizes(&rig, second), started, "one step");
    }

    /// The slice tool: the pointer over the form puts an X plane at its
    /// middle, which a click keeps; the side under the pointer is then
    /// darkened, and a click cuts it out and ends the tool. A right click
    /// passes over a plane; Escape, or a click off the form, leaves.
    #[test]
    fn the_slice_tool_puts_a_plane_and_cuts_the_side_chosen() {
        let mut rig = Rig::new();
        let whole = rig.cube().bricks();
        rig.panel.slicing = true;
        let at = rig.at(rig.top());
        rig.frame(vec![egui::Event::PointerMoved(at)], false);
        rig.frame(Vec::new(), false);
        let (low, high, _) = rig.cube().cutting();
        let middle = (low[0] as f32 + 0.5 * (high[0] - low[0]) as f32).round();
        let (id, shown) = rig.viewport.sliced.expect("the form is shown sliced");
        assert_eq!((id, shown.planes, shown.shade), (0, [Some(middle), None, None], None));
        let click = |rig: &mut Rig| {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            rig.frame(vec![button(true)], false);
            rig.frame(vec![button(false)], false);
        };
        click(&mut rig);
        rig.frame(Vec::new(), false);
        let (_, shown) = rig.viewport.sliced.unwrap();
        let (shade_low, _) = shown.shade.expect("the part under the pointer is darkened");
        assert_eq!(shade_low.x, middle, "the high side of the plane, where the pointer is");
        assert_eq!(rig.cube().form.cuts(), 0, "nothing is cut until the part is clicked");
        click(&mut rig);
        assert_eq!(rig.cube().form.cuts(), 1);
        assert!(!rig.panel.slicing && rig.viewport.slicing.is_none(), "the tool is done");
        let bricks = rig.cube().bricks();
        assert!(bricks.iter().all(|b| b.max()[0] as f32 <= middle), "the high side is gone");
        assert!(bricks.len() >= 1 && bricks != whole);
        // A right click passes over the X plane: the Y plane is put next.
        // Escape leaves the tool.
        rig.editor.apply(Command::Undo).unwrap();
        rig.panel.slicing = true;
        rig.frame(Vec::new(), false);
        let right = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        };
        rig.frame(vec![right(true)], false);
        rig.frame(vec![right(false)], false);
        assert!(rig.panel.slicing, "still on");
        assert!(rig.viewport.slicing.as_ref().unwrap().words(&rig.editor).contains("across Y"));
        rig.key(egui::Key::Escape, true);
        assert!(!rig.panel.slicing, "Escape leaves it");
        assert_eq!(rig.cube().form.cuts(), 0, "with nothing cut");
        // A click on the ground leaves it too, and selects nothing, as any
        // click there does.
        rig.panel.slicing = true;
        rig.frame(Vec::new(), false);
        let ground = egui::pos2(SIZE.x - 40.0, SIZE.y - 40.0);
        rig.drag(ground, ground, false);
        assert!(!rig.panel.slicing && rig.editor.selected.is_none());
        assert_eq!(rig.cube().form.cuts(), 0);
    }

    /// Forms on one grid do not overlap. A form dragged across another is
    /// passed over it: it stays where it last was clear while the pointer
    /// is over the other, and the other stays where it is. A form resized
    /// into another pushes it clear, in the same step of undo.
    #[test]
    fn a_dragged_form_passes_over_others_and_a_grown_one_pushes_them() {
        let mut rig = Rig::new();
        let first = rig.cube().id;
        let add = Command::Add { form: "cube".into(), grid: Some(0), at: Some([20, 0, 0]) };
        let second = rig.editor.apply(add).unwrap().unwrap();
        let at = |rig: &Rig, id| rig.editor.document.get(id).unwrap().at;
        let grab = rig.top();
        // Part way, over the second cube: the first stops short of it.
        rig.drag(rig.at(grab), rig.at(grab + Vec3::new(16.0, 0.0, 0.0)), false);
        assert!(at(&rig, first)[0] < 16, "not moved onto it: {:?}", at(&rig, first));
        assert_eq!(at(&rig, second), [20, 0, 0], "the other stays");
        // Past it, clear again: there.
        rig.editor.apply(Command::Move { id: first, at: [0, 0, 0] }).unwrap();
        rig.drag(rig.at(grab), rig.at(grab + Vec3::new(40.0, 0.0, 0.0)), false);
        assert_eq!((at(&rig, first), at(&rig, second)), ([40, 0, 0], [20, 0, 0]));
        // Resized into it, the first pushes the second clear.
        rig.editor.apply(Command::Move { id: first, at: [0, 0, 0] }).unwrap();
        rig.editor.apply(Command::Move { id: second, at: [14, 0, 0] }).unwrap();
        let get = |rig: &Rig, id| *rig.editor.document.get(id).unwrap();
        assert!(!brickwright_core::overlap::overlap(&get(&rig, first), &get(&rig, second)));
        rig.pull(|h| h.axis == 0 && h.high, 4.0, true);
        let (a, b) = (get(&rig, first), get(&rig, second));
        assert!(!brickwright_core::overlap::overlap(&a, &b), "pushed clear");
        assert!(b.at[0] > 14 && b.at[1] == 0 && b.at[2] == 0, "along x: {:?}", b.at);
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(at(&rig, second), [14, 0, 0], "one step takes back the push too");
    }

    /// Where whole grids are worked on, the grids selected together are
    /// each framed by their box, and an arrow moves them all as far.
    #[test]
    fn grids_selected_together_move_together() {
        let mut rig = Rig::new();
        rig.panel.whole = true;
        let first = rig.cube().id;
        let add = Command::Add { form: "cube".into(), grid: None, at: Some([0, 40, 0]) };
        let second = rig.editor.apply(add).unwrap().unwrap();
        let grid_of = |rig: &Rig, id| {
            *rig.editor.document.grid(rig.editor.document.get(id).unwrap().grid).unwrap()
        };
        assert_ne!(grid_of(&rig, first).id, grid_of(&rig, second).id, "a grid each");
        let before = grid_of(&rig, second).at;
        rig.editor.apply(Command::Choose { ids: vec![second, first], toggle: false }).unwrap();
        rig.frame(Vec::new(), false);
        let framed = rig.viewport.marks.len();
        rig.editor.apply(Command::Select(Some(first))).unwrap();
        rig.frame(Vec::new(), false);
        assert!(framed > rig.viewport.marks.len(), "two boxes, then one");
        rig.editor.apply(Command::Choose { ids: vec![second, first], toggle: false }).unwrap();
        let size = (rig.centre() - rig.view().eye).length();
        let on_arrow = rig.centre() + Vec3::Y * ARROW * size * 0.8;
        let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(0.0, 9.0, 0.0)));
        rig.key(egui::Key::M, true);
        rig.drag(from, to, false);
        let moved = grid_of(&rig, first).at;
        assert!((7.0..=10.0).contains(&moved[1]), "moved along y: {moved:?}");
        let other = grid_of(&rig, second).at;
        assert_eq!([other[0] - before[0], other[1] - before[1], other[2] - before[2]], moved);
    }

    #[test]
    fn a_tap_of_the_turning_key_is_a_quarter_turn_about_the_upright() {
        let mut rig = Rig::new();
        rig.editor.apply(Command::Set { id: 0, key: "width".into(), value: 6 }).unwrap();
        let wide = |rig: &Rig| {
            let (low, high) = rig.cube().bounds();
            [0, 1, 2].map(|a| high[a] - low[a])
        };
        assert_eq!(wide(&rig), [6, 17, 17]);
        rig.key(egui::Key::R, true);
        rig.key(egui::Key::R, false);
        assert_eq!(wide(&rig), [17, 6, 17], "a quarter turn about z");
        assert_eq!(rig.cube().quarter, about_upright(true), "clockwise seen from above");
        assert!(rig.grid().is_level(), "the form turned on its grid; the grid did not turn");
        // With Shift, the other way: back where it was.
        rig.frame_with(vec![key(egui::Key::R, true)], shift());
        rig.frame_with(vec![key(egui::Key::R, false)], shift());
        assert_eq!(rig.cube().quarter, brickwright_core::shape::UPRIGHT);
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube().quarter, about_upright(true), "each tap is a step of undo");
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    fn shift() -> egui::Modifiers {
        egui::Modifiers { shift: true, ..Default::default() }
    }

    #[test]
    fn held_the_turning_key_stands_the_form_the_way_the_cursor_chooses() {
        let mut rig = Rig::new();
        // The cursor to the +x side of the form's middle, off the cube.
        let (low, high) = rig.cube().bounds();
        let middle = rig.stand().point((vec3(low) + vec3(high)) / 2.0);
        let beside = rig.at(middle + Vec3::X * 40.0);
        rig.frame(vec![egui::Event::PointerMoved(beside)], false);
        rig.key(egui::Key::R, true);
        rig.wait();
        assert_eq!(rig.cube().quarter, brickwright_core::shape::UPRIGHT, "nothing until let go");
        rig.key(egui::Key::R, false);
        assert_eq!(up_of(rig.cube().quarter), 0, "its top faces +x");
        // Held again with the cursor above it: stood up again.
        let above = rig.at(middle + Vec3::Z * 40.0);
        rig.frame(vec![egui::Event::PointerMoved(above)], false);
        rig.key(egui::Key::R, true);
        rig.wait();
        rig.key(egui::Key::R, false);
        assert_eq!(up_of(rig.cube().quarter), 4, "its top faces up");
    }

    #[test]
    fn keys_do_nothing_while_a_menu_reads_them() {
        let mut rig = Rig::new();
        rig.editor.apply(Command::Move { id: 0, at: [3, 0, 0] }).unwrap();
        let before = rig.cube();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
        let press = egui::Event::Key {
            key: egui::Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let input =
            egui::RawInput { screen_rect: Some(rect), events: vec![press], ..Default::default() };
        let stage = Stage::built(&rig.editor);
        let Rig { context, viewport, editor, fly, panel, controls, .. } = &mut rig;
        let mut output = context.run_ui(input, |ui| {
            viewport.show(ui.ctx(), rect, editor, &stage, fly, panel, controls, false, 0.016);
        });
        output.textures_delta.clear();
        assert_eq!(rig.cube(), before);
    }
}
