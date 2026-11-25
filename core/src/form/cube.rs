//! The cube: a box of whole microbricks, solid or hollow.

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{plane_axes, Slab};

const SIZE: Kind = Kind::Whole { min: 1, max: LONGEST as i64 };

form! {
    /// A box. Solid, or hollow with walls on all six sides.
    Cube, "cube" {
        /// Its size along x, in microbricks.
        width: SIZE => 17,
        /// Its size along y.
        depth: SIZE => 17,
        /// Its size along z.
        height: SIZE => 17,
        /// The thickness of its walls. Zero is a solid cube.
        wall: Kind::Whole { min: 0, max: LONGEST as i64 / 2 } => 0,
    }
}

impl Cube {
    fn size(&self) -> [i32; 3] {
        [self.width as i32, self.depth as i32, self.height as i32]
    }

    /// The axes along which the walls leave no room between them.
    fn cramped(&self) -> Vec<usize> {
        (0..3).filter(|&a| self.size()[a] as i64 <= 2 * self.wall).collect()
    }

    /// A hollow cube needs room between its walls along at least two axes.
    /// With less it has no inside, and is built solid: the wall thickness is
    /// set to zero, and the note says how thin a wall would fit.
    pub fn settle(&mut self) -> Vec<Note> {
        if self.wall == 0 || self.cramped().len() < 2 {
            return Vec::new();
        }
        // The thickest wall that leaves a cell of room along the two
        // longest axes: under half the middle size.
        let mut sizes = self.size();
        sizes.sort();
        let most = (sizes[1] as i64 - 1) / 2;
        let asked = std::mem::replace(&mut self.wall, 0);
        vec![Note { key: "cube.no_room", values: vec![("asked", asked), ("most", most)] }]
    }

    /// A dot on each side but the foot. Each moves its own side and leaves
    /// the opposite side where it is.
    pub fn handles(&self) -> Vec<Handle> {
        let side = |setting, axis, high| Handle { setting, axis, high, gain: 1, anchored: true };
        vec![
            side(0, 0, false),
            side(0, 0, true),
            side(1, 1, false),
            side(1, 1, true),
            side(2, 2, true),
        ]
    }

    /// The cube's slabs: centred on the origin in x and y (a cube of odd
    /// size is centred on the middle of a cell), its foot on the ground.
    ///
    /// A hollow cube is a floor, a ceiling and a frame of four walls between
    /// them. Where one length is too short to leave room between two walls,
    /// the cube is open through that length instead, which gives a frame: a
    /// window's surround, or the border of a rug.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = self.size();
        let low = [-(size[0] / 2), -(size[1] / 2), 0];
        let high = [low[0] + size[0], low[1] + size[1], size[2]];
        let wall = self.wall as i32;
        let rect = |axis: usize, inset: i32| {
            let (u, v) = plane_axes(axis);
            Region::Rect {
                low: [(low[u] + inset) as f64, (low[v] + inset) as f64],
                high: [(high[u] - inset) as f64, (high[v] - inset) as f64],
            }
        };
        let slab = |region, axis: usize, from, to| Slab { region, axis, from, to, colour };
        let frame = |axis| Region::Less(Box::new(rect(axis, 0)), Box::new(rect(axis, wall)));
        match self.cramped()[..] {
            _ if wall == 0 => vec![slab(rect(2, 0), 2, low[2], high[2])],
            [] => vec![
                slab(rect(2, 0), 2, low[2], low[2] + wall),
                slab(frame(2), 2, low[2] + wall, high[2] - wall),
                slab(rect(2, 0), 2, high[2] - wall, high[2]),
            ],
            [axis] => vec![slab(frame(axis), axis, low[axis], high[axis])],
            // No room at all: solid. `settle` says so before it comes to this.
            _ => vec![slab(rect(2, 0), 2, low[2], high[2])],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::digest;
    use crate::solid::build;
    use crate::Brick;

    fn cube(size: [i64; 3], wall: i64) -> Cube {
        Cube { width: size[0], depth: size[1], height: size[2], wall }
    }

    fn bricks(cube: Cube) -> Vec<Brick> {
        build(&cube.slabs([1, 2, 3, 255]))
    }

    fn volume(bricks: &[Brick]) -> u64 {
        bricks.iter().map(|b| b.ext.iter().map(|&e| e as u64).product::<u64>()).sum()
    }

    #[test]
    fn a_solid_cube_is_one_brick_of_its_size_on_the_ground() {
        let made = bricks(cube([17, 4, 9], 0));
        assert_eq!(made.len(), 1);
        assert_eq!((made[0].min, made[0].ext, made[0].shape), ([-8, -2, 0], [17, 4, 9], 0xff));
    }

    #[test]
    fn a_hollow_cube_is_the_box_less_its_inside() {
        let made = bricks(cube([10, 8, 7], 2));
        assert_eq!(volume(&made), 10 * 8 * 7 - 6 * 4 * 3);
        assert!(made.iter().all(|b| b.shape == 0xff));
        assert!(made.len() <= 6, "{} bricks", made.len());
        // The same cells as the box of unit cubes less the room inside.
        let mut cells = Vec::new();
        for x in -5..5 {
            for y in -4..4 {
                for z in 0..7 {
                    let inside =
                        (-3..3).contains(&x) && (-2..2).contains(&y) && (2..5).contains(&z);
                    if !inside {
                        cells.push(Brick { min: [x, y, z], ext: [1; 3], ..made[0] });
                    }
                }
            }
        }
        assert_eq!(digest(&made), digest(&cells));
    }

    /// A room one microbrick wide is still a room: its walls' faces are the
    /// room's edge, and must not close it.
    #[test]
    fn a_room_one_cell_wide_stays_open() {
        for size in [[5, 5, 9], [5, 12, 9], [12, 5, 5]] {
            let made = bricks(cube(size, 2));
            let [x, y, z] = size.map(|s| s as u64);
            assert_eq!(volume(&made), x * y * z - (x - 4) * (y - 4) * (z - 4), "{size:?}");
        }
    }

    #[test]
    fn a_cube_too_short_for_a_room_is_a_frame() {
        // 3 deep with walls of 2: open through its depth.
        let mut frame = cube([12, 3, 9], 2);
        assert!(frame.settle().is_empty(), "a frame is what was asked for");
        assert_eq!(volume(&bricks(frame)), (12 * 9 - 8 * 5) * 3);
    }

    #[test]
    fn a_cube_with_no_room_is_set_solid_and_says_what_would_fit() {
        let mut tiny = cube([4, 3, 9], 2);
        let notes = tiny.settle();
        assert_eq!(tiny.wall, 0, "the setting shows what was built");
        assert_eq!(notes, [Note { key: "cube.no_room", values: vec![("asked", 2), ("most", 1)] }]);
        assert_eq!(volume(&bricks(tiny)), 4 * 3 * 9);
        // The wall the note names does fit.
        let mut fits = cube([4, 3, 9], 1);
        assert!(fits.settle().is_empty());
        assert!(volume(&bricks(fits)) < 4 * 3 * 9);
    }
}
