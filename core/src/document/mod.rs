//! A document: the forms of a build and the grids they stand on.
//!
//! The game keeps bricks on grids. The world has one, and any other grid can
//! stand at any angle and any place, and pass through the others. Bricks on
//! one grid are held to its lattice and to quarter turns; the grid itself is
//! free. The document follows the game:
//!
//! - every form is on a numbered **grid**;
//!
//! - a grid has a place and a turn. A grid that is not turned is **level**:
//!   it is the world's own grid, so its place is on the world's cells. A
//!   turned grid can stand anywhere;
//!
//! - a form has a place **within its grid**, in cells, and one of the 24
//!   quarter-turn orientations.
//!
//! A **cell** is the game's own unit of place: half a microbrick along each
//! axis. The game places a brick at any cell, so one brick can stand half a
//! microbrick over from another, and a form can too. Forms are built in
//! whole microbricks about their own origin, since a brick's sides are
//! whole microbricks; [`Placed`] gives its bricks and boxes in cells, and
//! from there on the document, overlap, saves and export are all in cells.
//! Only the editor's view and its numbers are in microbricks, through
//! [`microbricks`] and [`cells`].
//!
//! The document is plain data and small. Undo keeps whole copies of it, and
//! a save is this and nothing more: bricks are never saved, since they are a
//! pure function of it.

use crate::brick::shape::{ORIENTATIONS, UPRIGHT as UNTURNED};
use crate::form::{Form, Handle, PARTS, UNPAINTED};
use crate::solid::{Block, Frame, Part, Solid};
use crate::Brick;

pub mod overlap;

/// The most forms a document may hold. A document can come from a file or
/// from MCP, so its size is bounded.
pub const MOST_FORMS: usize = 10_000;

/// How far from the origin a form or a grid may be placed, in cells, along
/// each axis. Far inside what a brick's place can hold, and every cell
/// within it is exact as an `f32` (which holds every whole number to
/// 2^24), so that a place shown in microbricks is the place.
pub const REACH: i32 = 1 << 24;

/// Cells to a microbrick along each axis.
pub const CELLS: i32 = 2;

/// A length or place in cells, in microbricks: what the editor shows. A
/// cell is half a microbrick, so 7 is 3.5.
pub fn microbricks(cells: i32) -> f32 {
    cells as f32 / CELLS as f32
}

/// The nearest cell to a length or place in microbricks, such as a
/// number typed or a point in the view. What is not a number is nought,
/// and a number past what an `i32` holds is held at the most (a float's
/// `as` saturates); the document then holds a place within reach.
pub fn cells(microbricks: f64) -> i32 {
    (microbricks * f64::from(CELLS)).round() as i32
}

/// A brick built in whole microbricks, in cells: where a form's bricks,
/// and a scene's, join the document's.
///
/// A side doubled must fit a `u16`, so a brick's side may be at most
/// 32,767 microbricks. A form's settings hold it far inside that: each is
/// at most the game's longest brick, 4,000 microbricks, and a form's box
/// is a few of those at most. A raw brick file's bricks are held to it as
/// they are read ([`crate::brick::LONGEST_READ`]).
pub fn in_cells(brick: Brick) -> Brick {
    Brick { min: brick.min.map(|v| v * CELLS), ext: brick.ext.map(|v| v * CELLS as u16), ..brick }
}

/// A turn in space, as a unit quaternion: x, y, z, w.
pub type Turn = [f32; 4];

/// No turn at all.
pub const UPRIGHT: Turn = [0.0, 0.0, 0.0, 1.0];

/// A vector turned by `turn`.
/// https://en.wikipedia.org/wiki/Quaternions_and_spatial_rotation#Using_quaternions_as_rotations
pub fn turned(turn: Turn, v: [f32; 3]) -> [f32; 3] {
    let (q, w) = ([turn[0], turn[1], turn[2]], turn[3]);
    let cross =
        |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    // v + 2 q x (q x v + w v)
    let inner = cross(q, v);
    let outer = cross(q, [inner[0] + w * v[0], inner[1] + w * v[1], inner[2] + w * v[2]]);
    [v[0] + 2.0 * outer[0], v[1] + 2.0 * outer[1], v[2] + 2.0 * outer[2]]
}

