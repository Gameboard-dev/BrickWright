//! The pyramid: four flat slopes that meet along four ridges.
//!
//! It is built exactly, with no laying on the lattice, because the game
//! has the brick for each part of it. A slope is a ramp. A ridge, where two
//! slopes meet, is a hip: a brick with a whole foot and one corner of its
//! top, which is a quarter of a pyramid. A pyramid whose base has an even
//! size both ways is four hips and nothing else. One with an odd size has
//! its apex over the middle of a cell, so its top is one microbrick wide
//! that way: a ramp then stands between each pair of hips, and a column
//! under the top where both sizes are odd.

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::solid::Solid;
use crate::Brick;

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
    }
}

/// The foot of a brick: its four low corners.
const FOOT: u8 = 0x0f;

impl Pyramid {
    /// Every pyramid its settings allow can be built.
    pub fn settle(&mut self) -> Vec<Note> {
        Vec::new()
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
        // Along x and along y the base is three stretches: the slope up,
        // the top (a microbrick wide for an odd size, nothing for an even
        // one) and the slope down. Each as where it starts and how long.
        let stretches = |size: i64| {
            let (low, run, top) = (-(size / 2) as i32, (size / 2) as i32, (size % 2) as i32);
            [(low, run), (low + run, top), (low + run + top, run)]
        };
        let (across, along) = (stretches(self.width), stretches(self.depth));
        let mut bricks = Vec::new();
        for (i, &(x, wide)) in across.iter().enumerate() {
            for (j, &(y, deep)) in along.iter().enumerate() {
                if wide == 0 || deep == 0 {
                    continue;
                }
                // The corners of the brick's top that are as high as the
                // apex: those on the side of a slope that is nearer the
                // middle, and all of them over the top.
                let high = |k: usize, bit: u8| k == 1 || (k == 0) == (bit == 1);
                let top = (0..4u8)
                    .filter(|c| high(i, c & 1) && high(j, c >> 1))
                    .fold(0, |mask, c| mask | 1 << (c + 4));
                bricks.push(Brick {
                    min: [x, y, 0],
                    ext: [wide as u16, deep as u16, self.height as u16],
                    shape: FOOT | top,
                    material: 0,
                    colour,
                });
            }
        }
        Solid { slabs: Vec::new(), bricks }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{shape, Kind as Shape};

    fn bricks(width: i64, depth: i64, height: i64) -> Vec<Brick> {
        crate::solid::build(&Pyramid { width, depth, height }.solid([1, 2, 3, 255]))
    }

    fn kinds(bricks: &[Brick]) -> Vec<Shape> {
        let mut kinds: Vec<Shape> = bricks.iter().map(|b| shape(b.shape).unwrap().kind).collect();
        kinds.sort_by_key(|kind| *kind as u8);
        kinds
    }

    #[test]
    fn an_even_pyramid_is_four_hips_and_an_odd_one_has_ramps_and_a_column() {
        use Shape::{Cube, Hip, Ramp};
        assert_eq!(kinds(&bricks(24, 16, 10)), [Hip; 4]);
        assert_eq!(kinds(&bricks(25, 16, 10)), [Ramp, Ramp, Hip, Hip, Hip, Hip]);
        assert_eq!(kinds(&bricks(25, 17, 10)), [Cube, Ramp, Ramp, Ramp, Ramp, Hip, Hip, Hip, Hip]);
        // Its base is as large as asked, and it is as high.
        for (width, depth, height) in [(24, 16, 10), (25, 17, 7), (2, 3, 1)] {
            let made = bricks(width, depth, height);
            let ends = |axis: usize| {
                let low = made.iter().map(|b| b.min[axis]).min().unwrap();
                let high = made.iter().map(|b| b.min[axis] + b.ext[axis] as i32).max().unwrap();
                (low, high - low)
            };
            assert_eq!(
                (ends(0), ends(1)),
                ((-(width / 2) as i32, width as i32), (-(depth / 2) as i32, depth as i32))
            );
            assert_eq!(ends(2), (0, height as i32));
        }
    }

    /// A pyramid's volume is a third of its base times its height; with a
    /// top a microbrick wide it has a little more.
    #[test]
    fn a_pyramid_has_a_third_of_its_boxes_volume() {
        let volume = |bricks: &[Brick]| -> f64 {
            // A hip is a third of its box, a ramp half, a cube all of it.
            let share = |b: &Brick| match shape(b.shape).unwrap().kind {
                Shape::Hip => 1.0 / 3.0,
                Shape::Ramp => 0.5,
                _ => 1.0,
            };
            bricks.iter().map(|b| share(b) * b.ext.iter().map(|&e| e as f64).product::<f64>()).sum()
        };
        assert!((volume(&bricks(24, 16, 12)) - 24.0 * 16.0 * 12.0 / 3.0).abs() < 1e-9);
        // The same solid by the digest: every cell's corners are in it or
        // out of it as the pyramid's slopes say.
        let made = bricks(24, 16, 12);
        let quarter = made.iter().find(|b| b.min == [0, 0, 0]).unwrap();
        let hip = shape(quarter.shape).unwrap();
        let ext = quarter.ext.map(|e| 4 * e as i64);
        // Under both slopes: in. Over either: out.
        assert!(hip.holds(ext, [4, 4, 4]) && hip.holds(ext, [40, 4, 4]));
        assert!(!hip.holds(ext, [44, 4, 12]) && !hip.holds(ext, [4, 30, 30]));
    }
}
