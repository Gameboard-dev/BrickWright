//! The knife: a form cut flat across one of its axes, with what is past the
//! cut left out.
//!
//! A cut is kept as how far in from a side of the form's box it is, so a
//! form has six of them at most, one from each side, and what is left is a
//! box of its own within the form's. The form itself is not changed: taking
//! a cut away gives back what it hid.
//!
//! Bricks are cut after they are built. A cube cut across is two cubes, and
//! any brick cut across the axis it runs straight along is two of itself.
//! A sloped brick cut any other way leaves a shape the game has no brick
//! for. So a cut is made at the plane nearest the one asked for that goes
//! through no such brick, and the cut kept is the one made. A form built
//! of numbered cuts puts cuts of its own where the knife's are asked for,
//! so that the knife's can be anywhere (see `crate::form::Form::solid_for`).

use crate::shape::{Mask, CUBE};
use crate::Brick;

/// How many microbricks are cut off a form along each of its axes: off its
/// low side, and off its high side.
pub type Trim = [[i32; 2]; 3];

/// No cut at all.
pub const UNCUT: Trim = [[0; 2]; 3];

/// Whether a brick of this shape is the same all the way along an axis, so
/// that a cut across that axis leaves two bricks of the shape.
fn runs_along(shape: Mask, axis: usize) -> bool {
    shape == CUBE || (0..8u8).all(|c| shape >> c & 1 == shape >> (c ^ 1 << axis) & 1)
}

/// Cuts bricks as `trim` asks, measured in from the sides of the box round
/// them all. Returns what is left, and the trim as it was made: each cut
/// at the nearest plane that every brick it goes through can be cut at,
/// with a microbrick at least left between the two cuts of an axis.
pub fn cut(mut bricks: Vec<Brick>, trim: Trim) -> (Vec<Brick>, Trim) {
    let mut made = UNCUT;
    if bricks.is_empty() {
        return (bricks, made);
    }
    for axis in 0..3 {
        if trim[axis] == [0, 0] {
            continue;
        }
        let low = bricks.iter().map(|b| b.min[axis]).min().expect("some bricks");
        let high = bricks.iter().map(|b| b.max()[axis]).max().expect("some bricks");
        // The planes no cut can be made at: those through a brick that
        // does not run straight along the axis.
        let mut barred = vec![false; (high - low) as usize + 1];
        for brick in bricks.iter().filter(|b| !runs_along(b.shape, axis)) {
            let inside = brick.min[axis] + 1 - low..brick.max()[axis] - low;
            inside.for_each(|plane| barred[plane as usize] = true);
        }
        // The plane nearest `asked`, of those from `from` to `to`.
        let nearest = |asked: i32, from: i32, to: i32| {
            let open = (from..=to).filter(|plane| !barred[(plane - low) as usize]);
            open.min_by_key(|plane| (plane - asked).abs()).expect("a side of the box is open")
        };
        let size = high - low;
        let from = nearest(low + trim[axis][0].clamp(0, size - 1), low, high - 1);
        let to = nearest(high - trim[axis][1].clamp(0, size - 1), from + 1, high);
        made[axis] = [from - low, high - to];
        bricks.retain_mut(|brick| {
            let (min, max) = (brick.min[axis].max(from), brick.max()[axis].min(to));
            (brick.min[axis], brick.ext[axis]) = (min, (max - min).max(0) as u16);
            max > min
        });
    }
    (bricks, made)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brick(min: [i32; 3], ext: [u16; 3], shape: Mask) -> Brick {
        Brick { min, ext, shape, material: 0, colour: [0; 4] }
    }

    /// A ramp that falls along y, the same all the way along x.
    const RAMP: Mask = 0x3f;

    #[test]
    fn a_cube_is_cut_anywhere_and_what_is_past_the_cut_is_gone() {
        let cubes = vec![brick([0; 3], [10, 4, 4], CUBE), brick([10, 0, 0], [6, 4, 4], CUBE)];
        let (left, made) = cut(cubes, [[3, 8], [0, 0], [0, 1]]);
        assert_eq!(made, [[3, 8], [0, 0], [0, 1]]);
        assert_eq!(left, [brick([3, 0, 0], [5, 4, 3], CUBE)], "the second cube is all cut off");
    }

    #[test]
    fn a_sloped_brick_is_cut_only_across_the_way_it_runs_straight() {
        assert!(runs_along(RAMP, 0) && !runs_along(RAMP, 1) && !runs_along(RAMP, 2));
        let ramp = vec![brick([0; 3], [8, 6, 4], RAMP)];
        // Across x it is cut where asked.
        let (left, made) = cut(ramp.clone(), [[2, 1], [0, 0], [0, 0]]);
        assert_eq!((left[0].min, left[0].ext, made[0]), ([2, 0, 0], [5, 6, 4], [2, 1]));
        // Across y no plane through it will do: the nearest is its side,
        // which cuts nothing off.
        let (left, made) = cut(ramp.clone(), [[0, 0], [3, 0], [0, 0]]);
        assert_eq!((left, made), (ramp, UNCUT));
    }

    #[test]
    fn something_is_always_left() {
        let cube = vec![brick([0; 3], [5, 5, 5], CUBE)];
        let (left, made) = cut(cube, [[9, 9], [0, 0], [0, 0]]);
        assert_eq!((left[0].ext[0], made[0]), (1, [4, 0]));
    }
}
