//! Which sides of each brick can be seen.
//!
//! A side of a brick is hidden when solid bricks next to it cover the whole
//! of that side of its box. Hidden sides are never drawn, which is most of
//! the renderer's speed: a solid landscape shows only its surface. A brick
//! with no side left to see can also be left out of an export.
//!
//! The method: for each of the six directions, mark every cell whose face in
//! that direction is covered by a neighbour's whole side. A brick's side is
//! then hidden if every cell along that side is marked. The marks live in
//! blocks of 16 x 16 x 16 cells, found by hashing, so empty space and the
//! inside of large bricks cost nothing.
//!
//! The six directions share nothing, so each runs on its own thread.

use crate::shape::{shape, SLOPE};
use crate::Brick;
use rustc_hash::FxHashMap;

/// One block of marks: a row of 16 cells along x for each y and z.
type Block = [u16; 256];
type Marks = FxHashMap<[i32; 3], Block>;

/// For each brick, the sides of it that can be seen: bit `s` for side `s`
/// (2 * axis, plus 1 for the high side) and bit [`SLOPE`] for sloped faces,
/// which are always seen. Zero means the brick is buried.
///
/// Glass covers nothing, so a brick behind glass is seen. A glass brick's
/// own side against a solid one is hidden like any other.
pub fn seen(bricks: &[Brick]) -> Vec<u8> {
    let hidden = each_side(|side| hidden_on(bricks, side));
    let mut out: Vec<u8> = bricks.iter().map(|b| shape(b.shape).map_or(0, |s| s.sides)).collect();
    for (side, hidden) in hidden.iter().enumerate() {
        for (bits, &h) in out.iter_mut().zip(hidden) {
            *bits &= !((h as u8) << side);
        }
    }
    debug_assert!(SLOPE == 6);
    out
}

/// Runs `work` for each of the six sides, on six threads where there are
/// threads.
fn each_side<T: Send>(work: impl Fn(u8) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::thread::scope(|scope| {
        let work = &work;
        let threads: Vec<_> = (0..6).map(|side| scope.spawn(move || work(side))).collect();
        threads.into_iter().map(|t| t.join().expect("a side's thread panicked")).collect()
    });
    #[cfg(target_arch = "wasm32")]
    return (0..6).map(work).collect();
}

/// For each brick, whether its `side` is wholly covered.
fn hidden_on(bricks: &[Brick], side: u8) -> Vec<bool> {
    let (axis, high) = ((side / 2) as usize, side % 2 == 1);
    // A neighbour covers this side with its opposite side, and the cells it
    // covers are the layer just outside it.
    let mut marks = Marks::default();
    for brick in bricks {
        let solid = shape(brick.shape).is_some_and(|s| s.full_sides >> (side ^ 1) & 1 == 1);
        if !solid || brick.is_glass() {
            continue;
        }
        let (mut lo, mut hi) = (brick.min, brick.max());
        (lo[axis], hi[axis]) =
            if high { (lo[axis] - 1, lo[axis]) } else { (hi[axis], hi[axis] + 1) };
        blocks(lo, hi, |key, mask, rows| {
            let block = marks.entry(key).or_insert([0; 256]);
            rows.for_each(|row| block[row] |= mask);
        });
    }
    bricks
        .iter()
        .map(|brick| {
            // The layer of the brick's own cells along this side.
            let (mut lo, mut hi) = (brick.min, brick.max());
            (lo[axis], hi[axis]) =
                if high { (hi[axis] - 1, hi[axis]) } else { (lo[axis], lo[axis] + 1) };
            let mut covered = true;
            blocks(lo, hi, |key, mask, mut rows| {
                covered = covered
                    && marks
                        .get(&key)
                        .is_some_and(|block| rows.all(|row| block[row] & mask == mask));
            });
            covered
        })
        .collect()
}

/// Splits the box of cells from `lo` to `hi` (exclusive) among the blocks it
/// touches. `each` is given a block, the bits of the box's cells in one of
/// the block's rows, and which rows.
fn blocks(lo: [i32; 3], hi: [i32; 3], mut each: impl FnMut([i32; 3], u16, Rows)) {
    // The part of the box inside block `b` on axis `a`, as cells 0 to 16.
    let part = |a: usize, b: i32| ((lo[a] - b * 16).max(0), (hi[a] - b * 16).min(16));
    for bz in lo[2] >> 4..=(hi[2] - 1) >> 4 {
        for by in lo[1] >> 4..=(hi[1] - 1) >> 4 {
            for bx in lo[0] >> 4..=(hi[0] - 1) >> 4 {
                let (x, y, z) = (part(0, bx), part(1, by), part(2, bz));
                let mask = (((1u32 << (x.1 - x.0)) - 1) << x.0) as u16;
                each([bx, by, bz], mask, Rows { y, z, at: (y.0, z.0) });
            }
        }
    }
}