/// A turn made fit to keep: of length one, or [`UPRIGHT`] if it is not a
/// turn at all (zero, or not numbers). A turn within a hair of none is none,
/// so that a grid turned back by hand is level again.
pub fn sound(turn: Turn) -> Turn {
    let length = turn.iter().map(|c| c * c).sum::<f32>().sqrt();
    if !length.is_finite() || length < 1e-6 {
        return UPRIGHT;
    }
    let turn = turn.map(|c| c / length);
    if turn[3].abs() > 1.0 - 1e-7 {
        UPRIGHT
    } else {
        turn
    }
}

/// A grid: where it stands and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub id: u32,
    /// Where the grid's origin stands in the world, in microbricks: the
    /// view's unit. On the world's cells, whole or half microbricks,
    /// while the grid is level.
    pub at: [f32; 3],
    pub turn: Turn,
}

impl Grid {
    /// Whether the grid is the world's own: not turned, and on the
    /// world's cells, so that its bricks are on the world's lattice. A
    /// grid at any other place, or turned, goes to the game as a grid of
    /// its own.
    pub fn is_level(&self) -> bool {
        self.turn == UPRIGHT && self.at.iter().all(|v| (v * CELLS as f32).fract() == 0.0)
    }

    /// A point of the grid, in the world. Both are in microbricks, the
    /// view's unit: a place on the grid in cells is shown through
    /// [`microbricks`].
    pub fn in_world(&self, local: [f32; 3]) -> [f32; 3] {
        let v = turned(self.turn, local);
        [v[0] + self.at[0], v[1] + self.at[1], v[2] + self.at[2]]
    }

    /// Holds the grid to what a grid may be: a sound turn, and within
    /// reach. Its place is any place: see [`kept`] for keeping it on the
    /// world's lattice.
    fn settle(&mut self) {
        self.turn = sound(self.turn);
        let reach = microbricks(REACH);
        self.at = self.at.map(|v| if v.is_finite() { v.clamp(-reach, reach) } else { 0.0 });
    }
}

/// Where a grid with this turn is put when it is moved to `at` by a drag:
/// an unturned grid on the nearest cell, so that it stays the world's own
/// (see [`Grid::is_level`]), and a turned one anywhere. A place typed in
/// is put exactly where it says.
pub fn kept(turn: Turn, at: [f32; 3]) -> [f32; 3] {
    match sound(turn) == UPRIGHT {
        true => at.map(|v| microbricks(cells(f64::from(v)))),
        false => at,
    }
}

/// A form in a document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// A number that stays the form's own while the document lives, however
    /// forms before it come and go.
    pub id: u32,
    /// The grid it is on.
    pub grid: u32,
    pub form: Form,
    /// Where the form's origin stands on its grid, in cells.
    pub at: [i32; 3],
    /// How the form is turned on its grid: one of the game's 24
    /// orientations, which are the quarter turns.
    pub quarter: u8,
    /// The axes the form is flipped along: bit 0 for its own x, 1 for y,
    /// 2 for z. Flipped, it is its mirror image about the middle of its
    /// box: an arch stands on its crown.
    pub flip: u8,
    pub colour: [u8; 4],
    /// The game's material for its bricks (see [`Brick::material`]).
    pub material: u8,
}

impl Placed {
    /// The form's bricks about its own origin, turned by its quarter turns
    /// but not yet moved to `at`. The renderer moves a form by a matrix, so
    /// moving one builds nothing.
    pub fn bricks(&self) -> Vec<Brick> {
        let bricks = self.built(&self.solid());
        if self.quarter == UNTURNED {
            return bricks;
        }
        bricks.iter().map(|brick| brick.turned(self.quarter)).collect()
    }

    /// A solid's bricks, of the form's material, in cells.
    fn built(&self, solid: &Solid) -> Vec<Brick> {
        let bricks = crate::solid::build(solid).into_iter();
        bricks.map(|brick| Brick { material: self.material, ..in_cells(brick) }).collect()
    }

    /// The form's parts that stand on grids of their own: each one's frame
    /// in the form's, in cells, as the form is turned, and its bricks in
    /// that frame.
    pub fn parts(&self) -> Vec<(Frame, Vec<Brick>)> {
        let built = |part: Part| {
            let frame = Frame { at: part.frame.at.map(|v| v * CELLS as f32), ..part.frame };
            (frame.turned(self.quarter), self.built(&part.solid))
        };
        self.solid().parts.into_iter().map(built).collect()
    }

