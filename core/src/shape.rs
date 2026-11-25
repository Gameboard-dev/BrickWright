//! The shapes a brick can have, as corner masks.
//!
//! A brick is a box. Its shape is an 8-bit mask of the box's corners: bit `c`
//! stands for the corner at x = bit 0 of `c`, y = bit 1, z = bit 2, so corner
//! 0 is the low corner and corner 7 the high one. The solid is the convex hull
//! of the corners in the mask. The same mask describes a stretched brick,
//! since stretching a box moves its corners and nothing else.
//!
//! One shape is not a hull: the inner corner, a box less a hip, the valley
//! where two slopes meet. Its mask is the three corners that the missing hip
//! does not touch. No hull has fewer than four corners, so no other shape can
//! have that mask.
//!
//! Every face of every shape is a triangle or a quadrilateral whose points
//! are corners of the box, because a plane holds at most four corners of a
//! cube. That is why a face is stored as four corner numbers and nothing
//! else, and why the renderer needs no mesh per shape.

use std::sync::OnceLock;

pub type Mask = u8;

/// The whole box.
pub const CUBE: Mask = 0xff;

/// The `side` of a face that lies on no side of the box.
pub const SLOPE: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 8 corners.
    Cube,
    /// 6 corners; the missing two share an edge.
    Ramp,
    /// 4 corners: one and its three neighbours.
    Tet,
    /// 7 corners: the box with one corner cut off.
    Cut,
    /// 5 corners: one whole side and one corner of the opposite side.
    Hip,
    /// A box less a hip. Not a hull: see the top of this file.
    Inner,
    /// 5 corners: a right triangle of one side and the two corners above its
    /// long edge.
    HalfOuter,
    /// 4 corners: that triangle and the corner above one end of its long edge.
    HalfInner,
    /// The mirror image of [`Kind::HalfInner`], which no turn gives.
    HalfInnerInv,
}

/// Each kind in the pose that the others are turns of.
const CANONICAL: [(Kind, Mask); 9] = [
    (Kind::Cube, 0xff),
    (Kind::Ramp, 0x77),
    (Kind::Tet, 0x17),
    (Kind::Cut, 0x7f),
    (Kind::Hip, 0x1f),
    (Kind::Inner, 0x07),
    (Kind::HalfOuter, 0x67),
    (Kind::HalfInner, 0x47),
    (Kind::HalfInnerInv, 0x27),
];

/// The faces of the canonical inner corner, the solid min(x, y) + z <= 1,
/// each as a mask of its corners: the floor, the two whole walls, the two
/// triangular walls, and the two slopes of the valley.
const INNER_FACES: [Mask; 7] = [0x0f, 0x55, 0x33, 0x2a, 0x4c, 0x58, 0x38];
/// A point inside the canonical inner corner.
const INNER_INSIDE: [f32; 3] = [0.25, 0.25, 0.25];

/// One flat face of a shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    /// Its corners in triangle-strip order, anticlockwise seen from outside.
    /// A triangle repeats its last corner, which makes the strip's second
    /// triangle empty.
    pub strip: [u8; 4],
    /// The side of the box it lies on: 2 * axis, plus 1 for the high side.
    /// [`SLOPE`] if it lies on none.
    pub side: u8,
    /// Whether it is the whole of that side.
    pub full: bool,
}

/// A shape: what a mask means.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub kind: Kind,
    faces: [Face; 7],
    len: u8,
    /// Bit `s` is set where the shape fills side `s` of its box entirely.
    pub full_sides: u8,
    /// Bit `s` is set where the shape has a face on side `s`; bit [`SLOPE`]
    /// where it has a sloped face.
    pub sides: u8,
}

impl Shape {
    pub fn faces(&self) -> &[Face] {
        &self.faces[..self.len as usize]
    }
}

/// What a mask means, or `None` if no brick has those corners.
pub fn shape(mask: Mask) -> Option<&'static Shape> {
    // Built once and never changed, so sharing it between threads and tests
    // is safe. 256 entries cost less than working a shape out per brick.
    static TABLE: OnceLock<Box<[Option<Shape>; 256]>> = OnceLock::new();
    TABLE.get_or_init(table)[mask as usize].as_ref()
}

