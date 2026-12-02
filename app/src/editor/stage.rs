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
//! In the window, forms are built on a thread of their own (see
//! [`Builder`]), so that a large form being resized does not hold the
//! window still. The form is shown as it last was until it is built anew.
//! Pictures, the MCP tools and the tests build in place, and so always
//! show what the document holds.
//!
//! It works in two steps. [`Stage::refresh`] compares the document with
//! what was built and builds what differs; it needs no graphics card, so
//! picking can be tested without one. [`Stage::sync`] then gives the card
//! what `refresh` changed.

use crate::editor::Editor;
use brickwright_core::brick::faces::{seen, Seen};
use brickwright_core::brick::shape::{shape, Face, CUBE};
use brickwright_core::document::{microbricks, Grid, Placed};
use brickwright_core::form::Form;
use brickwright_core::solid::Frame;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat3, Mat4, Quat, Vec3};
use brickwright_render::{Gpu, Renderer, Slice};
use std::collections::BTreeMap;

/// The renderer's set for the backdrop.
const BACKDROP: u32 = 0;

/// The id of a form that is shown and is not in the document: the one
/// being carried in from the panel's list. No form of a document has it.
pub const CARRIED: u32 = (1 << 26) - 2;

/// The renderer's set for a form's own bricks (`body` 0) or for one of
/// its parts (1 and up): the form's id plus one, with the body above it.
/// Ids are far under the bit the bodies begin at.
fn set(id: u32, body: usize) -> u32 {
    (id + 1) | (body as u32) << 26
}

/// The matrix from a grid's cells to the view, which is in microbricks: a
/// cell is half a microbrick. The one place the view and the document's
/// cells meet, so a point is in cells on a grid and in microbricks in the
/// world, and nothing between them is scaled by hand.
fn cell_scale() -> Mat4 {
    Mat4::from_scale(Vec3::splat(microbricks(1)))
}

/// The matrix from a form's own frame, in cells, to the world: its place
/// on its grid, then the grid's turn and place. With a part's frame, from
/// that part's frame to the world.
pub fn stands(grid: &Grid, at: [i32; 3], part: Option<&Frame>) -> Mat4 {
    let grid = Mat4::from_rotation_translation(Quat::from_array(grid.turn), Vec3::from(grid.at)) * cell_scale();
    let form = grid * Mat4::from_translation(Vec3::from(at.map(|v| v as f32)));
    match part {
        Some(frame) => {
            let axes = Mat3::from_cols_array_2d(&frame.axes);
            form * Mat4::from_translation(Vec3::from(frame.at)) * Mat4::from_mat3(axes)
        },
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
    /// For each body, which sides of its bricks can be seen.
    sides: Vec<Seen>,
    /// For each body, the box round each [`TOGETHER`] of its bricks, in
    /// their order: a ray that misses the box misses them all.
    reach: Vec<Vec<[Vec3; 2]>>,
    faces: usize,
}

/// How many bricks are tried against a ray as one, by the box round them.
/// A form's bricks come in the order they were laid, so those next to
/// each other in the list are near each other in space.
const TOGETHER: usize = 64;

impl Shown {
    fn new(built: Built, grid: Grid) -> Shown {
        let (placed, bricks, parts, sides) = built;
        let round = |bricks: &[Brick]| {
            let ends = [Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)];
            bricks.iter().fold(ends, |[low, high], brick| {
                let (min, max) = (brick.min.map(|v| v as f32), brick.max().map(|v| v as f32));
                [low.min(Vec3::from(min)), high.max(Vec3::from(max))]
            })
        };
        let bodies = std::iter::once(&bricks).chain(parts.iter().map(|(_, bricks)| bricks));
        let reach = bodies.map(|bricks| bricks.chunks(TOGETHER).map(round).collect()).collect();
        Shown { placed, grid, bricks, parts, sides, reach, faces: 0 }
    }

    /// Each body of the form: its own bricks, then each part's, with the
    /// matrix that stands them in the world.
    fn bodies(&self) -> impl Iterator<Item = (Mat4, &[Brick])> {
        let stands = |part| stands(&self.grid, self.placed.at, part);
        let parts = self.parts.iter().map(move |(frame, bricks)| (stands(Some(frame)), &bricks[..]));
        std::iter::once((stands(None), &self.bricks[..])).chain(parts)
    }
}

