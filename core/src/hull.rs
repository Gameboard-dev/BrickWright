//! Whether two bricks' solids share space, exactly.
//!
//! A brick is the part of its box that its shape keeps (see
//! [`crate::shape`]): one convex hull of the box's corners, or two for an
//! inner corner. Two convex solids share no space exactly when a plane
//! lies between them, each on its own side of it or on it. For two
//! polyhedra, where there is such a plane there is one that faces along a
//! face's normal of one of them, or along the cross product of an edge of
//! each, so those are the only directions tried: the separating axis test.
//! <https://en.wikipedia.org/wiki/Hyperplane_separation_theorem>
//!
//! The arithmetic is whole numbers. Every corner is on the lattice, so each
//! normal and each projection is exact, and two sloped faces that lie flush
//! on one plane touch without sharing space. That is how the game judges
//! two bricks of one grid: two ramps may fill one box between them, flipped
//! one against the other, though their boxes are the same.
//!
//! Each brick's corners are taken from the first brick's low corner, so
//! that the numbers stay small. The boxes meet, so every corner is within
//! two brick sizes of that corner (a size is at most 65,535 microbricks).
//! An edge stays within its own box, so a cross product of two edges is at
//! most 2 · 65,535², about 8.6 · 10⁹, and its product with a corner at most
//! 3 · 8.6 · 10⁹ · 131,070, about 3.4 · 10¹⁵: far inside an `i64`.

use crate::brick::Brick;
use crate::shape::{self, Mask, CUBE};

type V = [i64; 3];

/// The most edges a hull of a box's corners has: the box's own twelve.
const MOST_EDGES: usize = 12;

/// The most faces a shape has.
const MOST_FACES: usize = 7;

/// One convex hull of a brick, where it stands: its corners, and the
/// directions a plane between it and another can face that it brings.
struct Hull {
    corners: [V; 8],
    corner_count: usize,
    normals: [V; MOST_FACES],
    face_count: usize,
    edges: [V; MOST_EDGES],
    edge_count: usize,
}

impl Hull {
    /// The hull of the corners in `mask` of the box from `low`, `ext` long.
    fn of(mask: Mask, low: V, ext: V) -> Hull {
        let shape = shape::shape(mask).expect("a brick's part is a shape");
        let at = |c: u8| -> V { std::array::from_fn(|a| low[a] + (c >> a & 1) as i64 * ext[a]) };
        let mut hull = Hull {
            corners: [[0; 3]; 8],
            corner_count: 0,
            normals: [[0; 3]; MOST_FACES],
            face_count: 0,
            edges: [[0; 3]; MOST_EDGES],
            edge_count: 0,
        };
        for c in (0..8u8).filter(|c| mask >> c & 1 == 1) {
            hull.corners[hull.corner_count] = at(c);
            hull.corner_count += 1;
        }
        for face in shape.faces() {
            let s = face.strip;
            hull.normals[hull.face_count] = cross(sub(at(s[1]), at(s[0])), sub(at(s[2]), at(s[0])));
            hull.face_count += 1;
            // A strip a b c d is the ring a b d c, and a triangle repeats
            // its last corner. The faces all look outward, so each edge is
            // gone round one way by one face and the other way by the
            // other: taking it only where it goes from the lower corner
            // number takes it once.
            let ring: &[u8] = if s[2] == s[3] { &[s[0], s[1], s[2]] } else { &[s[0], s[1], s[3], s[2]] };
            for (i, &from) in ring.iter().enumerate() {
                let to = ring[(i + 1) % ring.len()];
                if from < to {
                    hull.edges[hull.edge_count] = sub(at(to), at(from));
                    hull.edge_count += 1;
                }
            }
        }
        hull
    }

    fn corners(&self) -> &[V] {
        &self.corners[..self.corner_count]
    }

    fn normals(&self) -> &[V] {
        &self.normals[..self.face_count]
    }

    fn edges(&self) -> &[V] {
        &self.edges[..self.edge_count]
    }

    /// The least and greatest of its corners along `axis`.
    fn along(&self, axis: V) -> (i64, i64) {
        let along = self.corners().iter().map(|&c| dot(c, axis));
        along.fold((i64::MAX, i64::MIN), |(low, high), d| (low.min(d), high.max(d)))
    }
}

/// The hulls whose union is a brick's solid, its corners taken from
/// `origin`.
fn hulls(brick: &Brick, origin: [i32; 3]) -> impl Iterator<Item = Hull> {
    let low = std::array::from_fn(|a| brick.min[a] as i64 - origin[a] as i64);
    let ext = brick.ext.map(i64::from);
    // A mask that is no shape is never made; were it, the box is the
    // careful answer.
    let parts = shape::shape(brick.shape).map_or([CUBE; 2], |shape| shape.parts);
    let count = if parts[0] == parts[1] { 1 } else { 2 };
    parts.into_iter().take(count).map(move |part| Hull::of(part, low, ext))
}

