//! The pyramid: slopes from a base on the ground up to an apex. Its base
//! is a rectangle or a circle.
//!
//! **On a rectangle** it is built by the numbered cuts of
//! [`crate::numbered`]: each axis is cut and each cut numbered, a rule
//! says from a corner's three numbers whether it is in the pyramid, and
//! each box of the cuts gets the brick whose corners are its corners in
//! the pyramid. It is exact, because the game has the brick for each
//! part of it. A slope is a ramp. A ridge, where two slopes meet, is a hip:
//! a brick with a whole foot and one corner of its top, which is a quarter
//! of a pyramid. A pyramid whose base has an even size both ways is four
//! hips and nothing else. One with an odd size has its apex over the
//! middle of a cell, so its top is one microbrick wide that way: a ramp
//! then stands between each pair of hips, and a column under the top where
//! both sizes are odd.
//!
//! **On a circle** (a cone) it is fitted, because no brick is round. It is
//! cut into upright slices a microbrick deep, and each slice is the room
//! under a curve, laid on the lattice as an arch is (see `sliced`).
//!
//! A hollow pyramid is the pyramid less the same pyramid moved down, from
//! the same cuts. Its wall is then the same thickness everywhere.

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::numbered::{self, mirrored, Cut};
use crate::region::Region;
use crate::solid::{Slab, Solid};

const KINDS: &[&str] = &["square", "cone"];
const CONE: i64 = 1;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// A pyramid on a rectangle or a circle.
    Pyramid, "pyramid" {
        /// The shape of its base.
        kind: Kind::Choice(KINDS) => 0,
        /// Its base's size along x, in microbricks.
        width: SIZE => 24,
        /// Its base's size along y.
        depth: SIZE => 24,
        /// Its height.
        height: Kind::Whole { min: 1, max: LONGEST as i64 } => 16,
        /// Whether it is only its surface, open underneath.
        hollow: Kind::Flag => 0,
    }
}

/// How many points a slice's curve is given for each microbrick along it.
const POINTS: f64 = 4.0;
/// A hollow cone's wall at its foot, in microbricks.
const WALL: f64 = 2.0;
/// The least a hollow cone can be across, and high: room for its wall
/// and a space inside.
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
    /// A solid one is one step. A hollow one is as many as fit whole
    /// microbricks along every axis, and its wall is one step thick: the
    /// thinnest wall whose faces are the outside's faces moved in.
    fn steps(&self) -> i64 {
        match self.hollow {
            0 => 1,
            _ => self.stepped().into_iter().fold(0, crate::gcd),
        }
    }

    /// Holds the sizes to what can be built, and says what was changed.
    ///
    /// A hollow pyramid's wall is whole steps of its slope, and sizes with
    /// no step in common have only the one step, which leaves no room
    /// inside. The outside cannot be kept and the inside made smaller: a
    /// slope with one step is one brick from edge to apex, solid under all
    /// of it. So the nearest sizes that share a step are built. A hollow
    /// cone too small for a wall and a space inside is made large enough.
    pub fn settle(&mut self) -> Vec<Note> {
        if self.hollow == 0 {
            return Vec::new();
        }
        let asked = *self;
        let roomy = |cone: &Pyramid| {
            cone.width.min(cone.depth) >= HOLLOW_ACROSS && cone.height >= HOLLOW_HIGH
        };
        let key = match (self.kind, self.steps()) {
            (CONE, _) if roomy(self) => return Vec::new(),
            (CONE, _) => {
                self.width = self.width.max(HOLLOW_ACROSS);
                self.depth = self.depth.max(HOLLOW_ACROSS);
                self.height = self.height.max(HOLLOW_HIGH);
                "pyramid.cone_small"
            }
            (_, 1) => {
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
                "pyramid.hollow_steps"
            }
            _ => return Vec::new(),
        };
        let values = vec![
            ("asked_width", asked.width),
            ("asked_depth", asked.depth),
            ("asked_height", asked.height),
            ("width", self.width),
            ("depth", self.depth),
            ("height", self.height),
        ];
        vec![Note { key, values }]
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Pyramid> {
        None
    }

    /// A dot on each side of the base and one on the apex. Each side's dot
    /// moves its own side and leaves the opposite side where it is. With
    /// Shift, all three sizes change together about the pyramid's middle.
    pub fn handles(&self) -> Vec<Handle> {
        // Each size's place in the table, with what Shift adds to it.
        const EVEN: &[(usize, i64)] = &[(1, 2), (2, 2), (3, 2)];
        let side = |axis, high| Handle {
            setting: axis + 1,
            axis,
            high,
            gain: 1,
            anchored: true,
            even: EVEN,
        };
        vec![side(0, false), side(0, true), side(1, false), side(1, true), side(2, true)]
    }

    /// The cone, as slices a microbrick deep that stand upright.
    ///
    /// A slice of a cone is the room under a curve, which is what an arch
    /// is, and is laid on the lattice by the same rule: whole ramps of the
    /// cone's own slope, joined where they are alike. Slices next to each
    /// other that come out the same are then joined into one brick as deep
    /// as they all are.
    ///
    /// A slice shows the cone's slope truly only where the slope runs along
    /// it. So the cone is four quarters, divided along its diagonals: the
    /// two towards x are slices deep along y, and the two towards y are
    /// slices deep along x.
    fn sliced(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = [self.width, self.depth];
        let radii = size.map(|size| size as f64 / 2.0);
        let middle = size.map(|size| (size % 2) as f64 / 2.0);
        let high = self.height as f64;
        // How far down the hollow's surface is from the cone's: a wall
        // two microbricks thick at the foot.
        let wall = WALL * high / radii[0].min(radii[1]);
        let mut slabs = Vec::new();
        // `deep` is the axis the slices are deep along, `across` the one
        // they show the slope along.
        for (deep, across) in [(1, 0), (0, 1)] {
            let low = -(size[deep] / 2) as i32;
            for row in low..low + size[deep] as i32 {
                // How far the slice's middle is from the cone's, as a share
                // of the radius that way.
                let off = ((row as f64 + 0.5 - middle[deep]) / radii[deep]).abs();
                if off >= 1.0 {
                    continue;
                }
                let (centre, radius) = (middle[across], radii[across]);
                // The cone's height in this slice at a place, less `sunk`.
                let height =
                    |at: f64, sunk: f64| high * (1.0 - ((at - centre) / radius).hypot(off)) - sunk;
                // Where a surface that much lower meets the ground, as a
                // distance from the middle.
                let reach = |sunk: f64| {
                    let share = 1.0 - sunk / high;
                    radius * (share * share - off * off).max(0.0).sqrt()
                };
                // The quarter begins at the cells whose own middles are as
                // far along as the slice is off, measured in radii. The
                // quarters towards x take the cells on the diagonal.
                let begin = off * radius;
                // Where the low quarter ends: the high one is its image.
                let last = match deep {
                    1 => (centre + 0.5 - begin).floor(),
                    _ => (centre + 0.5 - begin).ceil() - 1.0,
                };
                // The room under a surface between two places, the lower
                // end on the ground.
                let under = |from: f64, to: f64, sunk: f64| {
                    let points = ((to - from) * POINTS).ceil().max(1.0);
                    let at = |k: f64| from + (to - from) * k / points;
                    let curve = (0..=points as usize)
                        .map(|k| [at(k as f64), height(at(k as f64), sunk).max(0.0)])
                        .collect();
                    Region::Under { curve }
                };
                // The low quarter, and with it its image across the
                // cone's middle, so that the two are laid alike.
                let from = |sunk: f64| centre - reach(sunk);
                if last - from(0.0) < 1e-9 {
                    continue;
                }
                let mut region = under(from(0.0), last, 0.0);
                if self.hollow != 0 && last - from(wall) > 1e-9 {
                    region =
                        Region::Less(Box::new(region), Box::new(under(from(wall), last, wall)));
                }
                let twice = size[across] as i32 % 2;
                let region =
                    Region::Across { region: Box::new(region), axis: 0, twice, both: true };
                slabs.push(Slab { region, axis: deep, from: row, to: row + 1, colour });
            }
        }
        slabs
    }

    /// The pyramid's bricks: centred on the origin in x and y (an odd size
    /// is centred on the middle of a cell), its base on the ground.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        if self.kind == CONE {
            return Solid::of(self.sliced(colour));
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
        Solid { slabs: Vec::new(), bricks: numbered::bricks([&x, &y, &z], over, hollow, colour) }
    }
}

