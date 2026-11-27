//! A document: the forms of a build and the grids they stand on.
//!
//! The game keeps bricks on grids. The world has one, and any other grid can
//! stand at any angle and any place, and pass through the others. Bricks on
//! one grid are held to its lattice and to quarter turns; the grid itself is
//! free. The document follows the game:
//!
//! - every form is on a numbered **grid**;
//! - a grid has a place and a turn. A grid that is not turned is **level**:
//!   it is the world's own grid, so its place is in whole microbricks. A
//!   turned grid can stand anywhere;
//! - a form has a place **within its grid**, in whole microbricks, and one
//!   of the 24 quarter-turn orientations.
//!
//! The document is plain data and small. Undo keeps whole copies of it, and
//! a save is this and nothing more: bricks are never saved, since they are a
//! pure function of it.

use crate::form::{Form, Handle, UNPAINTED};
use crate::knife::{self, Trim, UNCUT};
use crate::shape::{ORIENTATIONS, UPRIGHT as UNTURNED};
use crate::solid::{Frame, Part, Solid};
use crate::Brick;

/// The most forms a document may hold. A document can come from a file or
/// from MCP, so its size is bounded.
pub const MOST_FORMS: usize = 10_000;

/// How far from the origin a form or a grid may be placed, in microbricks,
/// along each axis. Far inside what a brick's place can hold.
pub const REACH: i32 = 1 << 24;

/// A turn in space, as a unit quaternion: x, y, z, w.
pub type Turn = [f32; 4];

/// No turn at all.
pub const UPRIGHT: Turn = [0.0, 0.0, 0.0, 1.0];

/// A vector turned by `turn`.
/// https://en.wikipedia.org/wiki/Quaternions_and_spatial_rotation#Using_quaternions_as_rotations
pub fn turned(turn: Turn, v: [f32; 3]) -> [f32; 3] {
    let (q, w) = ([turn[0], turn[1], turn[2]], turn[3]);
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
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
    /// Where the grid's origin stands in the world, in microbricks. Whole
    /// numbers while the grid is level.
    pub at: [f32; 3],
    pub turn: Turn,
}

impl Grid {
    /// Whether the grid is the world's own: not turned.
    pub fn is_level(&self) -> bool {
        self.turn == UPRIGHT
    }

    /// A point of the grid, in the world.
    pub fn in_world(&self, local: [f32; 3]) -> [f32; 3] {
        let v = turned(self.turn, local);
        [v[0] + self.at[0], v[1] + self.at[1], v[2] + self.at[2]]
    }

    /// Holds the grid to what a grid may be: a sound turn, within reach,
    /// and on whole microbricks while it is level.
    fn settle(&mut self) {
        self.turn = sound(self.turn);
        let level = self.is_level();
        self.at = self.at.map(|v| {
            let v = if v.is_finite() { v.clamp(-(REACH as f32), REACH as f32) } else { 0.0 };
            if level {
                v.round()
            } else {
                v
            }
        });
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
    /// Where the form's origin stands on its grid, in microbricks.
    pub at: [i32; 3],
    /// How the form is turned on its grid: one of the game's 24
    /// orientations, which are the quarter turns.
    pub quarter: u8,
    /// The axes the form is flipped along: bit 0 for its own x, 1 for y,
    /// 2 for z. Flipped, it is its mirror image about the middle of its
    /// box: an arch stands on its crown.
    pub flip: u8,
    /// The axes the form is made its own mirror image along, as bits like
    /// `flip`'s: its low side is kept and its high side is the low side's
    /// image.
    pub mirror: u8,
    /// What the knife has cut off the form, along its own axes (see
    /// [`crate::knife`]): as it is before the form is flipped, so that a
    /// cut is flipped and turned with the form.
    pub trim: Trim,
    pub colour: [u8; 4],
    /// The game's material for its bricks (see [`Brick::material`]).
    pub material: u8,
}

impl Placed {
    /// The form's bricks about its own origin, turned by its quarter turns
    /// but not yet moved to `at`. The renderer moves a form by a matrix, so
    /// moving one builds nothing.
    pub fn bricks(&self) -> Vec<Brick> {
        let bricks = self.cut().0;
        if self.quarter == UNTURNED {
            return bricks;
        }
        bricks.iter().map(|brick| brick.turned(self.quarter)).collect()
    }