/// A form as built: what it was built from, its own bricks, each part's,
/// and for each of those bodies in turn, which sides of its bricks can be
/// seen. Finding those is most of the work for a form of few, very large
/// bricks, so it is done with the build and not when the card is given it.
pub type Built = (Placed, Vec<Brick>, Vec<(Frame, Vec<Brick>)>, Vec<Seen>);

/// What a form's bricks are made from. Its places are not part of it: they
/// are in the matrix. Two forms alike in this build the same bricks.
fn made(placed: &Placed) -> (Form, [u8; 4], u8, u8, u8) {
    (placed.form, placed.colour, placed.material, placed.quarter, placed.flip)
}

/// Builds a form: the one way a form's bricks are built for the editor,
/// on the stage, on its builder's thread, or as a file is opened (see
/// [`Stage::take_built`]).
pub fn built(placed: Placed) -> Built {
    let (bricks, parts) = (placed.bricks(), placed.parts());
    let bodies = std::iter::once(&bricks).chain(parts.iter().map(|(_, bricks)| bricks));
    let sides = bodies.map(|bricks| seen(bricks)).collect();
    (placed, bricks, parts, sides)
}

/// Builds forms on a thread of its own, one at a time.
///
/// One thread does every build the stage asks for, and lives as long as
/// the stage: the outlines it has laid are kept by thread (see
/// `brickwright_core::solid`), so a form whose depth or colour changes is
/// not laid again. A form built as its file was opened was laid on the
/// task's thread, so its first such change lays it here once more.
///
/// While a form is being built, further changes to the document wait.
/// When the build comes back it is shown, and the form is then built as
/// the document has it by that time: sizes a drag passed through
/// meanwhile are never built, yet the view keeps moving through a long
/// drag, one finished build after another.
#[cfg(not(target_arch = "wasm32"))]
struct Builder {
    jobs: std::sync::mpsc::Sender<Placed>,
    done: std::sync::mpsc::Receiver<Built>,
    /// The form being built, and when its build began.
    busy: Option<(u32, std::time::Instant)>,
    /// How long the last build took, in seconds: what the next is taken
    /// to need, for its bar.
    took: f32,
}

#[cfg(not(target_arch = "wasm32"))]
impl Builder {
    fn start() -> Builder {
        let (jobs, asked) = std::sync::mpsc::channel::<Placed>();
        let (done_by, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // Until the stage is gone, and its end of either line with it.
            for placed in asked {
                if done_by.send(built(placed)).is_err() {
                    break;
                }
            }
        });
        Builder { jobs, done, busy: None, took: 0.0 }
    }
}

/// How long a build goes on before its bar is shown, in seconds: shorter,
/// and the bar would flash at every change.
#[cfg(not(target_arch = "wasm32"))]
const PATIENCE: f32 = 0.3;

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
    /// The form being cut by the slice tool, and how it is shown (see
    /// [`crate::tools::cut`]).
    pub sliced: Option<(u32, Slice)>,
    /// A form shown as if it were in the document, where it would stand
    /// on a grid: the one being carried in from the panel's list. Its id
    /// is [`CARRIED`].
    pub carried: Option<(Placed, Grid)>,
    shown: BTreeMap<u32, Shown>,
    /// The backdrop's bricks and faces, once it has been looked at.
    backdrop: Option<(usize, usize)>,
    /// Which sides of the backdrop's bricks can be seen, kept so that it
    /// is given again quickly after a rest (see [`Stage::forget`]).
    backdrop_seen: Option<brickwright_core::brick::faces::Seen>,
    /// Set when the card has let go of every brick: each form, and the
    /// backdrop, are given again at the next sync.
    forgotten: bool,
    /// Forms built as a file was opened (see [`Stage::take_built`]),
    /// until the next refresh shows them.
    ready: Vec<Built>,
    /// Where forms are built, if not in place.
    #[cfg(not(target_arch = "wasm32"))]
    builder: Option<Builder>,
}

