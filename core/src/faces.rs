//! Which sides of each brick can be seen.
//!
//! A side of a brick is hidden when solid bricks next to it cover the whole
//! of that side of its box. Hidden sides are never drawn, which is most of
//! the renderer's speed: a solid landscape shows only its surface. A brick
//! with no side left to see can also be left out of an export.
//!
//! The method: for each of the six directions, every side of a brick is a
//! rectangle in the plane it lies in, and so is the whole side of a
//! neighbour that could cover it. A brick's side is hidden if the
//! neighbours' rectangles in its plane cover its rectangle between them.
//! Nothing is counted cell by cell, so a brick thousands of microbricks
//! across costs no more than a small one.
//!
//! The rectangles of a plane are kept in square buckets, found by
//! hashing, as wide as the plane's rectangles are on average: a side then
//! looks only at the few rectangles near it, and a side with nothing
//! against it is known at its first empty bucket.
//!
//! The six directions share nothing, so each runs on its own thread.

use crate::brick::look;
use crate::shape::{shape, SLOPE};
use crate::Brick;
use rustc_hash::FxHashMap;

/// A rectangle in a plane: its low corner and its high one.
type Rect = [i32; 4];

/// The narrowest a bucket is, in microbricks.
const NARROWEST: i64 = 16;

/// For each brick, the sides of it that can be seen: bit `s` for side `s`
/// (2 * axis, plus 1 for the high side) and bit [`SLOPE`] for sloped faces,
/// which are always seen. Zero means the brick is buried.
///
/// Glass covers nothing, so a brick behind glass is seen. A glass brick's
/// own side against a solid one is hidden like any other.
///
/// Nor does a material that is always seen through, as a hologram is
/// ([`crate::brick::Look::sees_through`]), cover anything but a brick of
/// its own material: one hologram form shows its surface, front and back,
/// and not the walls between its bricks.
pub fn seen(bricks: &[Brick]) -> Vec<u8> {
    let solid = |brick: &Brick| !brick.is_glass() && !look(brick.material).sees_through;
    let mut hidden = each_side(|side| hidden_on(bricks, side, solid));
    let through = bricks.iter().filter(|b| look(b.material).sees_through);
    let mut materials: Vec<u8> = through.map(|b| b.material).collect();
    (materials.sort_unstable(), materials.dedup());
    for material in materials {
        // Worked out again only where there is such a material.
        let alike = |brick: &Brick| solid(brick) || brick.material == material;
        let theirs = each_side(|side| hidden_on(bricks, side, alike));
        for (hidden, theirs) in hidden.iter_mut().zip(theirs) {
            for (i, _) in bricks.iter().enumerate().filter(|(_, b)| b.material == material) {
                hidden[i] = theirs[i];
            }
        }
    }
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

/// For each brick, whether its `side` is wholly covered by bricks that
/// `can_cover`.
fn hidden_on(bricks: &[Brick], side: u8, can_cover: impl Fn(&Brick) -> bool) -> Vec<bool> {
    let (axis, high) = ((side / 2) as usize, side % 2 == 1);
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    // A brick's low or high side across the axis: its plane, and its
    // rectangle there.
    let face = |brick: &Brick, high: bool| {
        let (lo, hi) = (brick.min, brick.max());
        (if high { hi[axis] } else { lo[axis] }, [lo[u], lo[v], hi[u], hi[v]])
    };
    // A neighbour covers this side with its opposite side, if that is
    // whole and the neighbour can cover.
    let covers = |brick: &&Brick| {
        let whole = shape(brick.shape).is_some_and(|s| s.full_sides >> (side ^ 1) & 1 == 1);
        whole && can_cover(brick)
    };
    let covering = || bricks.iter().filter(covers).map(|brick| face(brick, !high));
    // How wide each plane's buckets are: the side of a square as large as
    // its rectangles are on average.
    let mut sizes: FxHashMap<i32, (i64, i64)> = FxHashMap::default();
    for (plane, rect) in covering() {
        let (count, area) = sizes.entry(plane).or_default();
        (*count, *area) = (*count + 1, *area + area_of(rect));
    }
    let width = |plane: i32| {
        let (count, area) = sizes.get(&plane)?;
        Some((((area / count) as f64).sqrt() as i64).max(NARROWEST) as i32)
    };
    // The buckets a rectangle touches, each with its own square.
    let touched = |rect: Rect, width: i32| {
        let along = move |a: usize| rect[a].div_euclid(width)..=(rect[a + 2] - 1).div_euclid(width);
        along(0).flat_map(move |bu| {
            along(1).map(move |bv| {
                ([bu, bv], [bu * width, bv * width, (bu + 1) * width, (bv + 1) * width])
            })
        })
    };
    let mut buckets: FxHashMap<[i32; 3], Vec<Rect>> = FxHashMap::default();
    for (plane, rect) in covering() {
        let width = width(plane).expect("counted above");
        for ([bu, bv], _) in touched(rect, width) {
            buckets.entry([plane, bu, bv]).or_default().push(rect);
        }
    }
    bricks
        .iter()
        .map(|brick| {
            let (plane, rect) = face(brick, high);
            width(plane).is_some_and(|width| {
                touched(rect, width).all(|([bu, bv], square)| {
                    let near = buckets.get(&[plane, bu, bv]);
                    near.is_some_and(|near| covered(meet(rect, square), near))
                })
            })
        })
        .collect()
}

fn area_of(rect: Rect) -> i64 {
    (rect[2] - rect[0]).max(0) as i64 * (rect[3] - rect[1]).max(0) as i64
}

/// The part of two rectangles that is in both: of no area if they are
/// apart.
fn meet(a: Rect, b: Rect) -> Rect {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// Whether rectangles cover the whole of `rect` between them.
///
/// If one of them covers it, they do. If not, it is cut in two along an
/// edge of one that crosses it, and they must cover both halves. Bricks
/// that overlap, as two forms set into each other do, are no trouble: no
/// areas are added up.
fn covered(rect: Rect, rects: &[Rect]) -> bool {
    let within: Vec<Rect> =
        rects.iter().map(|other| meet(rect, *other)).filter(|part| area_of(*part) > 0).collect();
    if within.contains(&rect) {
        return true;
    }
    // A part that is not the whole has an edge inside it.
    let edges =
        within.iter().flat_map(|part| [(0, part[0]), (1, part[1]), (0, part[2]), (1, part[3])]);
    let crossing = edges.into_iter().find(|&(a, at)| rect[a] < at && at < rect[a + 2]);
    crossing.is_some_and(|(a, at)| {
        let (mut low, mut high) = (rect, rect);
        (low[a + 2], high[a]) = (at, at);
        covered(low, &within) && covered(high, &within)
    })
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

    /// Random bricks of every size, set into each other as they fall,
    /// checked against the plain rule: a side is hidden exactly when every
    /// cell beyond it is the first of some other brick.
    #[test]
    fn sides_are_hidden_as_the_plain_rule_says() {
        // https://en.wikipedia.org/wiki/Linear_congruential_generator
        let mut state = 12345u64;
        let mut random = |below: u64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) % below
        };
        for _ in 0..40 {
            let bricks: Vec<Brick> = (0..30)
                .map(|_| {
                    let min = [0; 3].map(|_| random(40) as i32 - 20);
                    cube(min, [0; 3].map(|_| 1 + random(24) as u16))
                })
                .collect();
            // Whether a cell is the first of some other brick behind the
            // side: in it, and against its side that faces this one.
            let holds = |p: [i32; 3], but: usize, axis: usize, high: bool| {
                let within = |b: &Brick| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]);
                let against = |b: &Brick| {
                    if high {
                        b.min[axis] == p[axis]
                    } else {
                        b.max()[axis] == p[axis] + 1
                    }
                };
                bricks.iter().enumerate().any(|(i, b)| i != but && within(b) && against(b))
            };
            for (i, (brick, bits)) in bricks.iter().zip(seen(&bricks)).enumerate() {
                for side in 0..6u8 {
                    let (axis, high) = ((side / 2) as usize, side % 2 == 1);
                    let (mut lo, mut hi) = (brick.min, brick.max());
                    (lo[axis], hi[axis]) =
                        if high { (hi[axis], hi[axis] + 1) } else { (lo[axis] - 1, lo[axis]) };
                    let cells = (lo[0]..hi[0]).flat_map(|x| {
                        (lo[1]..hi[1]).flat_map(move |y| (lo[2]..hi[2]).map(move |z| [x, y, z]))
                    });
                    let hidden = cells.into_iter().all(|cell| holds(cell, i, axis, high));
                    assert_eq!(bits >> side & 1 == 0, hidden, "brick {i} side {side}");
                }
            }
        }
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

        let glass = Brick {
            material: crate::brick::SEE_THROUGH[0],
            colour: [0, 0, 255, 100],
            ..cube([0, 0, 1], [4, 4, 1])
        };
        let bits = seen(&[floor, glass]);
        assert_eq!(bits[0] >> 5 & 1, 1, "the floor's top, under glass");
        assert_eq!(bits[1] >> 4 & 1, 0, "the glass's underside, on the floor");
        // A glowing brick keeps its intensity in its alpha, and is solid.
        let glow = Brick { material: crate::brick::GLOW, ..glass };
        assert_eq!(seen(&[floor, glow])[0] >> 5 & 1, 0, "the floor's top, under glow");
        // A hologram is seen through at every intensity, alpha 255 too, and
        // hides only the sides of other hologram bricks against it.
        let hologram = Brick { material: crate::brick::HOLOGRAM, colour: [9; 4], ..glass };
        let above = Brick { min: [0, 0, 2], ..hologram };
        let bits = seen(&[floor, hologram, above]);
        assert_eq!(bits[0] >> 5 & 1, 1, "the floor's top, under a hologram");
        assert_eq!(bits[1] >> 4 & 1, 0, "the hologram's underside, on the floor");
        assert_eq!(bits[1] >> 5 & 1, 0, "the hologram's top, under another");
        assert_eq!(bits[2] >> 4 & 1, 0, "the other's underside, on it");
    }
}
