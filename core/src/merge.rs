//! The one merger: bricks that can be one brick are joined.
//!
//! Two bricks become one only where the solid is unchanged, cell for cell:
//! they have the same shape, colour and material, they touch on a whole
//! side, their boxes match across that side, and the shape is the same all
//! the way along (a cube along any axis; a ramp along its length, never down
//! its slope). Fewer bricks are never bought with a changed outline.
//! `digest`, which the tests use, is the check: it is equal before and
//! after.

use crate::shape::Mask;
use crate::Brick;

/// The game's longest brick along any axis, in microbricks.
pub const LONGEST: u16 = 4000;

/// Joins bricks along x, then y, then z.
pub fn merge(bricks: Vec<Brick>) -> Vec<Brick> {
    (0..3).fold(bricks, along)
}

/// Joins bricks along one axis. The bricks are sorted so that those that
/// could join are next to each other, then runs are joined in one sweep:
/// n log n for n bricks, whatever their arrangement.
pub fn along(mut bricks: Vec<Brick>, axis: usize) -> Vec<Brick> {
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    // Everything but the place and length along `axis`, then the place.
    let key = |k: &Brick| {
        (k.shape, k.colour, k.material, k.min[a], k.min[b], k.ext[a], k.ext[b], k.min[axis])
    };
    bricks.sort_unstable_by_key(key);
    let mut joined: Vec<Brick> = Vec::with_capacity(bricks.len());
    for brick in bricks {
        if let Some(last) = joined.last_mut() {
            let (k, l) = (key(&brick), key(last));
            let alike = (k.0, k.1, k.2, k.3, k.4, k.5, k.6) == (l.0, l.1, l.2, l.3, l.4, l.5, l.6);
            let length = last.ext[axis] as u32 + brick.ext[axis] as u32;
            if alike
                && last.max()[axis] == brick.min[axis]
                && same_along(brick.shape, axis)
                && length <= LONGEST as u32
            {
                last.ext[axis] = length as u16;
                continue;
            }
        }
        joined.push(brick);
    }
    joined
}

/// Whether a shape is the same at every place along `axis`: each corner at
/// the low end is kept exactly when the corner across from it at the high
/// end is. An inner corner's mask has three corners, so it never is.
fn same_along(mask: Mask, axis: usize) -> bool {
    (0..8u8).filter(|c| c >> axis & 1 == 0).all(|c| mask >> c & 1 == mask >> (c | 1 << axis) & 1)
}

/// A number that stands for the solid the bricks make, whatever bricks it
/// is made of. Every cell of every brick is sampled at eight points, and
/// each cell's samples are mixed into the sum with its place. Two brick
/// lists with the same digest fill the same cells in the same way.
///
/// It visits every cell, so it costs the solid's volume: it is for the
/// tests, and not built into the program.
#[cfg(test)]
pub(crate) fn digest(bricks: &[Brick]) -> u64 {
    let mut sum = 0u64;
    for brick in bricks {
        let Some(shape) = crate::shape::shape(brick.shape) else { continue };
        // In quarters of a cell, so that the samples, at a quarter and three
        // quarters across each cell, are whole numbers.
        let ext = brick.ext.map(|e| 4 * e as i64);
        for z in 0..brick.ext[2] as i64 {
            for y in 0..brick.ext[1] as i64 {
                for x in 0..brick.ext[0] as i64 {
                    let held = (0..8u8).filter(|s| {
                        let at = |cell: i64, a: usize| 4 * cell + 1 + 2 * (s >> a & 1) as i64;
                        shape.holds(ext, [at(x, 0), at(y, 1), at(z, 2)])
                    });
                    let bits = held.fold(0u64, |bits, s| bits | 1 << s);
                    if bits != 0 {
                        let cell = [x, y, z].map(|v| v as u64);
                        let place: [u64; 3] = std::array::from_fn(|a| {
                            (brick.min[a] as i64 as u64).wrapping_add(cell[a])
                        });
                        sum = sum.wrapping_add(mix(place, bits));
                    }
                }
            }
        }
    }
    sum
}

