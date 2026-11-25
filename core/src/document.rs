//! A document: the forms of a build, each with its place and colour.
//!
//! It is plain data and small, a few dozen bytes a form. Undo keeps whole
//! copies of it, and a save is this and nothing more: bricks are never
//! saved, since they are a pure function of it.

use crate::form::{Form, Note, UNPAINTED};
use crate::Brick;

/// The most forms a document may hold. A document can come from a file or
/// from MCP, so its size is bounded.
pub const MOST_FORMS: usize = 10_000;

/// How far from the origin a form may be placed, in microbricks, along each
/// axis. Far inside what a brick's place can hold.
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
/// turn at all (zero, or not numbers).
pub fn sound(turn: Turn) -> Turn {
    let length = turn.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length.is_finite() && length > 1e-6 {
        turn.map(|c| c / length)
    } else {
        UPRIGHT
    }
}

/// A form in a document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// A number that stays the form's own while the document lives, however
    /// forms before it come and go.
    pub id: u32,
    pub form: Form,
    /// Where the form's origin stands, in microbricks.
    pub at: [i32; 3],
    /// How the form is turned about its origin. A turned form stands on a
    /// grid of its own, since its bricks no longer lie along the world's.
    pub turn: Turn,
    pub colour: [u8; 4],
}

impl Placed {
    /// The form's bricks about its own origin: not yet moved to `at`. The
    /// renderer moves a form by a matrix, so moving one builds nothing.
    pub fn bricks(&self) -> Vec<Brick> {
        self.form.bricks(self.colour)
    }

    pub fn is_turned(&self) -> bool {
        self.turn != UPRIGHT
    }

    /// A point of the form's own frame, in the world.
    pub fn in_world(&self, local: [f32; 3]) -> [f32; 3] {
        let v = turned(self.turn, local);
        [v[0] + self.at[0] as f32, v[1] + self.at[1] as f32, v[2] + self.at[2] as f32]
    }

    /// The lowest point of the form's box, in the world: what rests on the
    /// ground.
    pub fn foot(&self) -> f32 {
        let (low, high) = self.form.bounds();
        let corner = |c: usize| -> [f32; 3] {
            std::array::from_fn(|a| if c >> a & 1 == 1 { high[a] as f32 } else { low[a] as f32 })
        };
        (0..8).map(|c| self.in_world(corner(c))[2]).fold(f32::INFINITY, f32::min)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    forms: Vec<Placed>,
    /// The id the next form added is given.
    next: u32,
}

impl Document {
    pub fn forms(&self) -> &[Placed] {
        &self.forms
    }

    pub fn get(&self, id: u32) -> Option<&Placed> {
        self.forms.iter().find(|placed| placed.id == id)
    }

    /// Adds a form, settled to what it can build. Returns its id and what
    /// settling changed, or `None` if the document is full.
    pub fn add(
        &mut self,
        mut form: Form,
        at: [i32; 3],
        colour: [u8; 4],
    ) -> Option<(u32, Vec<Note>)> {
        if self.forms.len() >= MOST_FORMS {
            return None;
        }
        let notes = form.settle();
        let id = self.next;
        self.next += 1;
        let at = at.map(|v| v.clamp(-REACH, REACH));
        self.forms.push(Placed { id, form, at, turn: UPRIGHT, colour });
        Some((id, notes))
    }

    pub fn remove(&mut self, id: u32) -> bool {
        let before = self.forms.len();
        self.forms.retain(|placed| placed.id != id);
        self.forms.len() != before
    }

    /// Changes the form `id` with `change`, then holds its place within
    /// reach and settles its form. Returns what settling changed, or `None`
    /// if there is no such form.
    pub fn change(&mut self, id: u32, change: impl FnOnce(&mut Placed)) -> Option<Vec<Note>> {
        let placed = self.forms.iter_mut().find(|placed| placed.id == id)?;
        change(placed);
        placed.id = id;
        placed.at = placed.at.map(|v| v.clamp(-REACH, REACH));
        placed.turn = sound(placed.turn);
        Some(placed.form.settle())
    }

    /// Every brick of the forms that are not turned, each moved to its
    /// form's place: the bricks of the world's own grid. A turned form's
    /// bricks stay with the form, for a grid of their own.
    pub fn bricks(&self) -> Vec<Brick> {
        let mut out = Vec::new();
        for placed in self.forms.iter().filter(|placed| !placed.is_turned()) {
            out.extend(placed.bricks().into_iter().map(|brick| Brick {
                min: std::array::from_fn(|a| brick.min[a] + placed.at[a]),
                ..brick
            }));
        }
        out
    }