    /// The form's bricks with what the knife has cut off left out, not yet
    /// turned, and its trim as the knife could make it.
    fn cut(&self) -> (Vec<Brick>, Trim) {
        let bricks = self.built(&self.solid());
        if self.trim == UNCUT {
            return (bricks, UNCUT);
        }
        // The bricks are mirrored and flipped by now, and the cuts with
        // them: a flipped axis has its sides changed over, and a mirrored
        // one has its low side's cut on both.
        let folded = |trim: Trim, back: bool| -> Trim {
            std::array::from_fn(|axis| {
                let [low, high] = trim[axis];
                match (self.mirror >> axis & 1 == 1, self.flip >> axis & 1 == 1) {
                    (true, _) if back => [low, 0],
                    (true, _) => [low, low],
                    (false, true) => [high, low],
                    (false, false) => [low, high],
                }
            })
        };
        let (bricks, made) = knife::cut(bricks, folded(self.trim, false));
        (bricks, folded(made, true))
    }

    /// The form's trim with `by` microbricks cut off one side of its box:
    /// the side at an end of an axis of its grid, as the form stands
    /// turned. Nothing cut off that side is its cut taken away.
    pub fn cut_from(&self, axis: usize, high: bool, by: i32) -> Trim {
        let mut trim = self.trim;
        let sides = (0..3).flat_map(|own| [(own, false), (own, true)]);
        for (own, end) in sides.filter(|&(own, end)| self.side(own, end) == (axis, high)) {
            // A mirrored axis has only its low side to cut: its high side
            // is the low side's image.
            let end = end && self.mirror >> own & 1 == 0;
            trim[own][end as usize] = by.max(0);
        }
        trim
    }

    /// The form with nothing cut off it.
    pub fn uncut(&self) -> Placed {
        Placed { trim: UNCUT, ..*self }
    }

    /// A solid's bricks, of the form's material.
    fn built(&self, solid: &Solid) -> Vec<Brick> {
        let mut bricks = crate::solid::build(solid);
        bricks.iter_mut().for_each(|brick| brick.material = self.material);
        bricks
    }

    /// The form's parts that stand on grids of their own: each one's frame
    /// in the form's, as the form is turned, and its bricks in that frame.
    pub fn parts(&self) -> Vec<(Frame, Vec<Brick>)> {
        let built = |part: Part| (part.frame.turned(self.quarter), self.built(&part.solid));
        self.solid().parts.into_iter().map(built).collect()
    }

    /// The form's solid, mirrored and flipped as the form is.
    fn solid(&self) -> Solid {
        let mut solid = self.form.solid_for(self.colour, &self.trim);
        // Mirrored and flipped about the middle of the form's box, which
        // neither moves: so the box, and the form's place, stay as they are.
        let (low, high) = solid.bounds();
        for (bits, both) in [(self.mirror, true), (self.flip, false)] {
            for axis in (0..3).filter(|axis| bits >> axis & 1 == 1) {
                solid = crate::solid::across(solid, axis, low[axis] + high[axis], both);
            }
        }
        solid
    }

    /// Whether the form can be made its own mirror image along one of its
    /// own axes (see [`crate::solid::Solid::mirrors`]).
    pub fn mirrors(&self, axis: usize) -> bool {
        let (low, high) = self.form.bounds();
        self.form.solid(self.colour).mirrors(axis, low[axis] + high[axis])
    }

    /// The box round the form about its own origin, as it is cut and
    /// turned: its low and high corners.
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let (mut low, mut high) = self.uncut().form.bounds();
        let turn = ORIENTATIONS[self.quarter as usize % 24];
        let ends: [(i32, i32); 3] = std::array::from_fn(|i| turn.stretch(i, low, high));
        (low, high) = (ends.map(|(low, _)| low), ends.map(|(_, high)| high));
        // Each cut is in from the side of the box its own side has gone to.
        for (own, end) in (0..3).flat_map(|own| [(own, false), (own, true)]) {
            let (axis, at_high) = self.side(own, end);
            let off = self.trim[own][(end && self.mirror >> own & 1 == 0) as usize];
            match at_high {
                true => high[axis] -= off,
                false => low[axis] += off,
            }
        }
        (low, high)
    }

