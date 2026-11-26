//! The editor's forms as the renderer has them.
//!
//! Each form is one set of the renderer's, placed by a matrix: its grid's
//! place and turn, then its own place on the grid. A form with parts on
//! grids of their own is a set more for each, placed by the part's frame
//! as well. After a change, only
//! what changed is done again. A form whose settings, colour or quarter
//! turns changed is built again. A form that only moved, or whose grid
//! moved or turned, has its matrix changed and builds nothing. A form
//! removed is taken away. A still document costs nothing.
//!
//! It works in two steps. [`Stage::refresh`] compares the document with
//! what was built and builds what differs; it needs no graphics card, so
//! picking can be tested without one. [`Stage::sync`] then gives the card
//! what `refresh` changed.

use crate::editor::Editor;
use brickwright_core::document::{Grid, Placed};
use brickwright_core::faces::seen;
use brickwright_core::solid::Frame;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat3, Mat4, Quat, Vec3};
use brickwright_render::{Gpu, Renderer};
use std::collections::BTreeMap;

/// The renderer's set for the backdrop.
const BACKDROP: u32 = 0;

/// The renderer's set for a form's own bricks (`body` 0) or for one of
/// its parts (1 and up): the form's id plus one, with the body above it.
/// Ids are far under the bit the bodies begin at.
fn set(id: u32, body: usize) -> u32 {
    (id + 1) | (body as u32) << 26
}

/// The matrix from a form's own frame to the world: its place on its
/// grid, then the grid's turn and place. With a part's frame, from that
/// part's frame to the world.
pub fn stands(grid: &Grid, at: [i32; 3], part: Option<&Frame>) -> Mat4 {
    let grid = Mat4::from_rotation_translation(Quat::from_array(grid.turn), Vec3::from(grid.at));
    let form = grid * Mat4::from_translation(Vec3::from(at.map(|v| v as f32)));
    match part {
        Some(frame) => {
            let axes = Mat3::from_cols_array_2d(&frame.axes);
            form * Mat4::from_translation(Vec3::from(frame.at)) * Mat4::from_mat3(axes)
        }
        None => form,
    }
}

/// One form as shown: what it was built from, the grid it stands on, and
/// its bricks: its own, and each part's in the part's frame.
struct Shown {
    placed: Placed,
    grid: Grid,
    bricks: Vec<Brick>,
    parts: Vec<(Frame, Vec<Brick>)>,
    faces: usize,
}

impl Shown {
    /// Each body of the form: its own bricks, then each part's, with the
    /// matrix that stands them in the world.
    fn bodies(&self) -> impl Iterator<Item = (Mat4, &[Brick])> {
        let stands = |part| stands(&self.grid, self.placed.at, part);
        let parts = self.parts.iter().map(move |(frame, bricks)| (stands(Some(frame)), &bricks[..]));
        std::iter::once((stands(None), &self.bricks[..])).chain(parts)
    }
}

/// What `refresh` found to do for the card. A form built again or gone
/// carries how many bodies it had, which are the sets to take away.
enum Change {
    Backdrop,
    Built(u32, usize),
    Placed(u32),
    Gone(u32, usize),
}

#[derive(Default)]
pub struct Stage {
    /// The forms that glow: those selected together, and those of the
    /// grid pointed at while grids are being looked into.
    pub glowing: Vec<u32>,
    shown: BTreeMap<u32, Shown>,
    /// The backdrop's bricks and faces, once it has been looked at.
    backdrop: Option<(usize, usize)>,
}

impl Stage {
    /// Builds again what the document changed, and says what the card must
    /// be given.
    fn refresh(&mut self, editor: &Editor) -> Vec<Change> {
        let mut changes = Vec::new();
        // The backdrop is given once, and again if a file opened added to it.
        if self.backdrop.is_none_or(|(bricks, _)| bricks != editor.backdrop.len()) {
            self.backdrop = Some((editor.backdrop.len(), 0));
            changes.push(Change::Backdrop);
        }
        let gone: Vec<u32> =
            self.shown.keys().copied().filter(|id| editor.document.get(*id).is_none()).collect();
        for id in gone {
            let bodies = self.shown.remove(&id).map_or(0, |shown| 1 + shown.parts.len());
            changes.push(Change::Gone(id, bodies));
        }
        for placed in editor.document.forms() {
            let grid = *editor.document.grid(placed.grid).expect("a form's grid is there");
            // What a form's bricks are made from. Its places are not part
            // of it: they are in the matrix.
            let made = |placed: &Placed| {
                (placed.form, placed.colour, placed.material, placed.quarter, placed.flip, placed.mirror)
            };
            match self.shown.get_mut(&placed.id) {
                Some(shown) if shown.placed == *placed && shown.grid == grid => {}
                Some(shown) if made(&shown.placed) == made(placed) => {
                    (shown.placed, shown.grid) = (*placed, grid);
                    changes.push(Change::Placed(placed.id));
                }
                _ => {
                    let (bricks, parts) = (placed.bricks(), placed.parts());
                    let shown = Shown { placed: *placed, grid, bricks, parts, faces: 0 };
                    let was = self.shown.insert(placed.id, shown);
                    changes.push(Change::Built(placed.id, was.map_or(0, |was| 1 + was.parts.len())));
                }
            }
        }
        changes
    }