    /// A document of one form at the origin, unpainted.
    pub fn of(form: Form) -> Document {
        let mut document = Document::default();
        document.add(form, [0; 3], UNPAINTED);
        document
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{Cube, Form};

    #[test]
    fn forms_keep_their_ids_as_others_come_and_go() {
        let mut document = Document::default();
        let cube = Form::new("cube").unwrap();
        let ids: Vec<u32> =
            (0..3).map(|i| document.add(cube, [i, 0, 0], UNPAINTED).unwrap().0).collect();
        assert!(document.remove(ids[1]));
        assert!(!document.remove(ids[1]));
        let (new, _) = document.add(cube, [9, 0, 0], UNPAINTED).unwrap();
        assert!(!ids.contains(&new), "an id is never given twice");
        assert_eq!(document.get(ids[2]).unwrap().at, [2, 0, 0]);
        assert!(document.get(ids[1]).is_none());
    }

    #[test]
    fn a_change_is_settled_and_held_within_reach() {
        let mut document =
            Document::of(Form::Cube(Cube { width: 4, depth: 3, height: 9, wall: 0 }));
        let id = document.forms()[0].id;
        let notes = document
            .change(id, |placed| {
                placed.at = [i32::MAX, 5, i32::MIN];
                placed.id = 77;
                if let Form::Cube(cube) = &mut placed.form {
                    cube.wall = 2;
                }
            })
            .unwrap();
        let placed = document.get(id).expect("a change cannot give a form another id");
        assert_eq!(placed.at, [REACH, 5, -REACH]);
        assert_eq!(notes.len(), 1, "no room for walls of 2: built solid, and said");
        assert_eq!(placed.form, Form::Cube(Cube { width: 4, depth: 3, height: 9, wall: 0 }));
        assert!(document.change(999, |_| ()).is_none());
    }

    #[test]
    fn the_documents_bricks_stand_where_their_forms_do() {
        let mut document = Document::default();
        let cube = Form::Cube(Cube { width: 2, depth: 2, height: 2, wall: 0 });
        document.add(cube, [10, 20, 30], [1, 2, 3, 255]);
        document.add(cube, [-10, 0, 0], [4, 5, 6, 255]);
        let bricks = document.bricks();
        assert_eq!(bricks.len(), 2);
        assert_eq!((bricks[0].min, bricks[0].colour), ([9, 19, 30], [1, 2, 3, 255]));
        assert_eq!(bricks[1].min, [-11, -1, 0]);
    }

    #[test]
    fn a_turn_turns_and_a_bad_turn_is_set_upright() {
        // A quarter turn about z takes x to y.
        let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        let v = turned(quarter, [1.0, 0.0, 5.0]);
        assert!(
            (v[0]).abs() < 1e-5 && (v[1] - 1.0).abs() < 1e-5 && (v[2] - 5.0).abs() < 1e-5,
            "{v:?}"
        );
        assert_eq!(turned(UPRIGHT, [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);

        let mut document = Document::of(Form::new("cube").unwrap());
        let id = document.forms()[0].id;
        for bad in [[0.0; 4], [f32::NAN, 0.0, 0.0, 1.0], [f32::INFINITY; 4]] {
            document.change(id, |placed| placed.turn = bad);
            assert_eq!(document.get(id).unwrap().turn, UPRIGHT, "{bad:?}");
        }
        document.change(id, |placed| placed.turn = [0.0, 0.0, 3.0, 3.0]);
        let kept = document.get(id).unwrap();
        assert!((kept.turn[2] - quarter[2]).abs() < 1e-6, "made of length one");
        // Turned, the cube is no longer among the main grid's bricks, and
        // its foot is still on the ground: it turned about the upright.
        assert!(document.bricks().is_empty());
        assert!(kept.foot().abs() < 1e-4);
    }

    #[test]
    fn a_full_document_takes_no_more() {
        let mut document = Document::default();
        let cube = Form::new("cube").unwrap();
        for _ in 0..MOST_FORMS {
            assert!(document.add(cube, [0; 3], UNPAINTED).is_some());
        }
        assert!(document.add(cube, [0; 3], UNPAINTED).is_none());
    }
}
