//! The pyramid: slopes from a base on the ground up to an apex. Its base
//! is a rectangle, a circle or a triangle.
//!
//! **On a rectangle** it is built by the numbered cuts of
//! [`crate::numbered`]: each axis is cut and each cut numbered, a rule
//! says from a corner's three numbers whether it is in the pyramid, and
//! each box of the cuts gets the brick whose corners are its corners in
//! the pyramid. It is exact, because the game has the brick for each part
//! of it. A slope is a ramp. A ridge, where two slopes meet, is a hip: a
//! brick with a whole foot and one corner of its top, which is a quarter
//! of a pyramid. A pyramid whose base has an even size both ways is four
//! hips and nothing else. One with an odd size has its apex over the
//! middle of a cell, so its top is one microbrick wide that way: a ramp
//! then stands between each pair of hips, and a column under the top where
//! both sizes are odd. A hollow one is the pyramid less the same pyramid
//! moved down, from the same cuts.
//!
//! **On a circle** (a cone) it is circles of lessening radius, one on
//! another, a microbrick high each: the way a cone is built in the game.
//! No brick is round, and a slope that turns all the way round has no
//! brick either, so its side is steps (see `stacked`).
//!
//! **On a triangle** its faces lean, and its ridges run, at angles no
//! brick has. Each face is on a grid of its own that lies in it (see
//! `faced`).

use super::{form, Handle, Kind};
use crate::merge::LONGEST;
use crate::numbered::{self, mirrored, Cut};
use crate::region::Region;
use crate::solid::{Frame, Part, Slab, Solid};
use crate::Brick;

const KINDS: &[&str] = &["square", "circle", "triangle"];
const CIRCLE: i64 = 1;
const TRIANGLE: i64 = 2;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// A pyramid on a rectangle, a circle or a triangle.
    Pyramid, "pyramid", cut {
        /// The shape of its base.
        kind: Kind::Choice(KINDS) => 0,
        /// Its base's size along x, in microbricks.
        width: SIZE => 24,
        /// Its base's size along y. A triangle's follows from its width.
        depth: SIZE => 24,
        /// Its height.
        height: Kind::Whole { min: 1, max: LONGEST as i64 } => 16,
        /// Whether it is only its surface, open underneath.
        hollow: Kind::Flag => 0,
    }
}

/// A level of a cone with a radius less than this is given its corners,
/// and not laid by the rule for circles.
const SMALL: f64 = 3.0;
/// The most steps a hollow pyramid on a rectangle is cut into.
const MOST_STEPS: i64 = 16;
/// The wall of a hollow pyramid on a circle or a triangle, in microbricks.
const WALL: f64 = 2.0;
/// The least a hollow pyramid on a circle or a triangle can be across,
/// and high: room for its wall and a space inside.
const HOLLOW_ACROSS: i64 = 12;
const HOLLOW_HIGH: i64 = 6;

/// Whole numbers evenly spaced from 0 to `reach`, numbered 0 to `count`.
fn spaced(reach: i64, count: i64) -> Vec<Cut> {
    // Each to the nearest microbrick: exact where `count` divides `reach`.
    (0..=count).map(|n| (((2 * n * reach + count) / (2 * count)) as i32, n as i32)).collect()
}

impl Pyramid {
    /// The lengths a pyramid on a rectangle is cut into steps along: half
    /// of each side of its base, and its height.
    fn stepped(&self) -> [i64; 3] {
        [self.width / 2, self.depth / 2, self.height]
    }

    /// How many steps the pyramid is cut into from its edge to its apex.
    /// A solid one is one step. A hollow one's wall is one step thick, and
    /// its faces are the outside's faces moved in, so its steps must fit
    /// whole microbricks along every axis: their number divides half of
    /// each base size and the height. It is the largest such number up to
    /// [`MOST_STEPS`]. More steps make a thinner wall of smaller bricks,
    /// and many more of them: sizes of 402, 402 and 201 could be cut
    /// into 201 steps, a staircase of ramps a microbrick long.
    fn steps(&self) -> i64 {
        let shared = self.stepped().into_iter().fold(0, crate::gcd);
        match self.hollow {
            0 => 1,
            _ => (1..=MOST_STEPS).rev().find(|steps| shared % steps == 0).unwrap_or(1),
        }
    }