    /// Brings the renderer up to date with the editor. Returns whether
    /// anything changed, which is whether a frame needs drawing.
    pub fn sync(&mut self, editor: &Editor, gpu: &Gpu, renderer: &mut Renderer) -> bool {
        let changes = self.refresh(editor);
        for change in &changes {
            match *change {
                Change::Backdrop if !editor.backdrop.is_empty() => {
                    let bricks = &editor.backdrop;
                    let faces =
                        renderer.set_bricks(gpu, BACKDROP, bricks, &seen(bricks), Mat4::IDENTITY);
                    self.backdrop = Some((bricks.len(), faces));
                }
                Change::Backdrop => {}
                Change::Gone(id, bodies) => (0..bodies).for_each(|body| renderer.remove(set(id, body))),
                Change::Placed(id) => {
                    for (body, (model, _)) in self.shown[&id].bodies().enumerate() {
                        renderer.set_model(set(id, body), model);
                    }
                }
                Change::Built(id, was) => {
                    let shown = &self.shown[&id];
                    let mut faces = 0;
                    for (body, (model, bricks)) in shown.bodies().enumerate() {
                        faces += renderer.set_bricks(gpu, set(id, body), bricks, &seen(bricks), model);
                        // A form's parts may lie in one plane where they
                        // meet: each is a layer, so that they do not flicker.
                        renderer.set_layer(set(id, body), body as u32);
                    }
                    // The bodies it had and has no more.
                    (1 + shown.parts.len()..was).for_each(|body| renderer.remove(set(id, body)));
                    self.shown.get_mut(&id).expect("refresh built it").faces = faces;
                }
            }
        }
        // Every body is told, each frame: the renderer does nothing for
        // one that glows as it did.
        for (id, shown) in &self.shown {
            let glow = if self.glowing.contains(id) { 1.0 } else { 0.0 };
            (0..1 + shown.parts.len()).for_each(|body| renderer.set_glow(set(*id, body), glow));
        }
        !changes.is_empty()
    }

    /// How many bricks are shown, and how many faces the card was given.
    pub fn counts(&self) -> (usize, usize) {
        let (bricks, faces) = self.backdrop.unwrap_or((0, 0));
        self.shown
            .values()
            .fold((bricks, faces), |(b, f), shown| {
                (b + shown.bodies().map(|(_, bricks)| bricks.len()).sum::<usize>(), f + shown.faces)
            })
    }

    /// The form a ray from `eye` along `direction` meets first, and how far
    /// along the ray. A brick is taken as its box, which for picking a form
    /// is near enough.
    pub fn pick(&self, eye: Vec3, direction: Vec3) -> Option<(u32, f32)> {
        let mut nearest: Option<(u32, f32)> = None;
        let bodies = self.shown.iter().flat_map(|(id, shown)| shown.bodies().map(move |body| (id, body)));
        for (id, (model, bricks)) in bodies {
            // The ray in the body's own frame. The matrix only turns and
            // moves, so a distance along the ray is the same in both.
            let back = model.inverse();
            let (origin, direction) =
                (back.transform_point3(eye), back.transform_vector3(direction));
            for brick in bricks {
                let low = Vec3::from(brick.min.map(|v| v as f32));
                let high = Vec3::from(brick.max().map(|v| v as f32));
                if let Some(t) = ray_box(origin, direction, low, high) {
                    if nearest.is_none_or(|(_, best)| t < best) {
                        nearest = Some((*id, t));
                    }
                }
            }
        }
        nearest
    }

    /// A stage that has built an editor's forms, with no card: for tests of
    /// picking and dragging.
    #[cfg(test)]
    pub fn built(editor: &Editor) -> Stage {
        let mut stage = Stage::default();
        stage.refresh(editor);
        stage
    }
}