    /// Where a side of the form's own box is once the form is flipped and
    /// turned: the axis of its grid, and whether the high end of it.
    fn side(&self, own: usize, high: bool) -> (usize, bool) {
        let turn = ORIENTATIONS[self.quarter as usize % 24];
        let axis =
            (0..3).find(|&i| turn.axis[i] as usize == own).expect("every axis goes somewhere");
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
            Handle { axis, high, aside, ..handle }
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
        self.forms.push(Placed {
            id,
            grid,
            form,
            at,
            quarter: UNTURNED,
            flip: 0,
            mirror: 0,
            trim: UNCUT,
            colour,
            material: 0,
        });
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
    /// may be and settles it. `None` if there is no such form.
    pub fn change(&mut self, id: u32, change: impl FnOnce(&mut Placed)) -> Option<()> {
        let grids = &self.grids;
        let placed = self.forms.iter_mut().find(|placed| placed.id == id)?;
        let grid = placed.grid;
        change(placed);
        placed.id = id;
        placed.at = placed.at.map(|v| v.clamp(-REACH, REACH));
        placed.quarter %= 24;
        (placed.flip, placed.mirror) = (placed.flip & 7, placed.mirror & 7);
        // A form cannot be put on a grid that is not there.
        if !grids.iter().any(|g| g.id == placed.grid) {
            placed.grid = grid;
        }
        placed.form.settle();
        // The cuts kept are those that can be made in the form as it is now.
        placed.trim = placed.cut().1;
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
            let at = grid.at.map(|v| v as i32);
            out.extend(self.grid_bricks(grid.id).into_iter().map(|brick| Brick {
                min: std::array::from_fn(|a| brick.min[a] + at[a]),
                ..brick
            }));
        }
        out
    }