/// Whether a plane lies between two hulls, each on its own side or on it.
fn apart(a: &Hull, b: &Hull) -> bool {
    let between = |axis: V| {
        if axis == [0; 3] {
            return false;
        }
        let ((low_a, high_a), (low_b, high_b)) = (a.along(axis), b.along(axis));
        high_a <= low_b || high_b <= low_a
    };
    a.normals().iter().chain(b.normals()).any(|&normal| between(normal))
        || a.edges().iter().any(|&e| b.edges().iter().any(|&f| between(cross(e, f))))
}

/// Whether two bricks share any space: more than a face, an edge or a
/// corner. Two whole boxes are answered from their boxes alone.
pub fn share_space(a: &Brick, b: &Brick) -> bool {
    let (high_a, high_b) = (a.max(), b.max());
    if !(0..3).all(|k| a.min[k] < high_b[k] && b.min[k] < high_a[k]) {
        return false;
    }
    if a.shape == CUBE && b.shape == CUBE {
        return true;
    }
    hulls(a, a.min).any(|hull_a| hulls(b, a.min).any(|hull_b| !apart(&hull_a, &hull_b)))
}

/// The whole microbricks by which brick `a` can be raised (or, below
/// nought, lowered) and share space with brick `b`, as ranges from the
/// first to the last, added to `met`. An inner corner is two hulls, so it
/// can add two ranges.
///
/// The directions are those of [`share_space`], and they are the same at
/// every height, since raising a hull moves its corners and not its edges.
/// Along a direction whose z is `n`, raising `a` by `d` moves its span by
/// `d · n`, so the spans overlap for `d` within an open range. The hulls
/// share space at the heights within every range, which together make
/// one range. A direction across which they never overlap leaves none.
pub fn heights_met(a: &Brick, b: &Brick, met: &mut Vec<(i64, i64)>) {
    let (high_a, high_b) = (a.max(), b.max());
    if !(0..2).all(|k| a.min[k] < high_b[k] && b.min[k] < high_a[k]) {
        return;
    }
    // Brick `a` is first set level with `b`, so that the numbers stay
    // small (see the module's notes), and its heights are counted from
    // there.
    let base = b.min[2] as i64 - a.min[2] as i64;
    let level = Brick { min: [a.min[0], a.min[1], b.min[2]], ..*a };
    if a.shape == CUBE && b.shape == CUBE {
        let height = |brick: &Brick| brick.ext[2] as i64;
        met.push((base - height(&level) + 1, base + height(b) - 1));
        return;
    }
    for hull_a in hulls(&level, b.min) {
        for hull_b in hulls(b, b.min) {
            if let Some((low, high)) = heights(&hull_a, &hull_b).filter(|(low, high)| low <= high) {
                met.push((base + low, base + high));
            }
        }
    }
}

/// The whole microbricks by which hull `a` can be raised and share space
/// with hull `b`, from the first to the last; `None` if at none.
fn heights(a: &Hull, b: &Hull) -> Option<(i64, i64)> {
    let (mut low, mut high) = (i64::MIN, i64::MAX);
    let mut range = |axis: V| {
        let ((low_a, high_a), (low_b, high_b)) = (a.along(axis), b.along(axis));
        let n = axis[2].abs();
        if n == 0 {
            // Raising moves nothing along this direction.
            return low_b < high_a && low_a < high_b;
        }
        // The spans overlap for `after < d · n < before`, the bounds read
        // with `a` raised the way the direction points.
        let (after, before) = match axis[2] > 0 {
            true => (low_b - high_a, high_b - low_a),
            false => (low_a - high_b, high_a - low_b),
        };
        low = low.max(after.div_euclid(n) + 1);
        high = high.min(-(-before).div_euclid(n) - 1);
        true
    };
    let normals = a.normals().iter().chain(b.normals()).all(|&normal| normal == [0; 3] || range(normal));
    let mut crossed =
        || a.edges().iter().all(|&e| b.edges().iter().all(|&f| cross(e, f) == [0; 3] || range(cross(e, f))));
    (normals && crossed()).then_some((low, high))
}