#[cfg(test)]
mod tests {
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
        Pyramid { kind: CONE, ..square(width, depth, height) }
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
        assert!(hollow.settle().is_empty());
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
        let notes = made.settle();
        assert_eq!(notes[0].key, "pyramid.hollow_steps");
        assert_eq!((made.hollow, made.width, made.depth, made.height), (1, 24, 18, 6));
        assert!(made.settle().is_empty(), "what was built can be built");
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
    }

    /// A cone has a third of its cylinder's volume, to within what laying
    /// its slices on the lattice adds, and is its own mirror image both
    /// ways.
    #[test]
    fn a_cone_is_round_and_symmetric() {
        for (width, depth, height) in [(48, 48, 32), (49, 49, 20), (60, 40, 80), (200, 200, 6)] {
            let made = bricks(cone(width, depth, height));
            let name = format!("{width} by {depth} by {height}");
            assert!(mirrors(&made, 0) && mirrors(&made, 1), "{name}");
            let exact = std::f64::consts::PI * (width * depth * height) as f64 / 12.0;
            let share = volume(&made) / exact;
            assert!((0.9..1.15).contains(&share), "{name}: {share} of its volume");
            assert!(made.len() < 2000, "{name}: {} bricks", made.len());
        }
        // Hollow, it is open underneath: nothing stands on its middle.
        let mut hollow = Pyramid { hollow: 1, ..cone(48, 48, 32) };
        assert!(hollow.settle().is_empty());
        let built = bricks(hollow);
        assert!(volume(&built) < 0.5 * volume(&bricks(cone(48, 48, 32))));
        assert!(mirrors(&built, 0) && mirrors(&built, 1));
        assert!(!built.iter().any(|b| b.min[2] == 0 && b.min[0] == 0 && b.min[1] == 0));
        // Too small to be hollow, it is made large enough, and said.
        let mut small = Pyramid { hollow: 1, ..cone(8, 8, 3) };
        assert_eq!(small.settle()[0].key, "pyramid.cone_small");
        assert_eq!((small.width, small.depth, small.height), (12, 12, 6));
    }
}
