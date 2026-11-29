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
//!
//! The shapes are the game's micro wedge bricks. Each kind is listed once,
//! in the pose the game makes it in, and its other poses are that pose turned
//! by the game's 24 orientations ([`ORIENTATIONS`]). So the table that draws
//! a shape also says how to write it to the game.

use std::sync::OnceLock;

pub type Mask = u8;

/// The whole box.
pub const CUBE: Mask = 0xff;

/// The `side` of a face that lies on no side of the box.
pub const SLOPE: u8 = 6;

/// The two axes across `axis`, in turn after it: y and z across x, z and x
/// across y, x and y across z. A rectangle in a plane across `axis` is
/// given on these, in this order.
pub const fn across(axis: usize) -> (usize, usize) {
    ((axis + 1) % 3, (axis + 2) % 3)
}

/// Side `side` of a box, numbered 2 * axis plus 1 for the high side: its
/// axis, whether it is the high side, and the two axes [`across`] it.
pub const fn axes_of(side: u8) -> (usize, bool, usize, usize) {
    let axis = (side / 2) as usize;
    let (u, v) = across(axis);
    (axis, side % 2 == 1, u, v)
}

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

/// Each kind in the pose the game makes it in, unturned.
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
/// The canonical inner corner as two ramps that overlap: x + z <= 1 and
/// y + z <= 1.
const INNER_PARTS: [Mask; 2] = [0x5f, 0x3f];

/// One of the game's 24 ways to turn a brick. A vector `l` in the brick's own
/// frame points in the world along `world[i] = l[axis[i]]`, negated where
/// bit `i` of `flip` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orientation {
    pub axis: [u8; 3],
    pub flip: u8,
}

const fn o(axis: [u8; 3], flip: u8) -> Orientation {
    Orientation { axis, flip }
}

/// The game's orientations, indexed by its own number for each: the
/// direction the brick's top faces (X+, X-, Y+, Y-, Z+, Z-) times four, plus
/// the quarter turns about that direction. The comments give the world
/// vector of a local (x, y, z). The game's files store this number, so the
/// table must not be reordered.
pub const ORIENTATIONS: [Orientation; 24] = [
    o([2, 1, 0], 0b010), // 0  X+   0: ( z, -y,  x)
    o([2, 0, 1], 0b110), // 1  X+  90: ( z, -x, -y)
    o([2, 1, 0], 0b100), // 2  X+ 180: ( z,  y, -x)
    o([2, 0, 1], 0b000), // 3  X+ 270: ( z,  x,  y)
    o([2, 1, 0], 0b001), // 4  X-   0: (-z,  y,  x)
    o([2, 0, 1], 0b101), // 5  X-  90: (-z,  x, -y)
    o([2, 1, 0], 0b111), // 6  X- 180: (-z, -y, -x)
    o([2, 0, 1], 0b011), // 7  X- 270: (-z, -x,  y)
    o([1, 2, 0], 0b000), // 8  Y+   0: ( y,  z,  x)
    o([0, 2, 1], 0b100), // 9  Y+  90: ( x,  z, -y)
    o([1, 2, 0], 0b101), // 10 Y+ 180: (-y,  z, -x)
    o([0, 2, 1], 0b001), // 11 Y+ 270: (-x,  z,  y)
    o([1, 2, 0], 0b011), // 12 Y-   0: (-y, -z,  x)
    o([0, 2, 1], 0b111), // 13 Y-  90: (-x, -z, -y)
    o([1, 2, 0], 0b110), // 14 Y- 180: ( y, -z, -x)
    o([0, 2, 1], 0b010), // 15 Y- 270: ( x, -z,  y)
    o([0, 1, 2], 0b000), // 16 Z+   0: ( x,  y,  z)
    o([1, 0, 2], 0b001), // 17 Z+  90: (-y,  x,  z)
    o([0, 1, 2], 0b011), // 18 Z+ 180: (-x, -y,  z)
    o([1, 0, 2], 0b010), // 19 Z+ 270: ( y, -x,  z)
    o([0, 1, 2], 0b101), // 20 Z-   0: (-x,  y, -z)
    o([1, 0, 2], 0b100), // 21 Z-  90: ( y,  x, -z)
    o([0, 1, 2], 0b110), // 22 Z- 180: ( x, -y, -z)
    o([1, 0, 2], 0b111), // 23 Z- 270: (-y, -x, -z)
];

/// The orientation that turns nothing: Z+, no quarter turns.
pub const UPRIGHT: u8 = 16;

