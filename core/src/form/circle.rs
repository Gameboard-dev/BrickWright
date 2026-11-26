//! The circle: a flat band round a circle, lying or standing.

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::plane_axes;
use crate::solid::Slab;

form! {
    /// A ring, or a disc where the band reaches the centre.
    Circle, "circle" {
        /// The radius of the circle the band follows, in microbricks.
        radius: Kind::Whole { min: 1, max: LONGEST as i64 / 2 } => 24,
        /// The band's width in the circle's plane: half of it inside the
        /// circle, rounded down, and the rest outside. Where that reaches
        /// the centre there is no hole left, and the circle is a disc.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 / 2 } => 4,
        /// The band's depth across the plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// The axis the circle faces: z lies flat, x and y stand upright.
        facing: Kind::Choice(&["x", "y", "z"]) => 2,
    }
}

impl Circle {
    /// Every circle its settings allow can be built.
    pub fn settle(&mut self) -> Vec<Note> {
        Vec::new()
    }

    /// A dot on the rim for the radius, and one on the face for the depth.
    pub fn handles(&self) -> Vec<Handle> {
        let facing = self.facing as usize;
        // The rim's dot is on the side of the first axis of the circle's
        // plane; the circle grows about its centre.
        let radius =
            Handle { setting: 0, axis: plane_axes(facing).0, high: true, gain: 1, anchored: false };
        // Lying flat, the depth rises from the ground. Standing, it is
        // centred, so each side moves half as far as the depth changes.
        let depth = Handle { setting: 2, axis: facing, high: true, gain: 1, anchored: true };
        vec![radius, depth]
    }

    /// The circle's slab: centred on the origin and standing on the ground.
    /// The centre is on a lattice point, so the band is the same in all
    /// eight directions.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        // Both edges are whole numbers of microbricks from the centre, so
        // the band is exactly `thickness` cells wide where it crosses the
        // axes. An edge half a cell out would be rounded outward on both
        // sides and make the band a cell too wide.
        let inner = (self.radius - self.thickness / 2) as f64;
        let outer = inner + self.thickness as f64;
        let (axis, depth) = (self.facing as usize, self.depth as i32);
        // Lying flat, its depth rises from the ground. Standing, its depth
        // is centred and its lowest point is on the ground.
        let (centre, from) =
            if axis == 2 { ([0.0, 0.0], 0) } else { ([0.0, outer.ceil()], -(depth / 2)) };
        let disc = |radius| Region::Disc { centre, radius };
        let region = if inner > 0.0 {
            Region::Less(Box::new(disc(outer)), Box::new(disc(inner)))
        } else {
            disc(outer)
        };
        vec![Slab { region, axis, from, to: from + depth, colour }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::build;
    use crate::Brick;

    fn bricks(circle: Circle) -> Vec<Brick> {
        build(&circle.slabs([1, 2, 3, 255]))
    }

    /// The solid's volume: a ramp is half its box.
    fn volume(bricks: &[Brick]) -> f64 {
        let share = |b: &Brick| if b.shape == 0xff { 1.0 } else { 0.5 };
        bricks.iter().map(|b| share(b) * b.ext.iter().map(|&e| e as f64).product::<f64>()).sum()
    }

    #[test]
    fn a_band_has_the_area_of_its_ring() {
        for (radius, thickness) in [(24, 4), (60, 7), (11, 3), (100, 2)] {
            let circle = Circle { radius, thickness, depth: 3, facing: 2 };
            let inner = (radius - thickness / 2) as f64;
            let outer = inner + thickness as f64;
            let ring = std::f64::consts::PI * (outer.powi(2) - inner.powi(2)) * 3.0;
            let made = volume(&bricks(circle));
            // Each edge of the band is laid within a fraction of a cell
            // of where it is, so the thinner the band, the more of it that
            // fraction is: a quarter of a cell over its thickness, and no
            // closer than a twentieth.
            let near = (0.25 / thickness as f64).max(0.05);
            assert!((made / ring - 1.0).abs() < near, "radius {radius}: {made} against {ring}");
        }
    }

    #[test]
    fn a_thick_band_is_a_disc_and_a_standing_one_rests_on_the_ground() {
        let disc = bricks(Circle { radius: 6, thickness: 12, depth: 2, facing: 2 });
        let area = std::f64::consts::PI * 144.0 * 2.0;
        assert!((volume(&disc) / area - 1.0).abs() < 0.03);

        for facing in [0, 1] {
            let standing = bricks(Circle { radius: 20, thickness: 5, depth: 6, facing });
            let low = standing.iter().map(|b| b.min[2]).min().unwrap();
            assert_eq!(low, 0, "facing {facing}");
            let facing = facing as usize;
            assert!(standing.iter().all(|b| (b.min[facing], b.ext[facing]) == (-3, 6)));
        }
    }

    #[test]
    fn each_layer_of_a_band_is_one_set_of_bricks_as_deep_as_the_band() {
        let made = bricks(Circle { radius: 30, thickness: 4, depth: 9, facing: 2 });
        assert!(made.iter().all(|b| (b.min[2], b.ext[2]) == (0, 9)));
        // Far fewer bricks than cells: runs of whole cells are joined.
        let cells: f64 = volume(&made) / 9.0;
        assert!((made.len() as f64) < cells / 2.0, "{} bricks for {cells} cells", made.len());
    }

    /// A shape's corners moved: each corner `c` of the box to corner `to(c)`.
    fn moved(shape: u8, to: impl Fn(u8) -> u8) -> u8 {
        (0..8).filter(|c| shape >> c & 1 == 1).fold(0, |mask, c| mask | 1 << to(c))
    }

    /// A circle is its own mirror image left to right and front to back,
    /// and the same turned a quarter turn. Its bricks are laid out so too:
    /// each brick's image is itself a brick.
    #[test]
    fn a_circle_is_laid_out_with_its_own_symmetry() {
        for (radius, thickness) in [(24, 4), (30, 4), (30, 60), (61, 7), (100, 2), (17, 9)] {
            let made = bricks(Circle { radius, thickness, depth: 2, facing: 2 });
            let set: std::collections::HashSet<Brick> = made.iter().copied().collect();
            for brick in &made {
                let across = Brick {
                    min: [-brick.min[0] - brick.ext[0] as i32, brick.min[1], brick.min[2]],
                    shape: moved(brick.shape, |c| c ^ 1),
                    ..*brick
                };
                let upright = Brick {
                    min: [brick.min[0], -brick.min[1] - brick.ext[1] as i32, brick.min[2]],
                    shape: moved(brick.shape, |c| c ^ 2),
                    ..*brick
                };
                let turned = Brick {
                    min: [brick.min[1], brick.min[0], brick.min[2]],
                    ext: [brick.ext[1], brick.ext[0], brick.ext[2]],
                    shape: moved(brick.shape, |c| (c & 4) | (c & 1) << 1 | (c & 2) >> 1),
                    ..*brick
                };
                let name = format!("radius {radius}, thickness {thickness}: {brick:?}");
                assert!(set.contains(&across), "{name} has no image left to right");
                assert!(set.contains(&upright), "{name} has no image front to back");
                assert!(set.contains(&turned), "{name} has no image across the diagonal");
            }
        }
    }
}