fn table() -> Box<[Option<Shape>; 256]> {
    let mut out = Box::new([None; 256]);
    for (kind, mask) in CANONICAL {
        let faces: Vec<Face> = match kind {
            Kind::Inner => INNER_FACES.iter().map(|&f| ordered(f, INNER_INSIDE)).collect(),
            _ => hull(mask).into_iter().map(|f| ordered(f, middle(mask))).collect(),
        };
        for turn in turns() {
            let turned =
                (0..8).filter(|c| mask >> c & 1 == 1).fold(0, |m, c: usize| m | 1 << turn[c]);
            let mut shape = Shape { kind, faces: [faces[0]; 7], len: 0, full_sides: 0, sides: 0 };
            for face in &faces {
                let face = Face::of(face.strip.map(|c| turn[c as usize]));
                shape.faces[shape.len as usize] = face;
                shape.len += 1;
                shape.sides |= 1 << face.side;
                shape.full_sides |= (face.full as u8) << face.side;
            }
            out[turned as usize] = Some(shape);
        }
    }
    out
}

fn point(corner: u8) -> [i32; 3] {
    [0, 1, 2].map(|a| (corner >> a & 1) as i32)
}

fn sub(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [i32; 3], b: [i32; 3]) -> i32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn corners(mask: Mask) -> Vec<u8> {
    (0..8).filter(|c| mask >> c & 1 == 1).collect()
}

/// The 24 turns of a cube, each as where it sends every corner. A turn is a
/// reordering of the axes with some of them reversed; it is a turn, and not
/// a mirror image, when the reordering's parity matches the number reversed.
fn turns() -> Vec<[u8; 8]> {
    const ORDERS: [([usize; 3], bool); 6] = [
        ([0, 1, 2], false),
        ([1, 2, 0], false),
        ([2, 0, 1], false),
        ([0, 2, 1], true),
        ([2, 1, 0], true),
        ([1, 0, 2], true),
    ];
    let mut out = Vec::new();
    for (order, odd) in ORDERS {
        for reversed in 0..8u8 {
            if (reversed.count_ones() % 2 == 1) != odd {
                continue;
            }
            out.push(std::array::from_fn(|c| {
                (0..3).fold(0, |to, a| to | ((c as u8 >> order[a] ^ reversed >> a) & 1) << a)
            }));
        }
    }
    out
}

/// The faces of the convex hull of a mask's corners, each as a mask. With at
/// most eight points, trying every plane through three of them is the
/// simplest method that is plainly right.
fn hull(mask: Mask) -> Vec<Mask> {
    let held = corners(mask);
    let mut faces: Vec<Mask> = Vec::new();
    for (i, &a) in held.iter().enumerate() {
        for (j, &b) in held.iter().enumerate().skip(i + 1) {
            for &c in &held[j + 1..] {
                let normal = cross(sub(point(b), point(a)), sub(point(c), point(a)));
                let side = |p: u8| dot(normal, sub(point(p), point(a)));
                let one_sided =
                    held.iter().all(|&p| side(p) <= 0) || held.iter().all(|&p| side(p) >= 0);
                if normal == [0; 3] || !one_sided {
                    continue;
                }
                let face = held.iter().filter(|&&p| side(p) == 0).fold(0, |m, &p| m | 1 << p);
                if !faces.contains(&face) {
                    faces.push(face);
                }
            }
        }
    }
    faces
}

/// The middle of a mask's corners: a point inside their hull.
fn middle(mask: Mask) -> [f32; 3] {
    let held = corners(mask);
    [0, 1, 2].map(|a| held.iter().map(|&c| point(c)[a] as f32).sum::<f32>() / held.len() as f32)
}