/// The orientation that is a quarter turn about x, y or z: the turn that
/// takes y towards z, z towards x, or x towards y.
pub const fn quarter(axis: usize) -> u8 {
    [15, 2, 17][axis % 3]
}

/// The one orientation that does what `first` and then `then` do together.
pub fn compose(first: u8, then: u8) -> u8 {
    let (a, b) = (ORIENTATIONS[first as usize % 24], ORIENTATIONS[then as usize % 24]);
    let axis = [0, 1, 2].map(|i| a.axis[b.axis[i] as usize]);
    let flip = (0..3).fold(0u8, |n, i| n | ((b.flip >> i & 1) ^ (a.flip >> b.axis[i] & 1)) << i);
    let found = ORIENTATIONS.iter().position(|o| o.axis == axis && o.flip == flip);
    found.expect("the orientations are closed under composition") as u8
}

impl Orientation {
    /// Where a corner of the brick's own box is in the world's.
    fn corner(self, corner: u8) -> u8 {
        (0..3).fold(0, |to, i| to | ((corner >> self.axis[i] ^ self.flip >> i) & 1) << i)
    }

    /// A mask of the brick's own corners as the world's.
    pub fn mask(self, mask: Mask) -> Mask {
        corners(mask).iter().fold(0, |m, &c| m | 1 << self.corner(c))
    }

    /// A stretch of an axis of the brick's own frame, from `low` to `high`,
    /// as the stretch of the world's axis `i` it turns into. A flipped axis
    /// runs the other way, so its ends change places and signs.
    pub fn stretch(self, i: usize, low: [i32; 3], high: [i32; 3]) -> (i32, i32) {
        let a = self.axis[i] as usize;
        if self.flip >> i & 1 == 1 {
            (-high[a], -low[a])
        } else {
            (low[a], high[a])
        }
    }

    /// A size along the world's axes as the size in the brick's own frame.
    pub fn local_size<T: Copy + Default>(self, world: [T; 3]) -> [T; 3] {
        let mut local = [T::default(); 3];
        for i in 0..3 {
            local[self.axis[i] as usize] = world[i];
        }
        local
    }
}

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
    /// The game's orientation (an index into [`ORIENTATIONS`]) that turns the
    /// kind's own pose into this one. Where several do, the most upright.
    pub orientation: u8,
    faces: [Face; 7],
    len: u8,
    /// Bit `s` is set where the shape fills side `s` of its box entirely.
    pub full_sides: u8,
    /// Bit `s` is set where the shape has a face on side `s`; bit [`SLOPE`]
    /// where it has a sloped face.
    pub sides: u8,
    /// Hulls whose union is the solid: the mask itself twice for a hull, two
    /// ramps for an inner corner.
    pub parts: [Mask; 2],
}

impl Shape {
    pub fn faces(&self) -> &[Face] {
        &self.faces[..self.len as usize]
    }

    /// Six times the share of its box that the shape fills, from its faces
    /// alone (the divergence theorem). It is right only if every face
    /// looks outward.
    /// https://en.wikipedia.org/wiki/Divergence_theorem
    pub fn volume6(&self) -> i32 {
        let triangles = self.faces().iter().flat_map(Face::triangles);
        triangles.map(|[a, b, c]| dot(point(a), cross(point(b), point(c)))).sum()
    }

    /// Whether a point of the box, each coordinate from 0 to `ext`, is in
    /// the solid or on its surface. Exact: all the arithmetic is whole
    /// numbers, so the answer for a point on a face does not depend on
    /// rounding.
    pub fn holds(&self, ext: [i64; 3], p: [i64; 3]) -> bool {
        self.parts.iter().any(|&part| {
            // A point is in a hull if it is behind every face. The two parts
            // of an inner corner are shapes themselves, and are hulls.
            let hull = if self.parts[0] == self.parts[1] {
                self
            } else {
                shape(part).expect("an inner corner's parts are ramps")
            };
            hull.faces().iter().all(|face| {
                let at = |i: usize| {
                    let c = point(face.strip[i]);
                    [c[0] as i64 * ext[0], c[1] as i64 * ext[1], c[2] as i64 * ext[2]]
                };
                let (a, b, c) = (at(0), at(1), at(2));
                let (u, v) = (sub(b, a), sub(c, a));
                let normal = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let d = sub(p, a);
                normal[0] * d[0] + normal[1] * d[1] + normal[2] * d[2] <= 0
            })
        })
    }
}

