//! Turning a form on its grid with one key, as Brickadia does.
//!
//! A tap of the key is a quarter turn about the upright, clockwise seen
//! from above. Held, the key shows a box round the form: the cursor
//! chooses one of its six faces, and letting go turns the form so that its
//! top faces that way. Every turn is one of the 24 quarter-turn
//! orientations, so the form stays on its grid's lattice.
//!
//! The six directions are numbered +x, -x, +y, -y, up, down: twice the
//! axis, and one more for the low end.

use brickwright_core::brick::shape::{compose, quarter, ORIENTATIONS, UPRIGHT};
use brickwright_render::glam::Vec3;

/// How long the key is held before it is a hold, in seconds: shorter is a
/// tap. A tap is about a tenth of a second; a quarter is enough to tell
/// them apart without the cube waiting to be shown.
pub const HOLD: f64 = 0.25;

/// What direction `face` is called, as the cube of faces names it: +x, -x,
/// +y, -y, up and down, from the language file.
pub fn face_name(face: usize) -> String {
    crate::text::turning(&format!("face_{face}"))
}

/// `times` quarter turns about `axis`, each the one that takes y towards
/// z, z towards x, or x towards y: about z, that is anticlockwise seen
/// from above.
fn quarters(axis: usize, times: usize) -> u8 {
    (0..times % 4).fold(UPRIGHT, |turn, _| compose(turn, quarter(axis)))
}

/// A quarter turn about the upright: clockwise seen from above, or
/// anticlockwise.
pub fn about_upright(clockwise: bool) -> u8 {
    quarters(2, if clockwise { 3 } else { 1 })
}

/// The direction a vector mostly points in: its longest part, and its
/// sign (the first of two as long).
fn face_of(v: Vec3) -> usize {
    let axis = (0..3).fold(0, |best, k| if v[k].abs() > v[best].abs() { k } else { best });
    2 * axis + (v[axis] < 0.0) as usize
}

/// The unit vector of direction `face`.
pub fn along(face: usize) -> Vec3 {
    Vec3::AXES[face / 2 % 3] * if face % 2 == 1 { -1.0 } else { 1.0 }
}

/// The direction a form's top (its own +z) faces once turned to
/// `orientation`.
pub fn up_of(orientation: u8) -> usize {
    let turn = ORIENTATIONS[orientation as usize % 24];
    let axis = (0..3).find(|&i| turn.axis[i] == 2).unwrap_or(2);
    2 * axis + (turn.flip >> axis & 1) as usize
}

/// The least turn that takes a top facing `up` to face `face`: none, a
/// quarter turn about the axis square to both, or, to face the other way,
/// a half turn about the next axis round.
pub fn standing(up: usize, face: usize) -> u8 {
    if up == face {
        return UPRIGHT;
    }
    if up / 2 == face / 2 {
        return quarters((up / 2 + 1) % 3, 2);
    }
    // A positive quarter turn about from x to takes from to to (the
    // right-hand rule).
    let about = along(up).cross(along(face));
    let axis = face_of(about) / 2;
    quarters(axis, if about[axis] > 0.0 { 1 } else { 3 })
}

/// Which face of a box about the origin, `half` from it to each pair of
/// faces, a ray chooses: the face it enters by, if it passes through the cube, or
/// else the way from the middle to where the ray passes nearest, so that
/// every face can be had, those turned away too.
/// https://en.wikipedia.org/wiki/Slab_method
pub fn face_at(origin: Vec3, direction: Vec3, half: Vec3) -> usize {
    let (mut enter, mut leave, mut by) = (f32::NEG_INFINITY, f32::INFINITY, None);
    for k in 0..3 {
        if direction[k].abs() < 1e-9 {
            if origin[k].abs() > half[k] {
                enter = f32::INFINITY;
            }
            continue;
        }
        let (a, b) = ((-half[k] - origin[k]) / direction[k], (half[k] - origin[k]) / direction[k]);
        if a.min(b) > enter {
            // Entering by the low side, it faces the low way.
            (enter, by) = (a.min(b), Some(2 * k + (direction[k] > 0.0) as usize));
        }
        leave = leave.min(a.max(b));
    }
    match by {
        Some(face) if enter <= leave && enter > 0.0 => face,
        _ => {
            // Measured in box sizes, so that a long box's long sides are
            // as easy to choose as its ends.
            let nearest = -origin.dot(direction) / direction.length_squared().max(1e-12);
            face_of((origin + direction * nearest) / half)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_is_stood_to_face_each_way_by_the_least_turn() {
        assert_eq!(up_of(UPRIGHT), 4, "untouched, its top is up");
        for start in 0..24u8 {
            for (face, name) in (0..6).map(|face| (face, face_name(face))) {
                let turn = standing(up_of(start), face);
                assert_eq!(up_of(compose(start, turn)), face, "from {start} to {name}");
            }
            assert_eq!(standing(up_of(start), up_of(start)), UPRIGHT, "there already: no turn");
        }
    }

    #[test]
    fn a_tap_is_a_quarter_turn_about_the_upright_and_four_come_back() {
        for clockwise in [true, false] {
            let by = about_upright(clockwise);
            assert_eq!(up_of(by), 4, "the top stays up");
            assert_eq!((0..4).fold(UPRIGHT, |turn, _| compose(turn, by)), UPRIGHT);
        }
        assert_eq!(compose(about_upright(true), about_upright(false)), UPRIGHT);
        // Clockwise seen from above takes +x towards -y.
        let turn = ORIENTATIONS[about_upright(true) as usize];
        assert_eq!(turn.stretch(1, [3, 0, 0], [4, 1, 1]), (-4, -3));
    }

    #[test]
    fn the_cursor_chooses_the_face_it_enters_or_the_side_it_passes() {
        // Straight at the cube along x, from the low side: its -x face.
        assert_eq!(face_at(Vec3::new(-10.0, 0.2, 0.1), Vec3::X, Vec3::ONE), 1);
        assert_eq!(face_at(Vec3::new(0.3, 0.2, 10.0), -Vec3::Z, Vec3::ONE), 4, "from above, its top");
        // Passing beside it on the +y side: +y, though it is never entered.
        assert_eq!(face_at(Vec3::new(-10.0, 5.0, 0.0), Vec3::X, Vec3::ONE), 2);
        assert_eq!(face_at(Vec3::new(-10.0, 0.0, -5.0), Vec3::X, Vec3::ONE), 5, "below it: down");
        // A long flat box: passing a little above it chooses its top.
        let slab = Vec3::new(20.0, 20.0, 1.0);
        assert_eq!(face_at(Vec3::new(-50.0, 6.0, 3.0), Vec3::X, slab), 4);
    }
}