    /// The form's solid, flipped as the form is.
    ///
    /// It is flipped about the middle of its box with nothing cut out of
    /// it, so that what is cut out is flipped with the rest: a cut made on
    /// one side of a flipped form stays on that side, however much it
    /// takes. Uncut, that box is its own, and a flip does not move it.
    fn solid(&self) -> Solid {
        let mut solid = self.form.solid(self.colour);
        let twice = self.flipped_about();
        for axis in (0..3).filter(|axis| self.flip >> axis & 1 == 1) {
            solid = crate::solid::across(solid, axis, twice[axis]);
        }
        solid
    }

    /// Twice the middle of the form's box with nothing cut out of it,
    /// along each axis: the plane it is flipped about (see `solid`).
    fn flipped_about(&self) -> [i32; 3] {
        let (low, high) = match self.flip {
            0 => ([0; 3], [0; 3]),
            _ => self.form.uncut().bounds(),
        };
        std::array::from_fn(|a| low[a] + high[a])
    }

    /// The box round the form about its own origin, as it is turned: its
    /// low and high corners, in cells.
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let (mut low, mut high) = self.form.bounds();
        let twice = self.flipped_about();
        for axis in (0..3).filter(|axis| self.flip >> axis & 1 == 1) {
            (low[axis], high[axis]) = (twice[axis] - high[axis], twice[axis] - low[axis]);
        }
        let turn = ORIENTATIONS[self.quarter as usize % 24];
        let ends: [(i32, i32); 3] = std::array::from_fn(|i| turn.stretch(i, low, high));
        (ends.map(|(low, _)| low * CELLS), ends.map(|(_, high)| high * CELLS))
    }

    /// The box a cut is measured in (see [`crate::solid::Block`]), in
    /// microbricks: the form's own unit, since a cut is made at whole
    /// microbricks of the form's own box. It is the form's box with
    /// nothing cut out of it, flipped and turned as the form is, in the
    /// frame of the form's bricks as [`Placed::bricks`] gives them, at
    /// half their scale. With it, along each axis of that frame, the
    /// form's own axis there and whether it runs the other way: so a share
    /// of this box along an axis is a share of the form's own box along
    /// its own.
    pub fn cutting(&self) -> ([i32; 3], [i32; 3], [(usize, bool); 3]) {
        // Flipped about its own middle, the box stays where it is.
        let own = self.form.uncut().bounds();
        let turn = ORIENTATIONS[self.quarter as usize % 24];
        let ends: [(i32, i32); 3] = std::array::from_fn(|i| turn.stretch(i, own.0, own.1));
        let axes = std::array::from_fn(|i| {
            let own = turn.axis[i] as usize;
            // Its low side is on the high side of the frame: it runs back.
            (own, self.side(own, false).1)
        });
        (ends.map(|(low, _)| low), ends.map(|(_, high)| high), axes)
    }

    /// The block that takes away the part of the form past up to three
    /// planes, given in microbricks in the frame of [`Placed::cutting`]:
    /// along each axis, where a plane stands, and whether the part on its
    /// high side is taken or the part on its low.
    /// Along an axis with no plane, the block is the whole form. The
    /// planes are shares of the box of [`Placed::cutting`], so the block
    /// grows with the form.
    pub fn block(&self, planes: [Option<(f64, bool)>; 3]) -> Block {
        let (low, high, axes) = self.cutting();
        let mut block = [[0, PARTS]; 3];
        for (a, plane) in planes.iter().enumerate() {
            let Some((at, high_side)) = *plane else { continue };
            let size = (high[a] - low[a]).max(1) as f64;
            let share = ((at - low[a] as f64) / size * PARTS as f64).round() as i64;
            let (own, back) = axes[a];
            let (share, high_side) = match back {
                true => (PARTS - share.clamp(0, PARTS), !high_side),
                false => (share.clamp(0, PARTS), high_side),
            };
            block[own] = if high_side { [share, PARTS] } else { [0, share] };
        }
        block
    }

    /// Where a side of the form's own box is once the form is flipped and
    /// turned: the axis of its grid, and whether the high end of it.
    fn side(&self, own: usize, high: bool) -> (usize, bool) {
        let turn = ORIENTATIONS[self.quarter as usize % 24];
        let axis = (0..3).find(|&i| turn.axis[i] as usize == own).expect("every axis goes somewhere");
        // A side that is flipped is the other side of the box.
        let flipped = self.flip >> own & 1 == 1;
        (axis, high ^ flipped ^ (turn.flip >> axis & 1 == 1))
    }

    /// The form's handles, each on the side of the box it is on once the
    /// form is turned.
    pub fn handles(&self) -> Vec<Handle> {
        let turned = |handle: Handle| {
            let (axis, high) = self.side(handle.axis, handle.high);
            let aside = handle.aside.map(|(own, end, halves)| {
                let (axis, end) = self.side(own, end);
                (axis, end, halves)
            });
            let also = handle.also.map(|(setting, own, more)| {
                let (axis, more) = self.side(own, more);
                (setting, axis, more)
            });
            let stands = handle.stands.map(|(own, end)| self.side(own, end));
            Handle { axis, high, aside, also, stands, ..handle }
        };
        self.form.handles().into_iter().map(turned).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    grids: Vec<Grid>,
    forms: Vec<Placed>,
    /// The ids the next form and the next grid are given.
    next: u32,
    next_grid: u32,
}