/// What a mask means, or `None` if no brick has those corners.
pub fn shape(mask: Mask) -> Option<&'static Shape> {
    // Built once and never changed, so sharing it between threads and tests
    // is safe. 256 entries cost less than working a shape out per brick.
    static TABLE: OnceLock<Box<[Option<Shape>; 256]>> = OnceLock::new();
    TABLE.get_or_init(table)[mask as usize].as_ref()
}

/// Whether a brick of this shape is the same all the way along an axis, so
/// that cut across that axis it is two bricks of the shape.
pub fn runs_along(mask: Mask, axis: usize) -> bool {
    (0..8u8).all(|c| mask >> c & 1 == mask >> (c ^ 1 << axis) & 1)
}

/// The bricks that fill a box of which the corners in `mask` are in a
/// solid, the solid's surface being flat between them.
///
/// Where a brick has those corners, it is that brick. Where none has, the
/// box is at the bottom of a dip or the top of a ridge of the surface, or
/// a thin sheet of the solid crosses it: two bricks then have the corners
/// between them, meeting along an edge or a face and nowhere else. Where
/// the corners are all on one side of the box there is nothing to fill.
pub fn pieces(mask: Mask) -> &'static [Mask] {
    static TABLE: OnceLock<Vec<Vec<Mask>>> = OnceLock::new();
    &TABLE.get_or_init(|| (0..=255).map(filling).collect())[mask as usize]
}

/// What [`pieces`] keeps for each mask: the bricks that have exactly its
/// corners, or failing that the bricks of the nearest mask that some
/// have.
///
/// A thin sheet can cross a box so that no bricks have its corners: a
/// corner of the top over a missing corner of the bottom, say. The box is
/// then filled as if the corners under its top ones, or over its bottom
/// ones, were in the solid too, whichever is less. That is a little more
/// than the sheet, and leaves no hole in it.
fn filling(mask: Mask) -> Vec<Mask> {
    let exact = exactly(mask);
    if !exact.is_empty() || !roomy(mask) {
        return exact;
    }
    let volume = |bricks: &Vec<Mask>| -> i32 {
        bricks.iter().map(|brick| shape(*brick).map_or(0, Shape::volume6)).sum()
    };
    // With every lower corner, or with every upper one.
    let fuller = [mask | 0x0f, mask | 0xf0].map(exactly);
    let filled = fuller.into_iter().filter(|bricks| !bricks.is_empty());
    filled.min_by_key(volume).unwrap_or_default()
}