/// A face's corners put in strip order, facing away from `inside`.
fn ordered(face: Mask, inside: [f32; 3]) -> Face {
    let c = corners(face);
    let p = |i: usize| point(c[i]);
    // Walk the corners round the face's edge. A triangle's corners are
    // already in such an order. Of the three ways to walk a quadrilateral
    // from its first corner, one does not cross itself: the one where every
    // turn is the same way.
    let mut ring: Vec<usize> = (0..c.len()).collect();
    if c.len() == 4 {
        for order in [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 1, 3]] {
            let bend = |i: usize| {
                let [a, b, d] = [0, 1, 2].map(|k| p(order[(i + k) % 4]));
                cross(sub(b, a), sub(d, b))
            };
            if (1..4).all(|i| dot(bend(0), bend(i)) > 0) {
                ring = order.to_vec();
            }
        }
    }
    let normal = cross(sub(p(ring[1]), p(ring[0])), sub(p(ring[2]), p(ring[0])));
    let out: f32 = (0..3).map(|a| normal[a] as f32 * (p(ring[0])[a] as f32 - inside[a])).sum();
    if out < 0.0 {
        ring.reverse();
    }
    // A strip draws corners 0 1 2 and then 2 1 3, so a ring a b c d is the
    // strip a b d c.
    let at = |i: usize| c[ring[i]];
    Face::of(if c.len() == 4 { [at(0), at(1), at(3), at(2)] } else { [at(0), at(1), at(2), at(2)] })
}

impl Face {
    fn of(strip: [u8; 4]) -> Face {
        let side =
            (0..6u8).find(|s| strip.iter().all(|c| c >> (s / 2) & 1 == s % 2)).unwrap_or(SLOPE);
        Face { strip, side, full: side != SLOPE && strip[2] != strip[3] }
    }

    /// Its triangles, as corners.
    pub fn triangles(&self) -> impl Iterator<Item = [u8; 3]> {
        let s = self.strip;
        [[s[0], s[1], s[2]], [s[2], s[1], s[3]]]
            .into_iter()
            .filter(|t| t[1] != t[2] && t[0] != t[2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<(Mask, &'static Shape)> {
        (0..=255).filter_map(|m| shape(m).map(|s| (m, s))).collect()
    }

    #[test]
    fn each_kind_has_its_poses() {
        let count = |kind| all().iter().filter(|(_, s)| s.kind == kind).count();
        let expected = [
            (Kind::Cube, 1),
            (Kind::Ramp, 12),
            (Kind::Tet, 8),
            (Kind::Cut, 8),
            (Kind::Hip, 24),
            (Kind::Inner, 24),
            (Kind::HalfOuter, 24),
            (Kind::HalfInner, 12),
            (Kind::HalfInnerInv, 12),
        ];
        for (kind, poses) in expected {
            assert_eq!(count(kind), poses, "{kind:?}");
        }
        assert_eq!(all().len(), 125);
    }

    /// Six times the volume of a shape, from its faces alone (the divergence
    /// theorem). It is right only if every face looks outward.
    fn volume6(shape: &Shape) -> i32 {
        shape
            .faces()
            .iter()
            .flat_map(Face::triangles)
            .map(|[a, b, c]| dot(point(a), cross(point(b), point(c))))
            .sum()
    }

    #[test]
    fn every_shape_is_closed_and_faces_outward() {
        for (mask, shape) in all() {
            // Closed: every edge of a triangle is walked the other way by
            // exactly one other triangle.
            let edges: Vec<(u8, u8)> = shape
                .faces()
                .iter()
                .flat_map(Face::triangles)
                .flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
                .collect();
            for &(a, b) in &edges {
                assert_eq!(edges.iter().filter(|&&e| e == (b, a)).count(), 1, "mask {mask:#04x}");
                assert_eq!(edges.iter().filter(|&&e| e == (a, b)).count(), 1, "mask {mask:#04x}");
            }
            let expected = match shape.kind {
                Kind::Cube => 6,
                Kind::Ramp => 3,
                Kind::Tet | Kind::HalfInner | Kind::HalfInnerInv => 1,
                Kind::Cut => 5,
                Kind::Hip | Kind::HalfOuter => 2,
                Kind::Inner => 4,
            };
            assert_eq!(volume6(shape), expected, "mask {mask:#04x} {:?}", shape.kind);
        }
    }

    #[test]
    fn sides_are_what_the_faces_say() {
        let cube = shape(CUBE).unwrap();
        assert_eq!((cube.full_sides, cube.sides), (0x3f, 0x3f));
        // The canonical ramp is solid where x + y <= 1: whole on its low x
        // and low y sides, triangles below and above, and one slope.
        let ramp = shape(0x77).unwrap();
        assert_eq!(ramp.full_sides, 0b00_0101);
        assert_eq!(ramp.sides, 0b111_0101);
    }
}
