//! The pyramid: four flat slopes that meet along four ridges.
//!
//! It is exact, because the game has the brick for each part of it. A
//! slope is a ramp. A ridge, where two slopes meet, is a hip: a brick with
//! a whole foot and one corner of its top, which is a quarter of a pyramid.
//! A pyramid whose base has an even size both ways is four hips and
//! nothing else. One with an odd size has its apex over the middle of a
//! cell, so its top is one microbrick wide that way: a ramp then stands
//! between each pair of hips, and a column under the top where both sizes
//! are odd.
//!
//! A hollow pyramid is the pyramid less a smaller one whose slopes are the
//! same slopes moved in. Both are built from the same cuts by
//! [`crate::numbered`], so the wall is ramps over ramps turned upside
//! down, and under each hip of a ridge the inner corner that fits it.

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::numbered::{self, mirrored, Cut};
use crate::solid::Solid;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// A pyramid on a rectangular base.
    Pyramid, "pyramid" {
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

impl Pyramid {
    /// How many steps the pyramid is cut into from its edge to its apex.
    /// A solid one is one step. A hollow one is as many as fit whole
    /// microbricks along all three axes, and its wall is one step thick:
    /// the thinnest wall whose faces are the outside's faces moved in.
    fn steps(&self) -> i64 {
        match self.hollow {
            0 => 1,
            _ => crate::gcd(crate::gcd(self.width / 2, self.depth / 2), self.height),
        }
    }

    /// A hollow pyramid's wall is whole steps of its slope, and sizes with
    /// no step in common have only the one step, which leaves no room
    /// inside. The outside cannot be kept and the inside made smaller: a
    /// slope with one step is one brick from edge to apex, solid under all
    /// of it. So the nearest sizes that share a step are built, hollow,
    /// and the note says which.
    pub fn settle(&mut self) -> Vec<Note> {
        if self.hollow == 0 || self.steps() > 1 {
            return Vec::new();
        }
        let (across, along, height) = (self.width / 2, self.depth / 2, self.height);
        // The nearest multiple of `by`, within what the setting allows.
        let near =
            |value: i64, by: i64, most: i64| ((value + by / 2) / by).clamp(1, most / by) * by;
        let changed =
            |to: &[i64; 3]| (to[0] - across).abs() + (to[1] - along).abs() + (to[2] - height).abs();
        // An odd size is a microbrick more than twice its half.
        let most = LONGEST as i64;
        let half = |size: i64| (most - size % 2) / 2;
        let by = [2, 3, 5, 7].map(|by| {
            let (wide, deep) = (half(self.width), half(self.depth));
            [near(across, by, wide), near(along, by, deep), near(height, by, most)]
        });
        let to = by.into_iter().min_by_key(changed).expect("four to choose from");
        let asked = (self.width, self.depth, self.height);
        self.width = 2 * to[0] + self.width % 2;
        self.depth = 2 * to[1] + self.depth % 2;
        self.height = to[2];
        let values = vec![
            ("asked_width", asked.0),
            ("asked_depth", asked.1),
            ("asked_height", asked.2),
            ("width", self.width),
            ("depth", self.depth),
            ("height", self.height),
        ];
        vec![Note { key: "pyramid.hollow_steps", values }]
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Pyramid> {
        None
    }

    /// A dot on each side of the base and one on the apex. Each side's dot
    /// moves its own side and leaves the opposite side where it is. With
    /// Shift, all three sizes change together about the pyramid's middle.
    pub fn handles(&self) -> Vec<Handle> {
        const EVEN: &[(usize, i64)] = &[(0, 2), (1, 2), (2, 2)];
        let side =
            |axis, high| Handle { setting: axis, axis, high, gain: 1, anchored: true, even: EVEN };
        vec![side(0, false), side(0, true), side(1, false), side(1, true), side(2, true)]
    }

    /// The pyramid's bricks: centred on the origin in x and y (an odd size
    /// is centred on the middle of a cell), its base on the ground.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let steps = self.steps();
        // The cuts of half the base, from its middle outward, each with
        // how many steps it is in from the edge; and the cuts up from the
        // ground, each with how many steps it is up.
        let inward = |half: i64| -> Vec<Cut> {
            (0..=steps).map(|q| ((q * half / steps) as i32, (steps - q) as i32)).collect()
        };
        let x = mirrored(self.width, &inward(self.width / 2));
        let y = mirrored(self.depth, &inward(self.depth / 2));
        let z: Vec<Cut> =
            (0..=steps).map(|q| ((q * self.height / steps) as i32, q as i32)).collect();
        // The pyramid is as high at a place as the nearer edge is far.
        let over = |n: [i32; 3]| n[2] - n[0].min(n[1]);
        let wall = (steps > 1).then_some(1);
        Solid { slabs: Vec::new(), bricks: numbered::bricks([&x, &y, &z], over, wall, colour) }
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
}
