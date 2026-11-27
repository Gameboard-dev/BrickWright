//! The cube: a box of whole microbricks.

use super::{form, Handle, Kind};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

const SIZE: Kind = Kind::Whole { min: 1, max: LONGEST as i64 };

form! {
    /// A box.
    Cube, "cube", cut {
        /// Its size along x, in microbricks.
        width: SIZE => 17,
        /// Its size along y.
        depth: SIZE => 17,
        /// Its size along z.
        height: SIZE => 17,
    }
}

impl Cube {
    /// Every cube its settings allow can be built.
    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Cube> {
        None
    }

    /// Its solid: its slabs.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        crate::solid::cut(Solid::of(self.slabs(colour)), &self.blocks())
    }

    pub fn settle(&mut self) {
        self.hold_cuts();
    }

    /// A dot on each of its six sides. Each moves its own side and leaves
    /// the opposite side where it is. With Shift, all three sizes change
    /// together and every side moves out as far: the cube grows about its
    /// middle.
    pub fn handles(&self) -> Vec<Handle> {
        // Each size by twice as far as the dot moves: the editor keeps the
        // cube's middle where it is, so every side moves out as far.
        const EVEN: &[(usize, i64)] = &[(0, 2), (1, 2), (2, 2)];
        let side = |axis, high| Handle { even: EVEN, ..Handle::new(axis, axis, high) };
        [0, 1, 2].into_iter().flat_map(|axis| [side(axis, false), side(axis, true)]).collect()
    }

    /// The cube's slab: centred on the origin in x and y (a cube of odd
    /// size is centred on the middle of a cell), its foot on the ground.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        let low = [-(self.width / 2), -(self.depth / 2)];
        let region = Region::Rect {
            low: low.map(|v| v as f64),
            high: [(low[0] + self.width) as f64, (low[1] + self.depth) as f64],
        };
        vec![Slab { region, axis: 2, from: 0, to: self.height as i32, colour }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::build;

    #[test]
    fn a_cube_is_one_brick_of_its_size_on_the_ground() {
        let made = build(
            &Cube { width: 17, depth: 4, height: 9, ..Default::default() }.solid([1, 2, 3, 255]),
        );
        assert_eq!(made.len(), 1);
        assert_eq!((made[0].min, made[0].ext, made[0].shape), ([-8, -2, 0], [17, 4, 9], 0xff));
    }
}