/// How far along a ray it enters a box, if it does: the slab method, which
/// narrows the stretch of the ray inside the box one axis at a time.
/// https://tavianator.com/2011/ray_box.html
fn ray_box(origin: Vec3, direction: Vec3, low: Vec3, high: Vec3) -> Option<f32> {
    let (mut enter, mut leave) = (0.0f32, f32::INFINITY);
    for a in 0..3 {
        let (t0, t1) = ((low[a] - origin[a]) / direction[a], (high[a] - origin[a]) / direction[a]);
        enter = enter.max(t0.min(t1));
        leave = leave.min(t0.max(t1));
    }
    (enter <= leave).then_some(enter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Command;
    use brickwright_core::document::Document;
    use brickwright_core::form::Form;

    #[test]
    fn a_ray_meets_a_box_where_it_enters_it() {
        let (low, high) = (Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0));
        assert_eq!(ray_box(Vec3::ZERO, Vec3::X, low, high), Some(1.0));
        assert_eq!(ray_box(Vec3::ZERO, -Vec3::X, low, high), None, "behind the ray");
        assert_eq!(ray_box(Vec3::new(0.0, 5.0, 0.0), Vec3::X, low, high), None, "beside it");
        let slanted = Vec3::new(1.0, 0.2, 0.1).normalize();
        assert!(ray_box(Vec3::ZERO, slanted, low, high).is_some());
        assert_eq!(ray_box(Vec3::new(2.0, 0.0, 0.0), Vec3::Z, low, high), Some(0.0), "from inside");
    }

    #[test]
    fn only_what_changed_is_built_again() {
        let mut editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
        let mut stage = Stage::default();
        let kinds = |changes: Vec<Change>| -> Vec<&'static str> {
            let name = |c: &Change| match c {
                Change::Backdrop => "backdrop",
                Change::Built(..) => "built",
                Change::Placed(_) => "placed",
                Change::Gone(..) => "gone",
            };
            changes.iter().map(name).collect()
        };
        assert_eq!(kinds(stage.refresh(&editor)), ["backdrop", "built"]);
        assert!(stage.refresh(&editor).is_empty(), "a still document costs nothing");
        editor.apply(Command::Move { id: 0, at: [5, 0, 0] }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["placed"], "a move builds nothing");
        editor.apply(Command::TurnGrid { grid: 0, turn: [0.0, 0.0, 0.6, 0.8] }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["placed"], "nor does turning its grid");
        editor.apply(Command::MoveGrid { grid: 0, at: [0.5, 0.25, 9.0] }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["placed"], "nor moving it");
        editor.apply(Command::Turn { id: 0, by: 15 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"], "a quarter turn turns the bricks");
        editor.apply(Command::Fold { id: 0, flip: 0b100, mirror: 0 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"], "and so does a flip");
        editor.apply(Command::Set { id: 0, key: "width".into(), value: 9 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"]);
        editor.apply(Command::Remove { id: 0 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["gone"]);
    }

    #[test]
    fn a_form_is_picked_where_it_stands_and_as_its_grid_is_turned() {
        // A bar 40 long along x on a grid 100 up; then the grid is turned a
        // quarter about z, and the bar lies along y.
        let mut editor = Editor::default();
        editor
            .apply(Command::Add { form: "cube".into(), grid: None, at: Some([0, 0, 100]) })
            .unwrap();
        for (key, value) in [("width", 40), ("depth", 2), ("height", 2)] {
            editor.apply(Command::Set { id: 0, key: key.into(), value }).unwrap();
        }
        let down = |x: f32, y: f32, stage: &Stage| {
            stage.pick(Vec3::new(x, y, 500.0), -Vec3::Z).map(|hit| hit.0)
        };
        let stage = Stage::built(&editor);
        assert_eq!((down(15.0, 0.0, &stage), down(0.0, 15.0, &stage)), (Some(0), None));
        let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        editor.apply(Command::TurnGrid { grid: 0, turn: quarter }).unwrap();
        let stage = Stage::built(&editor);
        assert_eq!((down(15.0, 0.0, &stage), down(0.0, 15.0, &stage)), (None, Some(0)));
        let hit = stage.pick(Vec3::new(0.0, 15.0, 500.0), -Vec3::Z).unwrap();
        assert!((hit.1 - 398.0).abs() < 0.01, "its top is at 102: {}", hit.1);
        // Moved along its grid's x, which now points along the world's y.
        editor.apply(Command::Move { id: 0, at: [30, 0, 0] }).unwrap();
        let stage = Stage::built(&editor);
        assert_eq!((down(0.0, 5.0, &stage), down(0.0, 45.0, &stage)), (None, Some(0)));
    }
}