impl Document {
    pub fn forms(&self) -> &[Placed] {
        &self.forms
    }

    pub fn grids(&self) -> &[Grid] {
        &self.grids
    }

    pub fn get(&self, id: u32) -> Option<&Placed> {
        self.forms.iter().find(|placed| placed.id == id)
    }

    pub fn grid(&self, id: u32) -> Option<&Grid> {
        self.grids.iter().find(|grid| grid.id == id)
    }

    /// The forms on a grid.
    pub fn on_grid(&self, grid: u32) -> impl Iterator<Item = &Placed> {
        self.forms.iter().filter(move |placed| placed.grid == grid)
    }

    /// A new grid at a place and a turn, with nothing on it yet.
    pub fn add_grid(&mut self, at: [f32; 3], turn: Turn) -> u32 {
        let id = self.next_grid;
        self.next_grid += 1;
        let mut grid = Grid { id, at, turn };
        grid.settle();
        self.grids.push(grid);
        id
    }

    /// Adds a form to a grid, settled to what it can build. Returns its
    /// id, or `None` if the document is full or there is no such grid.
    pub fn add(&mut self, mut form: Form, grid: u32, at: [i32; 3], colour: [u8; 4]) -> Option<u32> {
        if self.forms.len() >= MOST_FORMS || self.grid(grid).is_none() {
            return None;
        }
        form.settle();
        let id = self.next;
        self.next += 1;
        let at = at.map(|v| v.clamp(-REACH, REACH));
        self.forms.push(Placed { id, grid, form, at, quarter: UNTURNED, flip: 0, colour, material: 0 });
        Some(id)
    }