    /// Holds the sizes to what can be built.
    ///
    /// A hollow pyramid's wall is whole steps of its slope, and sizes with
    /// no step in common have only the one step, which leaves no room
    /// inside. The outside cannot be kept and the inside made smaller: a
    /// slope with one step is one brick from edge to apex, solid under all
    /// of it. So the nearest sizes that share a step are built. A hollow
    /// cone too small for a wall and a space inside is made large enough.
    ///
    /// On a rectangle its bricks each reach from an edge of the base to
    /// its middle, and from the ground to the apex. So it is cut along x
    /// or y through its middle or not at all: a cut of a quarter or more
    /// of its size is half of it, and a lesser one none. On a triangle its
    /// faces are on grids of their own, and it is not cut. On a circle it
    /// is cut anywhere.
    pub fn settle(&mut self) {
        self.hold_cuts();
        for cut in 0..6 {
            let share = self.get(Self::CUTS + cut);
            let held = match self.kind {
                CIRCLE => share,
                TRIANGLE => 0,
                _ if cut < 4 && share >= 25 => 50,
                _ => 0,
            };
            self.set(Self::CUTS + cut, held);
        }
        match (self.kind, self.hollow != 0) {
            (TRIANGLE, _) => {
                // Its apex is over a lattice point of each face's grid
                // only if the width is even.
                self.width += self.width % 2;
                // Three equal sides: as far along y as that makes it.
                self.depth = ((self.width as f64 * 3f64.sqrt() / 2.0).round() as i64).max(2);
            }
            (CIRCLE, true) => {
                self.width = self.width.max(HOLLOW_ACROSS);
                self.depth = self.depth.max(HOLLOW_ACROSS);
                self.height = self.height.max(HOLLOW_HIGH);
            }
            (_, true) if self.steps() == 1 => {
                // The nearest lengths that share a divisor, within what
                // the settings allow. An odd size is a microbrick more
                // than twice its half, and keeps it.
                let (stepped, most) = (self.stepped(), LONGEST as i64);
                let room = [(most - self.width % 2) / 2, (most - self.depth % 2) / 2, most];
                let near = |by: i64| -> [i64; 3] {
                    std::array::from_fn(|k| {
                        ((stepped[k] + by / 2) / by).clamp(1, room[k] / by) * by
                    })
                };
                let changed =
                    |to: &[i64; 3]| (0..3).map(|k| (to[k] - stepped[k]).abs()).sum::<i64>();
                let to = [2, 3, 5, 7].map(near).into_iter().min_by_key(changed).expect("four");
                self.width = 2 * to[0] + self.width % 2;
                self.depth = 2 * to[1] + self.depth % 2;
                self.height = to[2];
            }
            _ => {}
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Pyramid> {
        None
    }

    /// A dot on each side of the base and one on the apex. Each side's dot
    /// moves its own side and leaves the opposite side where it is. With
    /// Shift, a side's dot makes the base square, as long both ways as it
    /// is along the dot's axis, and grows it about its middle; the apex's
    /// dot changes all three sizes by as much.
    pub fn handles(&self) -> Vec<Handle> {
        // Each size's place in the table, with what Shift adds to it.
        const BASE: &[(usize, i64)] = &[(1, 2), (2, 2)];
        const EVEN: &[(usize, i64)] = &[(1, 2), (2, 2), (3, 2)];
        let side = |axis: usize, high| Handle {
            even: BASE,
            alike: [&[2], &[1]][axis],
            ..Handle::new(axis + 1, axis, high)
        };
        let apex = Handle { even: EVEN, ..Handle::new(3, 2, true) };
        let sides = [side(0, false), side(0, true), side(1, false), side(1, true), apex];
        // A triangle has no dots along y: its reach there follows its width.
        sides.into_iter().filter(|side| self.kind != TRIANGLE || side.axis != 1).collect()
    }

    /// A pyramid on a circle: circles one on another, each as wide as the
    /// cone is at its foot.
    ///
    /// Every circle is as high as the next, which the eye checks before
    /// anything else: as few microbricks high as let each circle be
    /// narrower than the one under it. A height that is no whole number
    /// of those has what is left over in its lowest circle, where it
    /// reads as a base.
    fn stacked(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = [self.width, self.depth];
        let centre = size.map(|size| (size % 2) as f64 / 2.0);
        let half = (self.width.min(self.depth) / 2).max(1);
        let each = (self.height + half - 1) / half;
        let (count, over) = (self.height / each, self.height % each);
        // Where a circle begins: the lowest from the ground.
        let begins = |level: i64| if level == 0 { 0 } else { over + level * each };
        // Its radii: whole microbricks from the middle, so that every
        // circle is laid alike in all its quarters. The top is never
        // nothing.
        let radii_of = |level: i64| -> [f64; 2] {
            let share = 1.0 - begins(level) as f64 / self.height as f64;
            std::array::from_fn(|a| ((size[a] / 2) as f64 * share).round().max(1.0) + centre[a])
        };
        let level = |level: i64| {
            let (from, to) = (begins(level), over + (level + 1) * each);
            let radii = radii_of(level);
            let disc = |less: f64| Region::Oval { centre, radii: radii.map(|r| r - less) };
            // Hollow, a circle is a ring while there is room inside it.
            // The ring reaches in under the circle above by a microbrick,
            // however much narrower that one is: a wall no thicker than
            // [`WALL`] would leave a gap round the foot of a low, wide
            // cone, whose circles step in by more than that.
            let above = radii_of((level + 1).min(count - 1));
            let step = (radii[0] - above[0]).max(radii[1] - above[1]);
            let wall = WALL.max(step + 1.0);
            // The topmost circle is whole: it is the cone's lid.
            let ring =
                self.hollow != 0 && level + 1 < count && radii[0].min(radii[1]) - wall >= 1.0;
            let region = match ring {
                true => Region::Less(Box::new(disc(0.0)), Box::new(disc(wall))),
                // The rule for circles lays one this small as a square.
                // Among the round levels under it that reads as a mistake,
                // so it is given its corners here: its box with a
                // microbrick cut off each.
                false if radii[0].min(radii[1]) < SMALL => {
                    let [[x, y], [u, v]] =
                        [-1.0, 1.0].map(|way| [0, 1].map(|a| (centre[a] + way * radii[a]) as i32));
                    let mut corners = vec![
                        [x + 1, y],
                        [u - 1, y],
                        [u, y + 1],
                        [u, v - 1],
                        [u - 1, v],
                        [x + 1, v],
                        [x, v - 1],
                        [x, y + 1],
                    ];
                    corners.dedup();
                    Region::Polygon(corners)
                }
                false => disc(0.0),
            };
            Slab { region, axis: 2, from: from as i32, to: to as i32, colour }
        };
        (0..count).map(level).collect()
    }

    /// A pyramid on a triangle: each of its three faces a flat triangle on
    /// a grid of its own, tilted to lie in the face, and its floor on a
    /// fourth.
    ///
    /// A face leans at an angle no brick has, and its ridges run at
    /// another, so on the pyramid's own grid it can only be fitted. On a
    /// grid that lies in the face it is a triangle between lattice points,
    /// which is exact: its base is the pyramid's width, and it is a whole
    /// number of microbricks from base to apex up the slope. The three
    /// stand a third of a turn apart, and their edges meet along the
    /// ridges and at the apex.
    ///
    /// The slope's length being whole, the height is the nearest to what
    /// was asked that it gives.
    ///
    /// A face is two bricks, one each side of its middle line. Each is a
    /// corner: the whole of its half of the face on the outside, and a
    /// microbrick thick at the foot of the middle line, thinning to
    /// nothing at the ridge and along the base. A face cut square at the
    /// ridge would stand out past the next face wherever the two meet at
    /// less than a right angle.
    ///
    /// Without `hollow`, a floor a microbrick thick closes it underneath,
    /// and the faces stand on the floor, so that the floor's underside is
    /// the pyramid's foot. No triangle with equal sides has all three
    /// corners on one lattice, so the floor is three triangles, one for
    /// each side, each on a level grid turned to lie along its side. Each
    /// has its own side exactly, and reaches in just past the base's
    /// middle: to the first whole microbrick beyond it. So together they
    /// are the base with no gap, exactly along every face's edge. Past
    /// the middle they lie over each other by less than a microbrick,
    /// in one plane, which the renderer draws without flicker (each part
    /// of a form is a layer of its own).
    fn faced(&self, colour: [u8; 4]) -> Solid {
        let (half, high) = (self.width as i32 / 2, self.height as f32);
        // The base: how far it reaches along y, and how far its middle is
        // from the middle of each side.
        let deep = half as f32 * 3f32.sqrt();
        let inward = deep / 3.0;
        // From the middle of a side up the face to the apex: whole, long
        // enough to lean in at all, and no longer than a brick can be.
        let slant = inward.hypot(high).round().clamp(inward.floor() + 1.0, LONGEST as f32);
        let (cos, sin) = (inward / slant, (1.0 - (inward / slant).powi(2)).sqrt());
        // The faces stand a microbrick up, on the floor. Hollow, there is
        // no floor and they stand as high all the same, so that ticking
        // Hollow takes the floor away and moves nothing else.
        let floor = (self.hollow == 0) as usize;
        let middle = [0.0, inward - deep / 2.0, 1.0];
        // The two halves of a face, in its own frame: x along the base,
        // y up the slope, the outside at z = 0. Each keeps the three
        // corners of its triangle on the outside, and the corner under
        // the foot of the middle line.
        let ext = [half as u16, slant as u16, 1];
        let halves = [(-half, 0xb2), (0, 0x71)].map(|(x, shape)| Brick {
            min: [x, 0, -1],
            ext,
            shape,
            material: 0,
            colour,
        });
        let face = Solid { bricks: halves.to_vec(), ..Solid::default() };
        // A side's triangle of the floor, in a frame as level as the
        // pyramid's: x along the side, y inward, under the face's foot.
        let under = Region::Polygon(vec![[-half, 0], [half, 0], [0, inward.ceil() as i32]]);
        let under = Solid::of(vec![Slab { region: under, axis: 2, from: -1, to: 0, colour }]);
        // A part at side `k`: a third of a turn for each side, about the
        // base's middle, and leaning in by `lean`.
        let side = |k: usize, [cos, sin]: [f32; 2], solid: &Solid| {
            let (s, c) = (k as f32 * std::f32::consts::TAU / 3.0).sin_cos();
            let about = |v: [f32; 3]| [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
            // Along the side, up the part, and out of it.
            let axes = [[1.0, 0.0, 0.0], [0.0, cos, sin], [0.0, -sin, cos]].map(about);
            let foot = about([0.0, -inward, 0.0]);
            let frame = Frame { at: [0, 1, 2].map(|a| middle[a] + foot[a]), axes };
            Part { frame, solid: solid.clone() }
        };
        let faces = (0..3).map(|k| side(k, [cos, sin], &face));
        let floors = (0..3 * floor).map(|k| side(k, [1.0, 0.0], &under));
        let back = (deep / 2.0).ceil() as i32;
        let top = (slant * sin).ceil() as i32 + 1;
        let reach = Some(([-half, -back, 0], [half, back, top]));
        Solid { parts: faces.chain(floors).collect(), reach, ..Solid::default() }
    }

    /// The pyramid's bricks: centred on the origin in x and y (an odd size
    /// is centred on the middle of a cell), its base on the ground.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        crate::solid::cut(self.whole(colour), self.shares())
    }

    /// Its solid before anything is cut off it.
    fn whole(&self, colour: [u8; 4]) -> Solid {
        match self.kind {
            CIRCLE => return Solid::of(self.stacked(colour)),
            TRIANGLE => return self.faced(colour),
            _ => {}
        }
        let steps = self.steps();
        let (wide, deep, high) = (self.width / 2, self.depth / 2, self.height);
        let top = steps as i32;
        // Whether a corner is in the pyramid, from its three numbers: how
        // many steps it is out from the middle along x and along y, and
        // how many up. It is as high at a place as the nearer edge is far
        // in.
        let holds = |n: [i32; 3]| n[2] <= top - n[0].max(n[1]);
        let cuts = |size: i64, reach: i64| mirrored(size, &spaced(reach, steps));
        let (x, y, z) = (cuts(self.width, wide), cuts(self.depth, deep), spaced(high, steps));
        // How far over the surface a corner is: out of the pyramid, in its
        // wall, or in the hollow, which is the pyramid moved down a step.
        let over = |n: [i32; 3]| match (holds(n), holds([n[0], n[1], n[2] + 1])) {
            (false, _) => 1,
            (true, false) => 0,
            (true, true) => -1,
        };
        let hollow = (self.hollow != 0 && steps > 1).then_some(1);
        Solid { bricks: numbered::bricks([&x, &y, &z], over, hollow, colour), ..Solid::default() }
    }
}

#[cfg(test)]
mod tests {
    /// A pyramid on a triangle is three faces and a floor, each on its own
    /// grid, whose corners meet: every face's base corners are a
    /// neighbour's, and all three have the one apex.
    #[test]
    fn a_triangle_pyramid_is_faces_whose_edges_meet() {
        let mut three = Pyramid {
            kind: TRIANGLE,
            width: 47,
            depth: 2,
            height: 30,
            hollow: 0,
            ..Default::default()
        };
        three.settle();
        assert_eq!((three.width, three.depth), (48, 42));
        let solid = three.solid([9; 4]);
        assert!(solid.slabs.is_empty() && solid.bricks.is_empty() && solid.parts.len() == 6);
        let point = |part: &Part, p: [i32; 2]| -> [f32; 3] {
            let Frame { at, axes } = part.frame;
            std::array::from_fn(|a| at[a] + axes[0][a] * p[0] as f32 + axes[1][a] * p[1] as f32)
        };
        // A face's corners on its outside: its base's two ends, and its
        // apex.
        let corners = |part: &Part| {
            let [left, right] = [part.solid.bricks[0], part.solid.bricks[1]];
            assert_eq!((left.max()[2], right.max()[2]), (0, 0), "the outside is at 0");
            let (wide, up) = (right.ext[0] as i32, right.ext[1] as i32);
            [[left.min[0], 0], [wide, 0], [0, up]].map(|p| point(part, p))
        };
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3);
        let faces: Vec<[[f32; 3]; 3]> = solid.parts[..3].iter().map(corners).collect();
        for k in 0..3 {
            let next = faces[(k + 1) % 3];
            assert!(near(faces[k][1], next[0]), "{:?} and {:?}", faces[k][1], next[0]);
            assert!(near(faces[k][2], next[2]), "one apex");
            let on = |z: f32| (z - 1.0).abs() < 1e-3;
            assert!(on(faces[k][0][2]) && on(faces[k][1][2]), "on the floor, a microbrick up");
        }
        // As high as asked, to within what a whole slope allows, and in
        // the box it says it fills.
        let apex = faces[0][2];
        assert!((apex[2] - 31.0).abs() < 1.0, "{apex:?}");
        let (low, high) = solid.bounds();
        let within = |p: [f32; 3]| {
            (0..3).all(|a| p[a] >= low[a] as f32 - 1e-3 && p[a] <= high[a] as f32 + 1e-3)
        };
        assert!(faces.iter().flatten().all(|p| within(*p)), "{low:?} {high:?}");
        // Each face is two corners that between them have the whole
        // triangle on the outside: a sixth of their box each.
        for part in &solid.parts[..3] {
            let built = crate::solid::build(&part.solid);
            let sixth = |b: &Brick| b.ext.iter().map(|e| *e as i64).product::<i64>();
            assert!(built.len() == 2 && built.iter().all(|b| b.volume6() == sixth(b)));
            assert_eq!(built[0].across(0, 0), built[1], "each the other's image");
        }
        // The floor: a triangle under each face, with that face's base
        // for its own side, from the ground up to the faces' feet.
        for (k, part) in solid.parts[3..].iter().enumerate() {
            let at = |p: [i32; 2]| point(part, p);
            let (left, right) = (at([-24, 0]), at([24, 0]));
            assert!(near([left[0], left[1], 1.0], faces[k][0]), "{left:?} under {:?}", faces[k][0]);
            assert!(near([right[0], right[1], 1.0], faces[k][1]));
            let built = crate::solid::build(&part.solid);
            assert!(built.iter().all(|b| (b.min[2], b.max()[2]) == (-1, 0)) && left[2] == 1.0);
            // It reaches in past the base's middle, so the three leave no
            // gap, and by less than a microbrick.
            let reach = built.iter().map(|b| b.max()[1]).max().unwrap() as f32;
            let middle = 24.0 / 3f32.sqrt();
            assert!(reach >= middle && reach < middle + 1.0, "{reach}");
        }
        // Hollow, it has its faces alone, where they were.
        let hollow = Pyramid { hollow: 1, ..three }.solid([9; 4]);
        assert_eq!(hollow.parts[..], solid.parts[..3]);
        assert_eq!(hollow.bounds(), solid.bounds());
    }

    use super::*;
    use crate::shape::{shape, Kind as Shape};
    use crate::Brick;

    fn bricks(pyramid: Pyramid) -> Vec<Brick> {
        crate::solid::build(&pyramid.solid([1, 2, 3, 255]))
    }

    fn square(width: i64, depth: i64, height: i64) -> Pyramid {
        Pyramid { width, depth, height, ..Pyramid::default() }
    }

    fn cone(width: i64, depth: i64, height: i64) -> Pyramid {
        Pyramid { kind: CIRCLE, ..square(width, depth, height) }
    }

    fn kinds(bricks: &[Brick]) -> Vec<Shape> {
        let mut kinds: Vec<Shape> = bricks.iter().map(|b| shape(b.shape).unwrap().kind).collect();
        kinds.sort_by_key(|kind| *kind as u8);
        kinds
    }

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// Whether the bricks are their own mirror image across the middle of
    /// their box along `axis`.
    fn mirrors(bricks: &[Brick], axis: usize) -> bool {
        let low = bricks.iter().map(|b| b.min[axis]).min().unwrap();
        let high = bricks.iter().map(|b| b.max()[axis]).max().unwrap();
        let key = |b: &Brick| (b.min, b.ext, b.shape);
        let mut images: Vec<_> = bricks.iter().map(|b| key(&b.across(axis, low + high))).collect();
        let mut own: Vec<_> = bricks.iter().map(key).collect();
        images.sort_unstable();
        own.sort_unstable();
        images == own
    }

    #[test]
    fn an_even_pyramid_is_four_hips_and_an_odd_one_has_ramps_and_a_column() {
        use Shape::{Cube, Hip, Ramp};
        assert_eq!(kinds(&bricks(square(24, 16, 10))), [Hip; 4]);
        assert_eq!(kinds(&bricks(square(25, 16, 10))), [Ramp, Ramp, Hip, Hip, Hip, Hip]);
        assert_eq!(
            kinds(&bricks(square(25, 17, 10))),
            [Cube, Ramp, Ramp, Ramp, Ramp, Hip, Hip, Hip, Hip]
        );
        // Its base is as large as asked, and it is as high.
        for (width, depth, height) in [(24, 16, 10), (25, 17, 7), (2, 3, 1)] {
            {
                let made = bricks(square(width, depth, height));
                let ends = |axis: usize| {
                    let low = made.iter().map(|b| b.min[axis]).min().unwrap();
                    (low, made.iter().map(|b| b.max()[axis]).max().unwrap() - low)
                };
                assert_eq!(
                    (ends(0), ends(1)),
                    ((-(width / 2) as i32, width as i32), (-(depth / 2) as i32, depth as i32))
                );
                assert_eq!(ends(2), (0, height as i32));
            }
        }
    }

    /// A pyramid's volume is a third of its base times its height, and a
    /// hollow one is that less the pyramid inside its wall.
    #[test]
    fn a_pyramid_has_a_third_of_its_boxes_volume_and_a_hollow_one_less() {
        assert!((volume(&bricks(square(24, 16, 12))) - 24.0 * 16.0 * 12.0 / 3.0).abs() < 1e-9);
        // Halves of 12 and 8 and a height of 12 share 4 steps, so the wall
        // is a quarter of each: the hollow is a pyramid 18 by 12 and 9 high.
        let mut hollow = Pyramid { hollow: 1, ..square(24, 16, 12) };
        hollow.settle();
        assert_eq!((hollow.width, hollow.depth, hollow.height), (24, 16, 12), "as asked");
        let made = bricks(hollow);
        assert!((volume(&made) - (24.0 * 16.0 * 12.0 - 18.0 * 12.0 * 9.0) / 3.0).abs() < 1e-9);
        assert!(mirrors(&made, 0) && mirrors(&made, 1));
        // The slopes are whole ramps from ridge to ridge, the ridges hips,
        // and under each hip of the wall is the inner corner that fits it.
        let count = |kind: Shape| kinds(&made).iter().filter(|k| **k == kind).count();
        assert_eq!((count(Shape::Hip), count(Shape::Inner), count(Shape::Cube)), (16, 12, 0));
        assert_eq!(count(Shape::Ramp), made.len() - 28);
        assert!(made.len() <= 28 + 4 * 7, "{} bricks", made.len());
        // An odd one keeps its strip through the middle.
        let odd = bricks(Pyramid { hollow: 1, ..square(25, 17, 12) });
        let inside = (24.0 * 16.0 * 12.0 - 18.0 * 12.0 * 9.0) / 3.0;
        let strips = (24.0 * 12.0 - 18.0 * 9.0) / 2.0 + (16.0 * 12.0 - 12.0 * 9.0) / 2.0 + 3.0;
        assert!((volume(&odd) - inside - strips).abs() < 1e-9);
    }

    /// Sizes with no step in common are built as the nearest sizes that
    /// have one, still hollow, and the note says so.
    #[test]
    fn a_hollow_pyramid_with_no_common_step_is_built_at_the_nearest_sizes() {
        let mut made = Pyramid { hollow: 1, ..square(24, 18, 7) };
        made.settle();
        assert_eq!((made.hollow, made.width, made.depth, made.height), (1, 24, 18, 6));
        let built = made;
        made.settle();
        assert_eq!(made, built, "what was built can be built");
        let hollow = bricks(made);
        assert!(volume(&hollow) < volume(&bricks(Pyramid { hollow: 0, ..made })));
        // Whatever is asked, what is built is hollow and within the limits.
        for (width, depth, height) in
            [(2, 2, 1), (3, 2, 1), (4000, 3999, 3989), (26, 24, 16), (14, 22, 9)]
        {
            let mut made = Pyramid { hollow: 1, ..square(width, depth, height) };
            made.settle();
            assert!(made.hollow == 1 && made.steps() > 1, "{width} by {depth} by {height}");
            assert!(made.width <= 4000 && made.depth <= 4000 && made.height <= 4000);
        }
        // Large sizes that share a large number are not cut into a step
        // for each microbrick: the wall is of few, large bricks.
        for (size, high) in [(150, 75), (402, 201), (4000, 2000)] {
            let made = Pyramid { hollow: 1, ..square(size, size, high) };
            let steps = made.steps();
            assert!(
                (2..=MOST_STEPS).contains(&steps) && (size / 2) % steps == 0,
                "{size}: {steps}"
            );
            assert!(bricks(made).len() < 4000, "{size}: {} bricks", bricks(made).len());
        }
    }

    /// A cone is circles one on another: each as wide as the cone is at
    /// its foot, so it holds a little more than a true cone, and it is its
    /// own mirror image both ways.
    #[test]
    fn a_cone_is_round_and_symmetric() {
        for (width, depth, height) in [(48, 48, 32), (49, 49, 20), (60, 40, 80), (200, 200, 6)] {
            let made = bricks(cone(width, depth, height));
            let name = format!("{width} by {depth} by {height}");
            assert!(mirrors(&made, 0) && mirrors(&made, 1), "{name}");
            let exact = std::f64::consts::PI * (width * depth * height) as f64 / 12.0;
            let share = volume(&made) / exact;
            assert!((1.0..1.3).contains(&share), "{name}: {share} of its volume");
            // As wide at the ground as asked, and as high.
            let ends = |axis: usize| {
                let low = made.iter().map(|b| b.min[axis]).min().unwrap();
                made.iter().map(|b| b.max()[axis]).max().unwrap() - low
            };
            assert_eq!([0, 1, 2].map(ends), [width as i32, depth as i32, height as i32], "{name}");
            // Its circles are all as high as each other, but the lowest,
            // which may be higher.
            let mut tops: Vec<i32> = made.iter().map(|b| b.max()[2]).collect();
            tops.sort();
            tops.dedup();
            let highs: Vec<i32> = tops.windows(2).map(|pair| pair[1] - pair[0]).collect();
            assert!(highs.windows(2).all(|pair| pair[0] == pair[1]), "{name}: {highs:?}");
            assert!(tops[0] >= highs.first().copied().unwrap_or(0), "{name}: {tops:?}");
            // No level is a bare rectangle: each has its corners cut.
            for level in 0..height as i32 {
                let at = |b: &&Brick| b.min[2] <= level && b.max()[2] > level;
                let sloped = made.iter().filter(at).any(|b| b.shape != 0xff);
                assert!(sloped, "{name}: level {level} is a rectangle");
            }
        }
        // Hollow, no gap shows between one circle and the next: seen from
        // above, every cell from the outside in to the top is covered.
        for (width, height) in [(86, 47), (48, 32), (200, 6), (61, 9)] {
            let mut hollow = Pyramid { hollow: 1, ..cone(width, width, height) };
            hollow.settle();
            let built = bricks(hollow);
            let covered = |x: i32| {
                let over =
                    |b: &&Brick| b.min[0] <= x && x < b.max()[0] && b.min[1] <= 0 && 0 < b.max()[1];
                built.iter().any(|b| over(&b))
            };
            let reach = hollow.width as i32 / 2;
            assert!((-reach + 1..reach - 1).all(covered), "{width} by {height}: a gap");
        }
        // Hollow, it is open underneath: nothing stands on its middle.
        let mut hollow = Pyramid { hollow: 1, ..cone(48, 48, 32) };
        hollow.settle();
        let built = bricks(hollow);
        assert!(volume(&built) < 0.5 * volume(&bricks(cone(48, 48, 32))));
        assert!(mirrors(&built, 0) && mirrors(&built, 1));
        assert!(!built.iter().any(|b| b.min[2] == 0 && b.min[0] == 0 && b.min[1] == 0));
        // Too small to be hollow, it is made large enough.
        let mut small = Pyramid { hollow: 1, ..cone(8, 8, 3) };
        small.settle();
        assert_eq!((small.width, small.depth, small.height), (12, 12, 6));
    }
}