fn sub(a: V, b: V) -> V {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V, b: V) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mask that is a brick's shape.
    fn masks() -> impl Iterator<Item = Mask> {
        (0..=255u8).filter(|&mask| shape::shape(mask).is_some())
    }

    fn brick(min: [i32; 3], ext: [u16; 3], shape: Mask) -> Brick {
        Brick { min, ext, shape, material: 0, colour: [255; 4] }
    }

    /// Each hull's edges are each taken once: Euler's formula for a convex
    /// polyhedron, corners less edges plus faces is two, holds for every
    /// part of every shape.
    #[test]
    fn every_hull_has_each_edge_once() {
        for mask in masks() {
            for hull in hulls(&brick([0; 3], [3, 5, 7], mask), [0; 3]) {
                let (v, e, f) = (hull.corner_count as i32, hull.edge_count as i32, hull.face_count as i32);
                assert_eq!(v - e + f, 2, "mask {mask:#010b}");
            }
        }
    }

    /// In one box, a shape and what its box less it leaves share no space,
    /// flush along their slope, and each shares space with itself and with
    /// a whole box. Stretched boxes change none of that.
    #[test]
    fn a_shape_and_the_rest_of_its_box_fit_together() {
        let mut pairs = 0;
        for ext in [[1, 1, 1], [4, 2, 3], [65_535, 1, 65_535]] {
            for mask in masks() {
                let one = brick([-7, 3, 100], ext, mask);
                assert!(share_space(&one, &one), "{mask:#010b} with itself");
                assert!(share_space(&one, &brick([-7, 3, 100], ext, CUBE)), "{mask:#010b} with a box");
                if let Some(rest) = shape::rest(mask) {
                    let other = brick([-7, 3, 100], ext, rest);
                    assert!(!share_space(&one, &other), "{mask:#010b} with the rest of its box, {ext:?}");
                    assert!(!share_space(&other, &one), "the same, the other way round");
                    pairs += 1;
                }
            }
        }
        assert!(pairs > 30, "the rests were tried: {pairs}");
    }

    /// Side by side, bricks touch with a face and share nothing; moved one
    /// microbrick into each other, a whole box meets every shape.
    #[test]
    fn bricks_side_by_side_share_nothing() {
        for mask in masks() {
            let one = brick([0; 3], [2, 2, 2], mask);
            for axis in 0..3 {
                let mut min = [0; 3];
                min[axis] = 2;
                assert!(!share_space(&one, &brick(min, [2, 2, 2], CUBE)), "{mask:#010b} beside, {axis}");
            }
        }
    }

    /// The heights at which one brick, raised, meets another are those
    /// at which the brick moved that far shares space with it.
    #[test]
    fn the_heights_met_are_where_the_bricks_share_space() {
        let all: Vec<Mask> = masks().collect();
        let mut met = Vec::new();
        for &ma in &all {
            for &mb in &all {
                for (at, ext) in [([0, 0, -9], [2, 2, 3]), ([1, -1, 5], [3, 2, 2]), ([0, 1, 0], [1, 1, 4])] {
                    let a = brick(at, ext, ma);
                    let b = brick([0; 3], [2, 3, 2], mb);
                    met.clear();
                    heights_met(&a, &b, &mut met);
                    for d in -20..20 {
                        let raised = Brick { min: [at[0], at[1], at[2] + d as i32], ..a };
                        let within = met.iter().any(|&(low, high)| low <= d && d <= high);
                        assert_eq!(within, share_space(&raised, &b), "{ma:#010b} raised {d} to {mb:#010b}, {met:?}");
                    }
                }
            }
        }
    }

    /// The answer is the same as points sampled through the boxes find:
    /// a point inside both solids means they share space, and two solids
    /// that share space have such a point. Every pair of shapes is tried
    /// in one box and moved a little each way.
    #[test]
    fn the_test_agrees_with_points_inside_both() {
        // Boxes 2 microbricks on a side, measured in `scale`ths of a
        // microbrick, and points 8 of those apart. Every face of these
        // boxes lies on a plane whose coordinates, each taken once or not
        // at all, either way, add to a multiple of `scale`. The points are
        // 1, 2 and 4 past a multiple of 8 along x, y and z, and no such sum
        // of those is a multiple of 8, so no point lies on a face: a point
        // in both is inside both.
        let found = |a: &Brick, b: &Brick, scale: i64| {
            let inside = |brick: &Brick, p: [i64; 3]| {
                let shape = shape::shape(brick.shape).unwrap();
                let ext = brick.ext.map(|e| e as i64 * scale);
                let at = std::array::from_fn(|k| p[k] - brick.min[k] as i64 * scale);
                (0..3).all(|k| at[k] > 0 && at[k] < ext[k]) && shape.holds(ext, at)
            };
            let line = |axis: usize| (0..2 * scale).step_by(8).map(move |n| n + [1, 2, 4][axis]);
            line(0).any(|x| line(1).any(|y| line(2).any(|z| inside(a, [x, y, z]) && inside(b, [x, y, z]))))
        };
        let all: Vec<Mask> = masks().collect();
        let (mut both, mut thin) = (0, 0);
        for &ma in &all {
            for &mb in &all {
                for shift in [[0, 0, 0], [1, 0, 0], [0, -1, 1], [1, 1, -1]] {
                    let a = brick([0; 3], [2; 3], ma);
                    let b = brick(shift, [2; 3], mb);
                    // A quarter of a microbrick apart first; where that
                    // finds nothing in both but the test says they share
                    // space, the space can be a thin sliver between two
                    // slopes, so a 32nd apart.
                    let mut inside_both = found(&a, &b, 32);
                    if !inside_both && share_space(&a, &b) {
                        inside_both = found(&a, &b, 256);
                        thin += inside_both as usize;
                    }
                    assert_eq!(share_space(&a, &b), inside_both, "{ma:#010b} and {mb:#010b} moved {shift:?}");
                    both += inside_both as usize;
                }
            }
        }
        assert!(both > 0 && thin > 0, "{both} pairs share space, {thin} of them thinly");
        assert!(both > 0);
    }
}