    /// The bricks of every form on a grid, each where it stands on it.
    pub fn grid_bricks(&self, grid: u32) -> Vec<Brick> {
        let mut out = Vec::new();
        for placed in self.on_grid(grid) {
            out.extend(placed.bricks().into_iter().map(|brick| Brick {
                min: std::array::from_fn(|a| brick.min[a] + placed.at[a]),
                ..brick
            }));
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
        boxes.reduce(|(low, high), (l, h)| {
            ([0, 1, 2].map(|a| low[a].min(l[a])), [0, 1, 2].map(|a| high[a].max(h[a])))
        })
    }

    /// The lowest point in the world of everything on a grid: what rests on
    /// the ground.
    pub fn grid_foot(&self, grid: &Grid) -> Option<f32> {
        let (low, high) = self.grid_bounds(grid.id)?;
        let corner = |c: usize| -> [f32; 3] {
            std::array::from_fn(|a| if c >> a & 1 == 1 { high[a] as f32 } else { low[a] as f32 })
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
    use crate::form::{Cube, Form};
    use crate::merge::digest;
    use crate::shape::quarter;

    fn cube(width: i64, depth: i64, height: i64) -> Form {
        Form::Cube(Cube { width, depth, height })
    }

    const QUARTER_Z: Turn =
        [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];

    fn volume(bricks: &[Brick]) -> i64 {
        bricks.iter().map(Brick::volume6).sum()
    }

    /// A sphere with its upper half cut off is a dome: half the sphere,
    /// from the ground to its middle. The cut is the form's own, so it is
    /// flipped and turned with the form, and taking it away gives the
    /// whole sphere back.
    #[test]
    fn a_cut_hides_a_part_of_a_form_and_goes_where_the_form_goes() {
        let mut document = Document::of(Form::new("sphere").unwrap());
        let whole = document.forms()[0];
        let half = whole.cut_from(2, true, 16);
        document.change(0, |placed| placed.trim = half);
        let dome = document.forms()[0];
        assert_eq!(dome.trim, [[0, 0], [0, 0], [0, 16]], "cut where asked");
        assert_eq!(volume(&dome.bricks()) * 2, volume(&whole.bricks()));
        assert_eq!(dome.bounds(), ([-16, -16, 0], [16, 16, 16]));
        // Flipped, it is a bowl: the same half, the other way up.
        document.change(0, |placed| placed.flip = 0b100);
        let bowl = document.forms()[0];
        assert_eq!(bowl.bounds(), ([-16, -16, 16], [16, 16, 32]));
        assert_eq!(volume(&bowl.bricks()), volume(&dome.bricks()));
        // Turned a quarter about x, its flat face is at a side.
        document.change(0, |placed| (placed.flip, placed.quarter) = (0, quarter(0)));
        let turned = document.forms()[0];
        let (low, high) = turned.bounds();
        assert_eq!([0, 1, 2].map(|a| high[a] - low[a]).iter().filter(|s| **s == 16).count(), 1);
        let bricks = turned.bricks();
        let reach = |axis: usize| {
            let ends = bricks.iter().map(|b| (b.min[axis], b.max()[axis]));
            ends.fold((i32::MAX, i32::MIN), |(low, high), (a, b)| (low.min(a), high.max(b)))
        };
        assert_eq!(
            [0, 1, 2].map(reach),
            [0, 1, 2].map(|a| (low[a], high[a])),
            "the box is the bricks'"
        );
        // A cut asked of a side as the form stands is that side's.
        assert_eq!(turned.cut_from(2, true, 0), turned.trim, "its top is not the cut side now");
        document.change(0, |placed| placed.trim = UNCUT);
        assert_eq!(volume(&document.forms()[0].bricks()), volume(&whole.bricks()));
    }

    /// A form of sloped bricks is cut at the nearest plane that goes
    /// through none of them the wrong way, and the cut kept is that one:
    /// asking for it again changes nothing. Something is always left.
    #[test]
    fn a_cut_that_cannot_be_made_is_made_at_the_nearest_that_can() {
        for key in Form::KEYS {
            let mut document = Document::of(Form::new(key).unwrap());
            let whole = document.forms()[0];
            for trim in [[[5, 0], [0, 0], [0, 0]], [[0, 0], [0, 2], [0, 7]], [[900, 900]; 3]] {
                document.change(0, |placed| placed.trim = trim);
                let made = document.forms()[0];
                document.change(0, |placed| placed.trim = made.trim);
                assert_eq!(document.forms()[0], made, "{key}: the cut kept is the cut made");
                let (low, high) = made.bounds();
                assert!((0..3).all(|a| high[a] > low[a]), "{key}: something is left");
                assert!(volume(&made.bricks()) <= volume(&whole.bricks()));
            }
        }
        // A cube is cut exactly where asked.
        let mut document = Document::of(cube(10, 10, 10));
        document.change(0, |placed| placed.trim = [[3, 2], [0, 0], [0, 4]]);
        assert_eq!(volume(&document.forms()[0].bricks()), 6 * 5 * 10 * 6);
    }

    #[test]
    fn forms_keep_their_ids_and_an_empty_grid_goes() {
        let mut document = Document::default();
        let (a, b) =
            (document.add_grid([0.0; 3], UPRIGHT), document.add_grid([50.0, 0.0, 0.0], UPRIGHT));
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

    #[test]
    fn a_level_grid_stands_on_whole_microbricks_and_a_turned_one_anywhere() {
        let mut document = Document::of(cube(2, 2, 2));
        document.change_grid(0, |grid| grid.at = [1.4, -2.6, 7.5]);
        assert_eq!(document.grid(0).unwrap().at, [1.0, -3.0, 8.0]);
        document
            .change_grid(0, |grid| (grid.turn, grid.at) = ([0.0, 0.0, 3.0, 3.0], [1.4, -2.6, 7.5]));
        let grid = *document.grid(0).unwrap();
        assert!((grid.turn[2] - QUARTER_Z[2]).abs() < 1e-6, "made of length one");
        assert_eq!(grid.at, [1.4, -2.6, 7.5], "a turned grid is free");
        for bad in [[0.0; 4], [f32::NAN, 0.0, 0.0, 1.0], [f32::INFINITY; 4]] {
            document.change_grid(0, |grid| grid.turn = bad);
            assert!(document.grid(0).unwrap().is_level(), "{bad:?}");
        }
        assert_eq!(
            document.grid(0).unwrap().at,
            [1.0, -3.0, 8.0],
            "level again, on the lattice again"
        );
        assert!(!document.change_grid(9, |_| ()));
    }

    #[test]
    fn level_grids_are_the_worlds_bricks_and_turned_grids_keep_theirs() {
        let mut document = Document::default();
        let (level, turned) =
            (document.add_grid([10.0, 20.0, 30.0], UPRIGHT), document.add_grid([0.0; 3], UPRIGHT));
        document.add(cube(2, 2, 2), level, [5, 0, 0], [1, 2, 3, 255]);
        document.add(cube(2, 2, 2), turned, [0, 7, 0], [4, 5, 6, 255]);
        document.change_grid(turned, |grid| grid.turn = QUARTER_Z);
        let world = document.bricks();
        assert_eq!(world.len(), 1);
        assert_eq!((world[0].min, world[0].colour), ([14, 19, 30], [1, 2, 3, 255]));
        let own = document.grid_bricks(turned);
        assert_eq!(own[0].min, [-1, 6, 0], "on its grid, not in the world");
        // The turned grid's lowest point is still the ground: it turned
        // about the upright.
        let grid = *document.grid(turned).unwrap();
        assert!(document.grid_foot(&grid).unwrap().abs() < 1e-4);
        assert_eq!(document.grid_bounds(turned), Some(([-1, 6, 0], [1, 8, 2])));
    }

    #[test]
    fn a_quarter_turn_turns_the_forms_bricks_box_and_handles_together() {
        // A bar 6 long along x, on the ground.
        let mut document = Document::of(cube(6, 2, 1));
        let before = document.forms()[0];
        assert_eq!(before.bounds(), ([-3, -1, 0], [3, 1, 1]));
        document.change(0, |placed| placed.quarter = quarter(2));
        let after = document.forms()[0];
        // About z, x goes to y: the bar now lies along y.
        assert_eq!(after.bounds(), ([-1, -3, 0], [1, 3, 1]));
        let bricks = after.bricks();
        let low: [i32; 3] = std::array::from_fn(|a| bricks.iter().map(|b| b.min[a]).min().unwrap());
        let high: [i32; 3] =
            std::array::from_fn(|a| bricks.iter().map(|b| b.max()[a]).max().unwrap());
        assert_eq!((low, high), after.bounds(), "the box is the bricks' box");
        // The handle that was on the high x side is on the high y side.
        let width =
            |handles: Vec<Handle>| handles.into_iter().find(|h| h.setting == 0 && h.high).unwrap();
        assert_eq!((width(before.handles()).axis, width(after.handles()).axis), (0, 1));
        // Four quarter turns are none.
        let mut turned = after;
        for _ in 0..3 {
            turned.quarter = crate::shape::compose(turned.quarter, quarter(2));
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
    fn a_form_flipped_is_its_mirror_image_and_mirrored_is_its_own() {
        use crate::form::Arch;
        // A low arch, facing y: its span along x, its rise along z.
        let arch = Form::Arch(Arch { rise: 14, ..Arch::default() });
        let mut document = Document::of(arch);
        let plain = document.forms()[0];
        let cells = |placed: &Placed| crate::merge::digest(&placed.bricks());
        // The image of a brick list in the plane across `axis` where the
        // coordinate is half of `twice`.
        let image = |bricks: Vec<Brick>, axis: usize, twice: i32| -> Vec<Brick> {
            let across = |brick: Brick| {
                let mut min = brick.min;
                min[axis] = twice - brick.min[axis] - brick.ext[axis] as i32;
                let shape = (0..8u8)
                    .filter(|c| brick.shape >> c & 1 == 1)
                    .fold(0, |mask, c| mask | 1 << (c ^ 1 << axis));
                Brick { min, shape, ..brick }
            };
            bricks.into_iter().map(across).collect()
        };
        let (low, high) = plain.bounds();
        // Flipped along z, it stands on its crown, in the same box.
        document.change(0, |placed| placed.flip = 0b100);
        let flipped = document.forms()[0];
        assert_eq!(flipped.bounds(), plain.bounds());
        assert_eq!(
            cells(&flipped),
            crate::merge::digest(&image(plain.bricks(), 2, low[2] + high[2]))
        );
        assert_ne!(cells(&flipped), cells(&plain));
        // Along x it is its own mirror image already, so nothing changes,
        // flipped or mirrored.
        for fold in
            [|placed: &mut Placed| placed.flip = 0b001, |placed: &mut Placed| placed.mirror = 0b001]
        {
            let mut same = Document::of(arch);
            same.change(0, fold);
            assert_eq!(cells(&same.forms()[0]), cells(&plain));
        }
        // Mirrored along z, its lower half is kept and its upper half is
        // that half's image: it is then its own mirror image along z.
        document.change(0, |placed| (placed.flip, placed.mirror) = (0, 0b100));
        let mirrored = document.forms()[0];
        let twice = low[2] + high[2];
        assert_eq!(cells(&mirrored), crate::merge::digest(&image(mirrored.bricks(), 2, twice)));
        let lower = |bricks: Vec<Brick>| -> Vec<Brick> {
            bricks.into_iter().filter(|b| 2 * (b.min[2] + b.ext[2] as i32) <= twice).collect()
        };
        assert!(!lower(mirrored.bricks()).is_empty());
        // Bits past the three axes are dropped.
        document.change(0, |placed| placed.flip = 0xff);
        assert_eq!(document.forms()[0].flip, 0b111);
    }
}