/// Whether the corners of `mask` have room between them: they are not all
/// in one plane. Some four of them are then the corners of a solid.
fn roomy(mask: Mask) -> bool {
    let on: Vec<[i32; 3]> = (0..8).filter(|c| mask >> c & 1 == 1).map(point).collect();
    let from = |p: [i32; 3]| sub(p.map(i64::from), on[0].map(i64::from));
    let pairs = (1..on.len()).flat_map(|b| (b + 1..on.len()).map(move |c| (b, c)));
    pairs.into_iter().any(|(b, c)| {
        let (u, v) = (from(on[b]), from(on[c]));
        let normal =
            [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        on.iter().any(|d| (0..3).map(|a| normal[a] * from(*d)[a]).sum::<i64>() != 0)
    })
}

/// The bricks that have exactly the corners of `mask` between them.
fn exactly(mask: Mask) -> Vec<Mask> {
    // The corners of each side of the box. An inner corner is written as
    // three corners of one side, which here are corners with nothing
    // between them.
    const SIDES: [Mask; 6] = [0x0f, 0xf0, 0x55, 0xaa, 0x33, 0xcc];
    let flat = |mask: Mask| SIDES.iter().any(|side| mask & side == mask);
    let hull = |mask: Mask| !flat(mask) && shape(mask).is_some();
    if flat(mask) {
        return Vec::new();
    }
    if hull(mask) {
        return vec![mask];
    }
    // Whether two shapes have no point inside both: looked for at points
    // that are on no face of any brick, so that two bricks which only
    // touch are apart. A face lies where a sum or a difference of
    // coordinates is nothing or the box's size, here 32; these points are
    // 1, 2 and 4 past a multiple of 8 along x, y and z, and no such sum or
    // difference of those is a multiple of 8.
    let apart = |a: Mask, b: Mask| {
        let (a, b) = (shape(a).expect("a hull"), shape(b).expect("a hull"));
        let along = |first: i64| (first..32).step_by(8);
        let points =
            along(1).flat_map(|x| along(2).flat_map(move |y| along(4).map(move |z| [x, y, z])));
        points.into_iter().all(|p| !(a.holds([32; 3], p) && b.holds([32; 3], p)))
    };
    // The first of a pair is less than the second, so it stops short of
    // 255: past it there is no second, and 255 + 1 is not a byte.
    let pairs = (1..255u8).flat_map(|a| (a + 1..=255).map(move |b| (a, b)));
    let fit = |&(a, b): &(Mask, Mask)| {
        a | b == mask && hull(a) && hull(b) && (a & b).count_ones() >= 2 && apart(a, b)
    };
    // A box can often be split two ways. Seen from above, its corners are
    // alike across one of its diagonals wherever the solid is one turned
    // round an axis: the split that is alike across that diagonal too is
    // taken, so that a box and its mirror image are split as mirror
    // images.
    let across = |mask: Mask, pairs: [(u8, u8); 2]| {
        let bit = |c: u8| mask >> c & 1;
        pairs
            .into_iter()
            .fold(mask, |mask, (a, b)| mask & !(1 << a | 1 << b) | bit(a) << b | bit(b) << a)
    };
    let diagonals = [[(1, 2), (5, 6)], [(0, 3), (4, 7)]];
    let alike = |&(a, b): &(Mask, Mask)| {
        diagonals.into_iter().any(|swap| {
            across(mask, swap) == mask && (across(a, swap), across(b, swap)) == (b, a)
                || (across(mask, swap) == mask && across(a, swap) == a && across(b, swap) == b)
        })
    };
    let fitting: Vec<(Mask, Mask)> = pairs.into_iter().filter(fit).collect();
    let chosen = fitting.iter().find(|pair| alike(pair)).or(fitting.first());
    chosen.map_or(Vec::new(), |&(a, b)| vec![a, b])
}

/// The shape that is its box less the shape of `mask`, where that is a
/// brick's shape too: a ramp for a ramp, a box less a corner for a corner,
/// an inner corner for a hip, and each the other way.
pub fn rest(mask: Mask) -> Option<Mask> {
    let whole = shape(mask)?;
    // What is left keeps the corners the shape has not, and shares the
    // corners of its sloped faces. A hip and an inner corner are each
    // written as the corners the other does not touch.
    let slopes = whole.faces().iter().filter(|face| face.side == SLOPE);
    let shared = slopes.flat_map(|face| face.strip).fold(0, |shared, c| shared | 1 << c);
    match whole.kind {
        Kind::Ramp | Kind::Tet | Kind::Cut => Some(!mask | shared),
        Kind::Hip | Kind::Inner => Some(!mask),
        _ => None,
    }
}

fn table() -> Box<[Option<Shape>; 256]> {
    // Upright orientations are tried last, so that they are the ones kept
    // where several give the same pose: a cube is then always written Z+.
    let order = (0..24u8).map(|n| (n + UPRIGHT) % 24).rev();
    let mut out = Box::new([None; 256]);
    for (kind, mask) in CANONICAL {
        let (faces, parts): (Vec<Face>, [Mask; 2]) = match kind {
            Kind::Inner => {
                (INNER_FACES.iter().map(|&f| ordered(f, INNER_INSIDE)).collect(), INNER_PARTS)
            }
            _ => (hull(mask).into_iter().map(|f| ordered(f, middle(mask))).collect(), [mask; 2]),
        };
        for orientation in order.clone() {
            let turn = ORIENTATIONS[orientation as usize];
            let mut shape = Shape {
                kind,
                orientation,
                faces: [faces[0]; 7],
                len: 0,
                full_sides: 0,
                sides: 0,
                parts: parts.map(|part| turn.mask(part)),
            };
            for face in &faces {
                let face = Face::of(face.strip.map(|c| turn.corner(c)));
                shape.faces[shape.len as usize] = face;
                shape.len += 1;
                shape.sides |= 1 << face.side;
                shape.full_sides |= (face.full as u8) << face.side;
            }
            let slot: &mut Option<Shape> = &mut out[turn.mask(mask) as usize];
            assert!(slot.is_none_or(|other| other.kind == kind), "two kinds share a mask");
            *slot = Some(shape);
        }
    }
    out
}

fn point(corner: u8) -> [i32; 3] {
    [0, 1, 2].map(|a| (corner >> a & 1) as i32)
}

fn sub<T: std::ops::Sub<Output = T> + Copy>(a: [T; 3], b: [T; 3]) -> [T; 3] {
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

    #[test]
    fn a_shape_is_its_kind_turned_by_its_orientation() {
        for (mask, shape) in all() {
            let canonical = CANONICAL.iter().find(|(kind, _)| *kind == shape.kind).unwrap().1;
            let turn = ORIENTATIONS[shape.orientation as usize];
            assert_eq!(turn.mask(canonical), mask);
            // A size in the brick's own frame, carried to the world, is the
            // brick's size there.
            let local = turn.local_size([2, 3, 4]);
            assert_eq!([0, 1, 2].map(|i| local[turn.axis[i] as usize]), [2, 3, 4]);
        }
        assert_eq!(shape(CUBE).unwrap().orientation, UPRIGHT);
        assert_eq!(shape(0x77).unwrap().orientation, UPRIGHT, "the game's own pose is upright");
    }

    fn volume6(shape: &Shape) -> i32 {
        shape.volume6()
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

    /// `holds` agrees with the faces: counting the points of a fine lattice
    /// it holds gives the volume the faces enclose.
    #[test]
    fn what_a_shape_holds_has_its_volume() {
        let n = 12i64;
        for (mask, shape) in all() {
            // Lattice points at odd places of a box 2n across: none lies on
            // a side of the box.
            let odd = || (0..n).map(|k| 2 * k + 1);
            let held = odd()
                .flat_map(|x| odd().flat_map(move |y| odd().map(move |z| [x, y, z])))
                .filter(|&p| shape.holds([2 * n; 3], p))
                .count() as f64;
            let share = held / (n * n * n) as f64;
            let expected = volume6(shape) as f64 / 6.0;
            assert!(
                (share - expected).abs() < 0.06,
                "mask {mask:#04x}: {share} against {expected}"
            );
        }
    }

    #[test]
    fn four_quarter_turns_come_back_and_turns_compose() {
        for axis in 0..3 {
            let four = (0..4).fold(UPRIGHT, |o, _| compose(o, quarter(axis)));
            assert_eq!(four, UPRIGHT, "axis {axis}");
            assert_ne!(compose(UPRIGHT, quarter(axis)), UPRIGHT);
        }
        // Composing orientations is composing what they do to masks.
        for first in 0..24u8 {
            for then in [quarter(0), quarter(1), quarter(2), 7, 20] {
                let both = ORIENTATIONS[compose(first, then) as usize];
                let (a, b) = (ORIENTATIONS[first as usize], ORIENTATIONS[then as usize]);
                assert_eq!(both.mask(0x17), b.mask(a.mask(0x17)), "{first} then {then}");
            }
        }
        // A quarter turn about z takes the box from x 2..5 to y 2..5.
        let z = ORIENTATIONS[quarter(2) as usize];
        assert_eq!(z.stretch(1, [2, 0, 0], [5, 1, 1]), (2, 5));
        assert_eq!(z.stretch(0, [2, 0, 0], [5, 1, 1]), (-1, 0));
    }

    /// A shape and the rest of its box fill the box between them, and the
    /// rest of the rest is the shape.
    #[test]
    fn a_shape_and_the_rest_of_its_box_make_the_box() {
        let mut found = 0;
        for (mask, whole) in all() {
            let Some(left) = rest(mask) else { continue };
            let left_shape = shape(left).unwrap_or_else(|| panic!("mask {mask:#04x}"));
            assert_eq!(volume6(whole) + volume6(left_shape), 6, "mask {mask:#04x}");
            assert_eq!(rest(left), Some(mask), "mask {mask:#04x}");
            // No point is in neither.
            let odd = || (0..6i64).map(|k| 2 * k + 1);
            for p in odd().flat_map(|x| odd().flat_map(move |y| odd().map(move |z| [x, y, z]))) {
                assert!(whole.holds([12; 3], p) || left_shape.holds([12; 3], p));
            }
            found += 1;
        }
        assert_eq!(found, 12 + 8 + 8 + 24 + 24);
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

    /// A solid turned round an axis gives a box corners alike on the two
    /// that are as far from the axis. Every such pattern with room
    /// between its corners is filled, so a wall has no hole in it.
    #[test]
    fn corners_with_room_between_them_are_filled() {
        let turned = (0..64u8).map(|bits| {
            let on = |bit: u8| (bits >> bit & 1) as Mask;
            on(0)
                | on(1) << 1
                | on(1) << 2
                | on(2) << 3
                | on(3) << 4
                | on(4) << 5
                | on(4) << 6
                | on(5) << 7
        });
        let open: Vec<Mask> = turned.filter(|m| roomy(*m) && pieces(*m).is_empty()).collect();
        assert!(open.is_empty(), "{} unfilled: {:02x?}", open.len(), open);
    }
}