/// The rows of a block that a box touches: every y in `y` for every z in `z`.
struct Rows {
    y: (i32, i32),
    z: (i32, i32),
    at: (i32, i32),
}

impl Iterator for Rows {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        if self.at.1 >= self.z.1 {
            return None;
        }
        let row = (self.at.1 * 16 + self.at.0) as usize;
        self.at.0 += 1;
        if self.at.0 >= self.y.1 {
            self.at = (self.y.0, self.at.1 + 1);
        }
        Some(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::CUBE;

    fn cube(min: [i32; 3], ext: [u16; 3]) -> Brick {
        Brick { min, ext, shape: CUBE, material: 0, colour: [200, 200, 200, 255] }
    }

    #[test]
    fn a_lone_brick_shows_every_side() {
        assert_eq!(seen(&[cube([-40, 3, 100], [33, 2, 17])]), [0x3f]);
    }

    /// A solid block of unit cubes, checked against the plain rule: a side is
    /// seen exactly when the cell beyond it is empty.
    #[test]
    fn a_block_of_cubes_shows_only_its_surface() {
        let (nx, ny, nz) = (19, 18, 17);
        let mut bricks = Vec::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    bricks.push(cube([x - 7, y - 20, z + 9], [1; 3]));
                }
            }
        }
        for (brick, bits) in bricks.iter().zip(seen(&bricks)) {
            let [x, y, z] = [brick.min[0] + 7, brick.min[1] + 20, brick.min[2] - 9];
            let expected = [x == 0, x == nx - 1, y == 0, y == ny - 1, z == 0, z == nz - 1]
                .iter()
                .enumerate()
                .fold(0, |bits, (s, &edge)| bits | (edge as u8) << s);
            assert_eq!(bits, expected, "{:?}", brick.min);
        }
    }

    #[test]
    fn a_large_side_needs_all_of_it_covered() {
        // A 40 x 40 slab under two bricks that cover its top but for one
        // cell: the top is seen. With the gap filled it is hidden.
        let slab = cube([-5, -5, 0], [40, 40, 2]);
        let most = [cube([-5, -5, 2], [40, 39, 1]), cube([-5, 34, 2], [39, 1, 1])];
        let gap = cube([34, 34, 2], [1, 1, 1]);
        assert_eq!(seen(&[slab, most[0], most[1]])[0] >> 5 & 1, 1);
        assert_eq!(seen(&[slab, most[0], most[1], gap])[0] >> 5 & 1, 0);
    }

    #[test]
    fn slopes_and_glass_cover_nothing() {
        let floor = cube([0, 0, 0], [4, 4, 1]);
        // A ramp's sloped side faces +x and +y; set against a wall there, it
        // hides none of the wall.
        let ramp = Brick { shape: 0x77, ..cube([0, 0, 1], [1, 1, 1]) };
        let wall = cube([1, 0, 1], [1, 1, 1]);
        let bits = seen(&[floor, ramp, wall]);
        assert_eq!(bits[1] >> SLOPE & 1, 1, "the slope is always seen");
        assert_eq!(bits[2] & 1, 1, "the wall's low x side, behind the slope");
        assert_eq!(bits[1] >> 4 & 1, 0, "the ramp's underside, on the floor");

        // A tetrahedron's underside is a triangle: half of the floor's top
        // under it can still be seen.
        let tet = Brick { shape: 0x17, ..cube([0, 0, 1], [4, 4, 4]) };
        assert_eq!(seen(&[floor, tet])[0] >> 5 & 1, 1, "the floor's top, under a triangle");

        let glass = Brick { colour: [0, 0, 255, 100], ..cube([0, 0, 1], [4, 4, 1]) };
        let bits = seen(&[floor, glass]);
        assert_eq!(bits[0] >> 5 & 1, 1, "the floor's top, under glass");
        assert_eq!(bits[1] >> 4 & 1, 0, "the glass's underside, on the floor");
    }
}