    /// Removes a form, and its grid with it if that leaves the grid empty.
    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.forms.len();
        self.forms.retain(|placed| placed.id != id);
        self.drop_empty_grids();
        self.forms.len() != before
    }

    fn drop_empty_grids(&mut self) {
        let forms = &self.forms;
        self.grids.retain(|grid| forms.iter().any(|placed| placed.grid == grid.id));
    }

    /// Changes the form `id` with `change`, then holds it to what a form
    /// may be and settles it. A shape it cannot be built in is passed
    /// over: it keeps the shape it had. `None` if there is no such form.
    pub fn change(&mut self, id: u32, change: impl FnOnce(&mut Placed)) -> Option<()> {
        let grids = &self.grids;
        let placed = self.forms.iter_mut().find(|placed| placed.id == id)?;
        let (grid, was) = (placed.grid, placed.form);
        change(placed);
        placed.id = id;
        placed.at = placed.at.map(|v| v.clamp(-REACH, REACH));
        placed.quarter %= 24;
        placed.flip &= 7;
        // A form cannot be put on a grid that is not there.
        if !grids.iter().any(|g| g.id == placed.grid) {
            placed.grid = grid;
        }
        placed.form.settle();
        if placed.form != was && !placed.form.builds() {
            placed.form = was;
        }
        // Only a form that left its grid can have left it empty.
        if placed.grid != grid {
            self.drop_empty_grids();
        }
        Some(())
    }

    /// Changes the grid `id` with `change`, then holds it to what a grid
    /// may be. Returns whether there is such a grid.
    pub fn change_grid(&mut self, id: u32, change: impl FnOnce(&mut Grid)) -> bool {
        let Some(grid) = self.grids.iter_mut().find(|grid| grid.id == id) else { return false };
        change(grid);
        grid.id = id;
        grid.settle();
        true
    }

    /// Every brick on the level grids, each where it stands in the world:
    /// the bricks of the world's own grid.
    pub fn bricks(&self) -> Vec<Brick> {
        let mut out = Vec::new();
        for grid in self.grids.iter().filter(|grid| grid.is_level()) {
            let at = grid.at.map(|v| cells(f64::from(v)));
            out.extend(
                self.grid_bricks(grid.id)
                    .into_iter()
                    .map(|brick| Brick { min: std::array::from_fn(|a| brick.min[a] + at[a]), ..brick }),
            );
        }
        out
    }

    /// The bricks of every form on a grid, each where it stands on it.
    pub fn grid_bricks(&self, grid: u32) -> Vec<Brick> {
        let mut out = Vec::new();
        for placed in self.on_grid(grid) {
            out.extend(
                placed
                    .bricks()
                    .into_iter()
                    .map(|brick| Brick { min: std::array::from_fn(|a| brick.min[a] + placed.at[a]), ..brick }),
            );
        }
        out
    }

    /// The box round everything on a grid, on the grid: its low and high
    /// corners. `None` for a grid with nothing on it.
    pub fn grid_bounds(&self, grid: u32) -> Option<([i32; 3], [i32; 3])> {
        let boxes = self.on_grid(grid).map(|placed| {
            let (low, high) = placed.bounds();
            let at = placed.at;
            ([0, 1, 2].map(|a| low[a] + at[a]), [0, 1, 2].map(|a| high[a] + at[a]))
        });
        boxes.reduce(|(low, high), (l, h)| ([0, 1, 2].map(|a| low[a].min(l[a])), [0, 1, 2].map(|a| high[a].max(h[a]))))
    }

    /// The middle of everything on a grid, in microbricks, the view's unit:
    /// on the grid, and in the world. A grid is turned and levelled about
    /// it. `None` for a grid with nothing on it.
    pub fn grid_middle(&self, grid: &Grid) -> Option<([f32; 3], [f32; 3])> {
        let (low, high) = self.grid_bounds(grid.id)?;
        let middle = std::array::from_fn(|a| (microbricks(low[a]) + microbricks(high[a])) / 2.0);
        Some((middle, grid.in_world(middle)))
    }

    /// The lowest point in the world of everything on a grid: what rests on
    /// the ground.
    pub fn grid_foot(&self, grid: &Grid) -> Option<f32> {
        let (low, high) = self.grid_bounds(grid.id)?;
        let corner = |c: usize| -> [f32; 3] {
            std::array::from_fn(|a| microbricks(if c >> a & 1 == 1 { high[a] } else { low[a] }))
        };
        Some((0..8).map(|c| grid.in_world(corner(c))[2]).fold(f32::INFINITY, f32::min))
    }

    /// A document of one form on a level grid at the origin, unpainted.
    pub fn of(form: Form) -> Document {
        let mut document = Document::default();
        let grid = document.add_grid([0.0; 3], UPRIGHT);
        document.add(form, grid, [0; 3], UNPAINTED);
        document
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brick::shape::quarter;
    use crate::form::{Cube, Form};
    use crate::solid::merge::digest;

    fn cube(width: i64, depth: i64, height: i64) -> Form {
        Form::Cube(Cube { width, depth, height, ..Default::default() })
    }

    const QUARTER_Z: Turn = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];

    /// A block made from a plane in the frame of a form's bricks takes
    /// the side of the plane asked for, however the form is turned and
    /// flipped: no brick is left whose middle is past the plane on that
    /// side, and some are left on the other.
    #[test]
    fn a_block_takes_the_side_of_its_plane_however_the_form_stands() {
        for key in ["pyramid", "spline"] {
            for (quarter, flip) in [(UNTURNED, 0), (5, 0), (9, 0b001), (14, 0b100), (22, 0b011)] {
                let mut placed = Document::of(Form::new(key).unwrap()).forms()[0];
                (placed.quarter, placed.flip) = (quarter, flip);
                let (low, high, _) = placed.cutting();
                let in_cells = |v: [i32; 3]| v.map(|v| v * CELLS);
                assert_eq!((in_cells(low), in_cells(high)), placed.bounds(), "{key}: uncut, the box is the form's");
                // A side one microbrick thick has no plane inside it.
                for axis in (0..3).filter(|a| high[*a] - low[*a] > 1) {
                    for high_side in [false, true] {
                        let plane = (low[axis] + high[axis]) as f64 / 2.0;
                        let mut planes = [None; 3];
                        planes[axis] = Some((plane, high_side));
                        let mut cut = placed;
                        cut.form = placed.form.with_cut(placed.block(planes)).unwrap();
                        cut.form.settle();
                        let bricks = cut.bricks();
                        // The middle in microbricks, as the plane is: the
                        // bricks are in cells.
                        let middle = |b: &Brick| (b.min[axis] + b.max()[axis]) as f64 / f64::from(2 * CELLS);
                        let past = |b: &&Brick| match high_side {
                            true => middle(b) > plane + 0.5,
                            false => middle(b) < plane - 0.5,
                        };
                        let what = format!("{key} {quarter} {flip:03b} along {axis}, {high_side}");
                        assert!(!bricks.is_empty() && bricks.iter().find(past).is_none(), "{what}");
                        let ends = |b: &Brick| (b.min, b.max());
                        let (mut low, mut high) = ends(&bricks[0]);
                        for (min, max) in bricks.iter().map(ends) {
                            low = std::array::from_fn(|a| low[a].min(min[a]));
                            high = std::array::from_fn(|a| high[a].max(max[a]));
                        }
                        // Within the box, which a cut form's outlines may
                        // reach past its bricks: flipped, it is flipped too.
                        let (box_low, box_high) = cut.bounds();
                        let within = (0..3).all(|a| box_low[a] <= low[a] && high[a] <= box_high[a]);
                        assert!(within, "{what}: {:?} in {:?}", (low, high), cut.bounds());
                    }
                }
            }
        }
    }

    #[test]
    fn forms_keep_their_ids_and_an_empty_grid_goes() {
        let mut document = Document::default();
        let (a, b) = (document.add_grid([0.0; 3], UPRIGHT), document.add_grid([50.0, 0.0, 0.0], UPRIGHT));
        let first = document.add(cube(2, 2, 2), a, [0; 3], UNPAINTED).unwrap();
        let second = document.add(cube(2, 2, 2), a, [9, 0, 0], UNPAINTED).unwrap();
        let third = document.add(cube(2, 2, 2), b, [0; 3], UNPAINTED).unwrap();
        assert!(document.add(cube(2, 2, 2), 99, [0; 3], UNPAINTED).is_none(), "no such grid");
        assert!(document.remove(second) && !document.remove(second));
        let new = document.add(cube(2, 2, 2), a, [0; 3], UNPAINTED).unwrap();
        assert!(![first, second, third].contains(&new), "an id is never given twice");
        assert!(document.remove(third));
        assert!(document.grid(b).is_none(), "a grid with nothing on it is gone");
        assert!(document.grid(a).is_some());
    }

    #[test]
    fn a_change_is_settled_and_held_to_what_a_form_may_be() {
        // A pointed arch, which cannot be lower than half its span.
        let mut document = Document::of(Form::new("arch").unwrap());
        let id = document.forms()[0].id;
        document
            .change(id, |placed| {
                placed.at = [i32::MAX, 5, i32::MIN];
                placed.id = 77;
                placed.grid = 12345;
                placed.quarter = 200;
                if let Form::Arch(arch) = &mut placed.form {
                    (arch.kind, arch.rise) = (1, 3);
                }
            })
            .unwrap();
        let placed = document.get(id).expect("a change cannot give a form another id");
        assert_eq!(placed.at, [REACH, 5, -REACH]);
        assert_eq!(placed.grid, 0, "nor put it on a grid that is not there");
        assert!(placed.quarter < 24);
        let Form::Arch(arch) = placed.form else { panic!("an arch") };
        assert_eq!(arch.rise, 20, "too low to be pointed: raised");
        assert!(document.change(999, |_| ()).is_none());
    }

    /// A shape a form cannot be built in is passed over: a spline set to
    /// come back close beside itself keeps the shape it had, and one set
    /// to a shape it can be built in takes it.
    #[test]
    fn a_shape_that_cannot_be_built_is_passed_over() {
        let mut document = Document::of(Form::new("spline").unwrap());
        let (id, was) = (document.forms()[0].id, document.forms()[0].form);
        let out = [[-60, 0], [-40, 20], [-20, 0], [10, -10], [40, -20], [70, -30], [100, -40]];
        let near = [[71, -27], [41, -17], [11, -7], [-10, 20], [10, 40], [40, 45], [70, 40]];
        let through = |points: Vec<[i64; 2]>| {
            move |placed: &mut Placed| {
                let place = |key: String| placed.form.index(&key).expect("a spline's setting");
                let count = place("points".into());
                let each = points.iter().enumerate().flat_map(|(at, [x, y])| {
                    [(place(format!("x_{}", at + 1)), *x), (place(format!("y_{}", at + 1)), *y)]
                });
                let set: Vec<(usize, i64)> = each.collect();
                placed.form.set(count, points.len() as i64);
                set.into_iter().for_each(|(setting, value)| placed.form.set(setting, value));
            }
        };
        document.change(id, through(out.into_iter().chain(near).collect()));
        assert_eq!(document.forms()[0].form, was);
        document.change(id, through(out.to_vec()));
        assert_ne!(document.forms()[0].form, was);
    }

    #[test]
    fn a_grid_goes_anywhere_and_is_level_only_upright_on_the_worlds_cells() {
        let mut document = Document::of(cube(2, 2, 2));
        document.change_grid(0, |grid| grid.at = [1.4, -2.6, 7.2]);
        let grid = *document.grid(0).unwrap();
        assert_eq!(grid.at, [1.4, -2.6, 7.2], "a grid goes where it is put");
        assert!(!grid.is_level(), "off the world's lattice, a grid is its own");
        assert_eq!(kept(grid.turn, grid.at), [1.5, -2.5, 7.0], "dragged, it keeps to the nearest cell");
        document.change_grid(0, |grid| grid.at = [1.0, -3.5, 8.5]);
        assert!(document.grid(0).unwrap().is_level(), "half a microbrick over is a cell");
        document.change_grid(0, |grid| (grid.turn, grid.at) = ([0.0, 0.0, 3.0, 3.0], [1.4, -2.6, 7.5]));
        let grid = *document.grid(0).unwrap();
        assert!((grid.turn[2] - QUARTER_Z[2]).abs() < 1e-6, "made of length one");
        assert_eq!(grid.at, [1.4, -2.6, 7.5], "a turned grid is free");
        for bad in [[0.0; 4], [f32::NAN, 0.0, 0.0, 1.0], [f32::INFINITY; 4]] {
            document.change_grid(0, |grid| grid.turn = bad);
            assert_eq!(document.grid(0).unwrap().turn, UPRIGHT, "{bad:?} is no turn");
        }
        assert_eq!(document.grid(0).unwrap().at, [1.4, -2.6, 7.5], "where it was put");
        assert!(!document.change_grid(9, |_| ()));
    }

    #[test]
    fn level_grids_are_the_worlds_bricks_and_turned_grids_keep_theirs() {
        let mut document = Document::default();
        let (level, turned) = (document.add_grid([10.0, 20.0, 30.0], UPRIGHT), document.add_grid([0.0; 3], UPRIGHT));
        document.add(cube(2, 2, 2), level, [5, 0, 0], [1, 2, 3, 255]);
        document.add(cube(2, 2, 2), turned, [0, 7, 0], [4, 5, 6, 255]);
        document.change_grid(turned, |grid| grid.turn = QUARTER_Z);
        let world = document.bricks();
        assert_eq!(world.len(), 1);
        // The cube's brick is from -2 to 2 cells across, and the grid is at
        // 20, 40 and 60 cells.
        assert_eq!((world[0].min, world[0].colour), ([23, 38, 60], [1, 2, 3, 255]));
        document.change_grid(level, |grid| grid.at = [10.5, 20.0, -0.5]);
        assert_eq!(document.bricks()[0].min, [24, 38, -1], "a grid half a microbrick over is a cell over");
        let own = document.grid_bricks(turned);
        assert_eq!(own[0].min, [-2, 5, 0], "on its grid, not in the world");
        // The turned grid's lowest point is still the ground: it turned
        // about the upright.
        let grid = *document.grid(turned).unwrap();
        assert!(document.grid_foot(&grid).unwrap().abs() < 1e-4);
        assert_eq!(document.grid_bounds(turned), Some(([-2, 5, 0], [2, 9, 4])));
    }

    #[test]
    fn a_quarter_turn_turns_the_forms_bricks_box_and_handles_together() {
        // A bar 6 microbricks long along x, on the ground: 12 cells.
        let mut document = Document::of(cube(6, 2, 1));
        let before = document.forms()[0];
        assert_eq!(before.bounds(), ([-6, -2, 0], [6, 2, 2]));
        document.change(0, |placed| placed.quarter = quarter(2));
        let after = document.forms()[0];
        // About z, x goes to y: the bar now lies along y.
        assert_eq!(after.bounds(), ([-2, -6, 0], [2, 6, 2]));
        let bricks = after.bricks();
        let low: [i32; 3] = std::array::from_fn(|a| bricks.iter().map(|b| b.min[a]).min().unwrap());
        let high: [i32; 3] = std::array::from_fn(|a| bricks.iter().map(|b| b.max()[a]).max().unwrap());
        assert_eq!((low, high), after.bounds(), "the box is the bricks' box");
        // The handle that was on the high x side is on the high y side.
        let width = |handles: Vec<Handle>| handles.into_iter().find(|h| h.setting == 0 && h.high).unwrap();
        assert_eq!((width(before.handles()).axis, width(after.handles()).axis), (0, 1));
        // Four quarter turns are none.
        let mut turned = after;
        for _ in 0..3 {
            turned.quarter = crate::brick::shape::compose(turned.quarter, quarter(2));
        }
        assert_eq!(digest(&turned.bricks()), digest(&before.bricks()));
    }

    #[test]
    fn a_full_document_takes_no_more() {
        let mut document = Document::default();
        let grid = document.add_grid([0.0; 3], UPRIGHT);
        let cube = Form::new("cube").unwrap();
        for _ in 0..MOST_FORMS {
            assert!(document.add(cube, grid, [0; 3], UNPAINTED).is_some());
        }
        assert!(document.add(cube, grid, [0; 3], UNPAINTED).is_none());
    }

    #[test]
    fn a_form_flipped_is_its_mirror_image() {
        use crate::form::Arch;
        // A low arch, facing y: its span along x, its rise along z.
        let arch = Form::Arch(Arch { rise: 14, ..Arch::default() });
        let mut document = Document::of(arch);
        let plain = document.forms()[0];
        let cells = |placed: &Placed| crate::solid::merge::digest(&placed.bricks());
        // The image of a brick list in the plane across `axis` where the
        // coordinate is half of `twice`.
        let image = |bricks: Vec<Brick>, axis: usize, twice: i32| -> Vec<Brick> {
            bricks.into_iter().map(|brick| brick.across(axis, twice)).collect()
        };
        let (low, high) = plain.bounds();
        // Flipped along z, it stands on its crown, in the same box.
        document.change(0, |placed| placed.flip = 0b100);
        let flipped = document.forms()[0];
        assert_eq!(flipped.bounds(), plain.bounds());
        assert_eq!(cells(&flipped), crate::solid::merge::digest(&image(plain.bricks(), 2, low[2] + high[2])));
        assert_ne!(cells(&flipped), cells(&plain));
        // Along x it is its own mirror image already, so nothing changes.
        let mut same = Document::of(arch);
        same.change(0, |placed| placed.flip = 0b001);
        assert_eq!(cells(&same.forms()[0]), cells(&plain));
        // Bits past the three axes are dropped.
        document.change(0, |placed| placed.flip = 0xff);
        assert_eq!(document.forms()[0].flip, 0b111);
    }
}