/// Mixes a cell's place and samples into one well-spread number.
/// https://xorshift.di.unimi.it/splitmix64.c
#[cfg(test)]
fn mix(place: [u64; 3], bits: u64) -> u64 {
    let mut h = bits;
    for v in place {
        h = (h ^ v).wrapping_add(0x9e37_79b9_7f4a_7c15);
        h = (h ^ h >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ h >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^= h >> 31;
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brick(min: [i32; 3], ext: [u16; 3], shape: Mask) -> Brick {
        Brick { min, ext, shape, material: 0, colour: [1, 2, 3, 255] }
    }

    /// Unit cubes filling a box, in a scrambled order.
    fn cubes(size: [i32; 3]) -> Vec<Brick> {
        let mut out = Vec::new();
        for i in 0..size[0] * size[1] * size[2] {
            // 7919 is prime to every size used, so this visits each cell once.
            let n = i * 7919 % (size[0] * size[1] * size[2]);
            let at = [n % size[0], n / size[0] % size[1], n / (size[0] * size[1])];
            out.push(brick([at[0] - 3, at[1] + 5, at[2]], [1; 3], 0xff));
        }
        out
    }

    #[test]
    fn a_box_of_cubes_becomes_one_brick_with_the_same_digest() {
        let before = cubes([6, 5, 4]);
        let after = merge(before.clone());
        assert_eq!(after, [brick([-3, 5, 0], [6, 5, 4], 0xff)]);
        assert_eq!(digest(&after), digest(&before));
    }

    #[test]
    fn an_l_shape_keeps_its_cells() {
        let mut before = cubes([6, 5, 1]);
        before.retain(|b| b.min[0] < 0 || b.min[1] < 7);
        let after = merge(before.clone());
        assert!(after.len() <= 2, "{after:?}");
        assert_eq!(digest(&after), digest(&before));
    }

    #[test]
    fn ramps_join_along_their_length_and_never_down_their_slope() {
        // The canonical ramp slopes across x and y and is the same along z.
        let along: Vec<Brick> = (0..5).map(|z| brick([0, 0, z], [1, 1, 1], 0x77)).collect();
        assert_eq!(merge(along.clone()), [brick([0, 0, 0], [1, 1, 5], 0x77)]);
        assert_eq!(digest(&merge(along.clone())), digest(&along));
        let down: Vec<Brick> = (0..5).map(|x| brick([x, 0, 0], [1, 1, 1], 0x77)).collect();
        assert_eq!(merge(down.clone()).len(), 5);
    }

    #[test]
    fn what_differs_is_not_joined() {
        let a = brick([0, 0, 0], [1, 1, 1], 0xff);
        let other_colour = Brick { colour: [9, 9, 9, 255], ..brick([1, 0, 0], [1, 1, 1], 0xff) };
        let wider = brick([0, 1, 0], [2, 1, 1], 0xff);
        let apart = brick([0, 0, 2], [1, 1, 1], 0xff);
        assert_eq!(merge(vec![a, other_colour, wider, apart]).len(), 4);
        // No brick grows past the game's longest.
        let long =
            vec![brick([0, 0, 0], [1, 1, 3000], 0xff), brick([0, 0, 3000], [1, 1, 3000], 0xff)];
        assert_eq!(merge(long).len(), 2);
    }

    #[test]
    fn the_digest_tells_solids_apart() {
        let cube = brick([0, 0, 0], [2, 2, 2], 0xff);
        let moved = brick([1, 0, 0], [2, 2, 2], 0xff);
        let ramp = brick([0, 0, 0], [2, 2, 2], 0x77);
        let turned = brick([0, 0, 0], [2, 2, 2], 0xbb);
        let all = [cube, moved, ramp, turned].map(|b| digest(&[b]));
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a != b), "{all:?}");
        }
        // Order and grouping do not matter.
        let halves = [brick([0, 0, 0], [1, 2, 2], 0xff), brick([1, 0, 0], [1, 2, 2], 0xff)];
        assert_eq!(digest(&halves), all[0]);
    }
}