impl Stage {
    /// From here on, forms are built on a thread of their own. For the
    /// window: whatever takes a picture wants the document as it is.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_background(&mut self) {
        self.builder = Some(Builder::start());
    }

    /// Whether a form is being built in the background. Its bricks are
    /// shown by the first frame drawn after they are done, and nothing
    /// else asks for that frame: so while this is so, frames go on being
    /// drawn. Without that, a change made by one click, as a box ticked,
    /// showed only when the pointer next moved.
    pub fn busy(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        let busy = self.builder.as_ref().is_some_and(|builder| builder.busy.is_some());
        #[cfg(target_arch = "wasm32")]
        let busy = false;
        busy
    }

    /// A build that has gone on long enough to be shown a bar for: how
    /// much of it is taken to be done, going by how long the last build
    /// took, and when it began.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn building(&self) -> Option<(f32, std::time::Instant)> {
        let builder = self.builder.as_ref()?;
        let (_, began) = builder.busy?;
        let taken = began.elapsed().as_secs_f32();
        // Never quite done until it is: the last build is only a guide.
        let share = (taken / builder.took.max(2.0 * PATIENCE)).min(0.95);
        (taken > PATIENCE).then_some((share, began))
    }

    /// A form's bricks: built here, or asked of the builder, which gives
    /// them at a later `refresh`.
    fn build(&mut self, placed: &Placed) -> Option<Built> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(builder) = &mut self.builder {
            if builder.busy.is_none() && builder.jobs.send(*placed).is_ok() {
                builder.busy = Some((placed.id, std::time::Instant::now()));
            }
            return None;
        }
        Some(built(*placed))
    }

    /// The build the builder has finished, if it has one.
    fn finished(&mut self) -> Option<Built> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(builder) = &mut self.builder {
            let built = builder.done.try_recv().ok()?;
            let (_, began) = builder.busy.take()?;
            builder.took = began.elapsed().as_secs_f32();
            return Some(built);
        }
        None
    }

    /// Builds again what the document changed, and says what the card must
    /// be given.
    fn refresh(&mut self, editor: &Editor) -> Vec<Change> {
        let mut changes = Vec::new();
        // A build that has come back is shown, if its form is still there:
        // as it was built, which the document may have moved on from.
        let show = |shown: &mut BTreeMap<u32, Shown>, built: Built, grid: Grid| {
            let id = built.0.id;
            let was = shown.insert(id, Shown::new(built, grid));
            Change::Built(id, was.map_or(0, |was| 1 + was.parts.len()))
        };
        // What is to be shown: the document's forms, and the one carried.
        let grid_of = |placed: &Placed| *editor.document.grid(placed.grid).expect("a form's grid");
        let staged: Vec<(Placed, Grid)> = editor
            .document
            .forms()
            .iter()
            .map(|placed| (*placed, grid_of(placed)))
            .chain(self.carried)
            .collect();
        let staged_as = |id: u32| staged.iter().find(|(placed, _)| placed.id == id);
        if let Some(built) = self.finished() {
            let grid = staged_as(built.0.id).map(|(_, grid)| *grid);
            changes.extend(grid.map(|grid| show(&mut self.shown, built, grid)));
        }
        // The backdrop is given once, and again if a file opened added to it.
        let forgotten = std::mem::take(&mut self.forgotten);
        if self.backdrop.is_none_or(|(bricks, _)| bricks != editor.backdrop.len()) {
            (self.backdrop, self.backdrop_seen) = (Some((editor.backdrop.len(), 0)), None);
            changes.push(Change::Backdrop);
        } else if forgotten {
            changes.push(Change::Backdrop);
        }
        let gone: Vec<u32> = self.shown.keys().copied().filter(|id| staged_as(*id).is_none()).collect();
        for id in gone {
            let bodies = self.shown.remove(&id).map_or(0, |shown| 1 + shown.parts.len());
            changes.push(Change::Gone(id, bodies));
        }
        // Every form still shown, after the card let go of their bricks, as
        // it is shown now: one still being built is given when it is.
        if forgotten {
            changes.extend(self.shown.keys().map(|&id| Change::Built(id, 0)));
        }
        for (placed, grid) in &staged {
            let grid = *grid;
            match self.shown.get_mut(&placed.id) {
                Some(shown) if shown.placed == *placed && shown.grid == grid => {},
                Some(shown) if made(&shown.placed) == made(placed) => {
                    (shown.placed, shown.grid) = (*placed, grid);
                    changes.push(Change::Placed(placed.id));
                },
                // A form built as its file was opened is shown as it was
                // built, where it now stands. Any other is built, and until
                // it is, it is shown as it was, where it was.
                _ => {
                    let ready = self.ready.iter().position(|built| made(&built.0) == made(placed));
                    let built = match ready {
                        Some(at) => {
                            let (_, bricks, parts, sides) = self.ready.swap_remove(at);
                            Some((*placed, bricks, parts, sides))
                        },
                        None => self.build(placed),
                    };
                    changes.extend(built.map(|built| show(&mut self.shown, built, grid)));
                },
            }
        }
        // What was built for forms no longer there is not kept.
        self.ready.clear();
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
                    let sides = self.backdrop_seen.get_or_insert_with(|| seen(bricks));
                    let faces = renderer.set_bricks(gpu, BACKDROP, bricks, sides, cell_scale());
                    self.backdrop = Some((bricks.len(), faces));
                },
                Change::Backdrop => {},
                Change::Gone(id, bodies) => (0..bodies).for_each(|body| renderer.remove(set(id, body))),
                Change::Placed(id) => {
                    for (body, (model, _)) in self.shown[&id].bodies().enumerate() {
                        renderer.set_model(set(id, body), model);
                    }
                },
                Change::Built(id, was) => {
                    let shown = &self.shown[&id];
                    let mut faces = 0;
                    for (body, (model, bricks)) in shown.bodies().enumerate() {
                        let sides = &shown.sides[body];
                        faces += renderer.set_bricks(gpu, set(id, body), bricks, sides, model);
                        // A form's parts may lie in one plane where they
                        // meet: each is a layer, so that they do not flicker.
                        renderer.set_layer(set(id, body), body as u32);
                    }
                    // The bodies it had and has no more.
                    (1 + shown.parts.len()..was).for_each(|body| renderer.remove(set(id, body)));
                    self.shown.get_mut(&id).expect("refresh built it").faces = faces;
                },
            }
        }
        // Every body is told, each frame: the renderer does nothing for
        // one that glows as it did.
        for (id, shown) in &self.shown {
            let glow = if self.glowing.contains(id) { 1.0 } else { 0.0 };
            (0..1 + shown.parts.len()).for_each(|body| renderer.set_glow(set(*id, body), glow));
            // A slice is in the frame of the form's own bricks: its parts,
            // on frames of their own, are not shown cut.
            let sliced = self.sliced.filter(|(sliced, _)| sliced == id);
            renderer.set_slice(set(*id, 0), sliced.map_or(Slice::default(), |(_, slice)| slice));
        }
        !changes.is_empty()
    }

    /// Forms built as a file was opened, to check that they were not too
    /// many bricks: the next refresh shows each form the document then has
    /// that is unbuilt and was built the same, with these bricks, in place
    /// of building it again. Those it finds no form for are dropped.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_built(&mut self, built: Vec<Built>) {
        self.ready.extend(built);
    }

    /// The card has let go of every brick ([`Renderer::rest`]): the next
    /// sync gives each form, and the backdrop, again.
    pub fn forget(&mut self) {
        self.forgotten = true;
    }

    /// How many bricks are shown, and how many faces the card was given.
    pub fn counts(&self) -> (usize, usize) {
        let (bricks, faces) = self.backdrop.unwrap_or((0, 0));
        self.shown.values().fold((bricks, faces), |(b, f), shown| {
            (b + shown.bodies().map(|(_, bricks)| bricks.len()).sum::<usize>(), f + shown.faces)
        })
    }

    /// What a ray from `eye` along `direction` meets first. A brick is
    /// its own shape, not its box: what is seen past a ramp's slope can
    /// be pointed at.
    pub fn pick(&self, eye: Vec3, direction: Vec3) -> Option<Hit> {
        let mut nearest: Option<Hit> = None;
        let bodies = self
            .shown
            .iter()
            .flat_map(|(id, shown)| shown.bodies().zip(&shown.reach).map(move |(body, reach)| (id, body, reach)));
        for (id, (model, bricks), reach) in bodies {
            // The ray in the body's own frame. The matrix turns, moves and
            // scales, so the ray's direction is not of length one there,
            // and a distance along it, as a multiple of the direction, is
            // the same in both.
            let back = model.inverse();
            let (origin, direction) = (back.transform_point3(eye), back.transform_vector3(direction));
            for (bricks, [low, high]) in bricks.chunks(TOGETHER).zip(reach) {
                // Bricks no nearer than what is met already are passed by.
                let near = ray_box(origin, direction, *low, *high);
                if near.is_none_or(|near| nearest.is_some_and(|best| near >= best.far)) {
                    continue;
                }
                for brick in bricks {
                    if let Some(far) = ray_brick(origin, direction, brick) {
                        if nearest.is_none_or(|best| far < best.far) {
                            nearest = Some(Hit { id: *id, far, brick: *brick, model });
                        }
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

/// What a ray met: a brick of a form.
#[derive(Clone, Copy)]
pub struct Hit {
    /// The form's id.
    pub id: u32,
    /// How far along the ray.
    pub far: f32,
    /// The brick, in the frame of the form's body it is of, and where
    /// that frame stands in the world.
    pub brick: Brick,
    pub model: Mat4,
}

/// How far along a ray it meets a brick, if it does. Its box is tried
/// first, which is all there is to a cube and rules out most others. A
/// brick of another shape is then tried face by face.
fn ray_brick(origin: Vec3, direction: Vec3, brick: &Brick) -> Option<f32> {
    let low = Vec3::from(brick.min.map(|v| v as f32));
    let high = Vec3::from(brick.max().map(|v| v as f32));
    let boxed = ray_box(origin, direction, low, high)?;
    if brick.shape == CUBE {
        return Some(boxed);
    }
    // A corner of the box: bit `a` of its number is its side along axis `a`.
    let corner = |c: u8| Vec3::from([0, 1, 2].map(|a| if c >> a & 1 == 1 { high[a] } else { low[a] }));
    let triangles = shape(brick.shape)?.faces().iter().flat_map(Face::triangles);
    let met = triangles.filter_map(|t| ray_triangle(origin, direction, t.map(corner)));
    met.min_by(f32::total_cmp)
}

/// How far along a ray it crosses a triangle, if it does.
/// https://en.wikipedia.org/wiki/M%C3%B6ller%E2%80%93Trumbore_intersection_algorithm
fn ray_triangle(origin: Vec3, direction: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let across = direction.cross(ac);
    let facing = ab.dot(across);
    // Edge on, the ray lies in the triangle's plane and crosses nothing.
    if facing.abs() < 1e-9 {
        return None;
    }
    let from = origin - a;
    let u = from.dot(across) / facing;
    let along = from.cross(ab);
    let v = direction.dot(along) / facing;
    let far = ac.dot(along) / facing;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far >= 0.0).then_some(far)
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

    /// A ramp is met only where it is: a ray down through the half of its
    /// box that its slope leaves empty goes on to what is under it.
    #[test]
    fn a_ray_passes_the_empty_half_of_a_ramps_box() {
        // The box less its two corners at high x and high y: an upright
        // slope from one edge of its foot to the opposite.
        let ramp = Brick { min: [0; 3], ext: [10; 3], shape: 0x77, material: 0, colour: [9; 4] };
        let down = |x: f32, y: f32| ray_brick(Vec3::new(x, y, 50.0), -Vec3::Z, &ramp);
        assert_eq!(down(1.0, 1.0), Some(40.0), "its top");
        assert_eq!(down(4.0, 4.0), Some(40.0), "its top, near the slope");
        assert_eq!(down(6.0, 6.0), None, "past its slope");
        let cube = Brick { shape: CUBE, ..ramp };
        assert_eq!(ray_brick(Vec3::new(9.0, 9.0, 50.0), -Vec3::Z, &cube), Some(40.0));
    }

    /// In the background, a form is shown as it was until its build comes
    /// back, and what is built last is what the document holds last: a
    /// size passed through while another was being built is never built.
    #[test]
    fn in_the_background_the_last_size_asked_is_the_one_shown() {
        let mut editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
        let mut stage = Stage::default();
        stage.in_background();
        let settle = |stage: &mut Stage, editor: &Editor| {
            let mut builds = 0;
            // Until a refresh finds nothing to build and nothing building.
            loop {
                let changes = stage.refresh(editor);
                builds += changes.iter().filter(|c| matches!(c, Change::Built(..))).count();
                if stage.builder.as_ref().unwrap().busy.is_none() {
                    return builds;
                }
                std::thread::yield_now();
            }
        };
        assert!(stage.shown.is_empty(), "nothing is built in place");
        assert_eq!(settle(&mut stage, &editor), 1);
        assert_eq!(stage.shown[&0].bricks, editor.document.forms()[0].bricks());
        // Three sizes one after another, with a refresh after each.
        for width in [30, 31, 32] {
            let set = crate::editor::Command::Set { id: 0, key: "width".into(), value: width };
            editor.apply(set).unwrap();
            stage.refresh(&editor);
        }
        assert!(settle(&mut stage, &editor) <= 2, "not one build a size");
        assert_eq!(stage.shown[&0].placed, editor.document.forms()[0]);
        assert_eq!(stage.shown[&0].bricks, editor.document.forms()[0].bricks());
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
        editor.apply(Command::Fold { id: 0, flip: 0b100 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"], "and so does a flip");
        editor.apply(Command::Set { id: 0, key: "width".into(), value: 9 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"]);
        editor.apply(Command::Remove { id: 0 }).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["gone"]);
        // After the card lets go of every brick, all that is shown is given
        // again, once, and nothing that is gone.
        editor.apply(Command::Undo).unwrap();
        assert_eq!(kinds(stage.refresh(&editor)), ["built"]);
        editor.apply(Command::Redo).unwrap();
        stage.forget();
        assert_eq!(kinds(stage.refresh(&editor)), ["backdrop", "gone"]);
        editor.apply(Command::Undo).unwrap();
        stage.refresh(&editor);
        stage.forget();
        assert_eq!(kinds(stage.refresh(&editor)), ["backdrop", "built"]);
        assert!(stage.refresh(&editor).is_empty());
    }

    /// A file's forms, built as it was opened to count their bricks, are
    /// shown with those bricks, where the editor put them, and none is
    /// built again: nothing is sent to the builder.
    #[test]
    fn a_files_forms_are_not_built_again_to_be_shown() {
        let mut editor = Editor::default();
        for form in ["arch", "sphere", "sphere", "pyramid"] {
            editor.apply(Command::Add { form: form.into(), grid: None, at: None }).unwrap();
        }
        editor.apply(Command::Turn { id: 1, by: 15 }).unwrap();
        editor.apply(Command::Fold { id: 2, flip: 0b1 }).unwrap();
        let bytes = crate::export::prefab_bytes(&editor.build()).unwrap();
        let opened = crate::export::open::prefab(&bytes, &Default::default()).unwrap();
        // Opened beside a form, which the editor builds.
        let mut into = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
        into.apply(Command::Insert(opened.document.expect("its record"))).unwrap();
        let mut stage = Stage::default();
        stage.in_background();
        stage.take_built(opened.built);
        stage.refresh(&into);
        let (cube, opened) = into.document.forms().split_first().expect("forms");
        assert_eq!(stage.builder.as_ref().and_then(|builder| builder.busy).map(|(id, _)| id), Some(cube.id));
        let as_built = |placed: &Placed| {
            stage
                .shown
                .get(&placed.id)
                .is_some_and(|shown| shown.placed == *placed && shown.bricks == placed.bricks())
        };
        assert!(opened.iter().all(as_built), "each form opened is shown at once, as it was built to be counted");
        assert!(stage.ready.is_empty(), "and nothing built is kept past the refresh");
    }

    /// A form carried in is shown with the document's forms, on the grid
    /// given with it, and is gone once it is carried no more.
    #[test]
    fn a_carried_form_is_shown_until_it_is_let_go() {
        let editor = Editor::default();
        let document = Document::of(Form::new("cube").unwrap());
        let (placed, grid) = (document.forms()[0], document.grids()[0]);
        // 50 microbricks along x: 100 cells.
        let carried = (Placed { id: CARRIED, at: [100, 0, 0], ..placed }, grid);
        let mut stage = Stage { carried: Some(carried), ..Stage::default() };
        let down = |stage: &Stage| stage.pick(Vec3::new(55.0, 5.0, 500.0), -Vec3::Z);
        stage.refresh(&editor);
        assert_eq!(down(&stage).map(|hit| hit.id), Some(CARRIED));
        stage.carried = None;
        stage.refresh(&editor);
        assert!(down(&stage).is_none() && stage.counts() == (0, 0));
    }

    #[test]
    fn a_form_is_picked_where_it_stands_and_as_its_grid_is_turned() {
        // A bar 40 microbricks long along x on a grid 100 up (200 cells);
        // then the grid is turned a quarter about z, and the bar lies
        // along y.
        let mut editor = Editor::default();
        editor.apply(Command::Add { form: "cube".into(), grid: None, at: Some([0, 0, 200]) }).unwrap();
        for (key, value) in [("width", 40), ("depth", 2), ("height", 2)] {
            editor.apply(Command::Set { id: 0, key: key.into(), value }).unwrap();
        }
        let down = |x: f32, y: f32, stage: &Stage| stage.pick(Vec3::new(x, y, 500.0), -Vec3::Z).map(|hit| hit.id);
        let stage = Stage::built(&editor);
        assert_eq!((down(15.0, 0.0, &stage), down(0.0, 15.0, &stage)), (Some(0), None));
        let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        editor.apply(Command::TurnGrid { grid: 0, turn: quarter }).unwrap();
        let stage = Stage::built(&editor);
        assert_eq!((down(15.0, 0.0, &stage), down(0.0, 15.0, &stage)), (None, Some(0)));
        let hit = stage.pick(Vec3::new(0.0, 15.0, 500.0), -Vec3::Z).unwrap();
        assert!((hit.far - 398.0).abs() < 0.01, "its top is at 102: {}", hit.far);
        // The brick it met is given too, in its form's own frame, with
        // where that frame stands: its top there is the hit in the world.
        let top = hit.model.transform_point3(Vec3::from(hit.brick.max().map(|v| v as f32)));
        assert!((top.z - 102.0).abs() < 0.01, "{top}");
        // Moved 30 microbricks along its grid's x, which now points along
        // the world's y.
        editor.apply(Command::Move { id: 0, at: [60, 0, 0] }).unwrap();
        let stage = Stage::built(&editor);
        assert_eq!((down(0.0, 5.0, &stage), down(0.0, 45.0, &stage)), (None, Some(0)));
    }
}
