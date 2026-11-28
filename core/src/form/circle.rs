//! The circle: a flat band round a circle, lying on the ground. It is stood
//! upright by turning it, as any form is.

use super::revolve::Turned;
use super::rounding::{self, layers, ROUNDINGS, TUBE};
use super::{form, Handle, Kind};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

/// How far a circle may be stretched or squeezed along an axis.
const STRETCH: i64 = LONGEST as i64 / 2;

form! {
    /// A ring, or a disc where the band reaches the centre. Stretched
    /// along x or y it is an oval.
    Circle, "circle", cut flat 2 {
        /// The radius of the circle the band follows, in microbricks.
        radius: Kind::Whole { min: 1, max: LONGEST as i64 / 2 } => 24,
        /// The band's width in the circle's plane: half of it inside the
        /// circle, rounded down, and the rest outside. Where that reaches
        /// the centre there is no hole left, and the circle is a disc.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// The band's depth across the plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// How much further than its radius the circle reaches along x,
        /// and along y: less than nothing where it is squeezed. Both are
        /// set by dragging the dots on its sides.
        wide: Kind::Unseen { min: -STRETCH, max: STRETCH } => 0,
        long: Kind::Unseen { min: -STRETCH, max: STRETCH } => 0,
        /// How the band's section is rounded. As a round tube the circle
        /// is a torus.
        rounding: Kind::Choice(ROUNDINGS) => rounding::NONE,
    }
}

impl Circle {
    /// Its solid: its slabs.
    ///
    /// As a round tube it is its section turned round the upright axis
    /// through its centre: an oval as wide as the band and as deep, which
    /// the revolve's own bricks follow (see [`Turned`]).
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        if self.rounding != TUBE {
            return crate::solid::cut(Solid::of(self.slabs(colour)), &self.blocks());
        }
        let radii = [self.thickness as f64 / 2.0, self.depth as f64 / 2.0];
        let middle = (self.radius - self.thickness / 2) as f64 + radii[0];
        // The oval's points, from its outer side round over its top, and
        // its first again. A band that reaches the centre ends there.
        let steps = 4 * crate::curve::FINE;
        let oval: Vec<[f64; 2]> = (0..=steps)
            .map(|step| (step % steps) as f64 / steps as f64 * std::f64::consts::TAU)
            .map(|turn| [(middle + radii[0] * turn.cos()).max(0.0), radii[1] * (1.0 + turn.sin())])
            .collect();
        Turned { outline: oval.clone(), closed: oval, wall: None, blocks: self.blocks() }
            .solid(colour)
    }

    /// A circle reaches at least one microbrick each way, however far its
    /// sides are dragged in. A round tube is the same all the way round,
    /// so it is not stretched.
    pub fn settle(&mut self) {
        self.hold_cuts();
        let least = if self.rounding == TUBE { 0 } else { 1 - self.radius };
        (self.wide, self.long) = (self.wide.max(least), self.long.max(least));
        if self.rounding == TUBE {
            (self.wide, self.long) = (0, 0);
        }
    }

    /// The circle made round again, if it is stretched: as wide both ways
    /// as it is now along its longer side.
    pub fn unstretched(&self) -> Option<Circle> {
        let radius = self.radius + self.wide.max(self.long);
        (self.wide != self.long).then_some(Circle { radius, wide: 0, long: 0, ..*self })
    }

    /// A dot on each of its four sides, which stretches it along that
    /// axis, and one on its top for the depth. With Shift, a side's dot
    /// changes the radius instead, which grows the circle evenly along x
    /// and y and leaves its thickness and its depth alone. A round tube is
    /// not stretched, so its sides' dots change its radius with or
    /// without Shift.
    pub fn handles(&self) -> Vec<Handle> {
        const EVEN: &[(usize, i64)] = &[(0, 1)];
        // The circle grows about its centre, so each side's dot moves the
        // opposite side as far the other way.
        let side = |setting, axis, high| Handle {
            anchored: false,
            even: EVEN,
            ..Handle::new(setting, axis, high)
        };
        // The depth rises from the ground. With Shift it grows as far
        // downward as upward, about the circle's middle.
        let depth = Handle { even: &[(2, 2)], ..Handle::new(2, 2, true) };
        let [wide, long] = if self.rounding == TUBE { [0, 0] } else { [3, 4] };
        vec![
            side(wide, 0, false),
            side(wide, 0, true),
            side(long, 1, false),
            side(long, 1, true),
            depth,
        ]
    }

    /// The circle's slabs, one to each layer of its band (see
    /// [`layers`]): centred on the origin and lying on the ground.
    /// The centre is on a lattice point, so the band is the same in all
    /// eight directions, or in four where it is stretched.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        // Both edges are whole numbers of microbricks from the centre, so
        // the band is exactly `thickness` cells wide where it crosses the
        // axes. An edge half a cell out would be rounded outward on both
        // sides and make the band a cell too wide.
        let reach = [self.radius + self.wide, self.radius + self.long];
        let centre = [0.0, 0.0];
        // Round, it is a disc, which is kept as one: a circle is a centre
        // and a radius.
        let oval = |radii: [f64; 2]| {
            if radii[0] == radii[1] {
                Region::Disc { centre, radius: radii[0] }
            } else {
                Region::Oval { centre, radii }
            }
        };
        let slab = |(from, to, width): (i32, i32, i64)| {
            // A layer narrower than the band is in from both its edges.
            let inner =
                reach.map(|r| (r - self.thickness / 2 + (self.thickness - width) / 2) as f64);
            let outer = inner.map(|r| r + width as f64);
            let region = if inner[0] > 0.0 && inner[1] > 0.0 {
                Region::Less(Box::new(oval(outer)), Box::new(oval(inner)))
            } else {
                oval(outer)
            };
            Slab { region, axis: 2, from, to, colour }
        };
        layers(self.rounding, self.thickness, self.depth).into_iter().map(slab).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::build;
    use crate::Brick;

    fn bricks(circle: Circle) -> Vec<Brick> {
        build(&circle.solid([1, 2, 3, 255]))
    }

    /// The solid's volume: a ramp is half its box.
    fn volume(bricks: &[Brick]) -> f64 {
        let share = |b: &Brick| if b.shape == 0xff { 1.0 } else { 0.5 };
        bricks.iter().map(|b| share(b) * b.ext.iter().map(|&e| e as f64).product::<f64>()).sum()
    }

    /// Rounded either way, the band's section is the oval that fits in
    /// it: the circle is as large as it was, and has nearly the volume of
    /// a torus. A round tube has no level top to its bricks but at its
    /// crown and its foot, and is not stretched: its sides' dots change
    /// its radius.
    #[test]
    fn a_rounded_band_is_a_torus() {
        let exact = |b: &[Brick]| b.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0;
        for rounding in [1, TUBE] {
            let circle =
                Circle { radius: 60, thickness: 20, depth: 20, rounding, ..Circle::default() };
            let made = bricks(circle);
            // https://en.wikipedia.org/wiki/Torus#Geometry
            let torus = 2.0 * std::f64::consts::PI.powi(2) * 60.0 * 10.0 * 10.0;
            let share = exact(&made) / torus;
            assert!((share - 1.0).abs() < 0.06, "rounding {rounding}: {share:.3}");
            let form = crate::form::Form::Circle(circle);
            assert_eq!(form.bounds(), ([-70, -70, 0], [70, 70, 20]), "rounding {rounding}");
        }
        let mut tube = Circle { wide: 9, long: -4, rounding: TUBE, ..Circle::default() };
        tube.settle();
        assert_eq!((tube.wide, tube.long), (0, 0));
        assert!(tube.handles()[..4].iter().all(|dot| dot.setting == 0));
        let sloped = bricks(tube).iter().filter(|b| b.shape != 0xff).count();
        assert!(sloped * 2 > bricks(tube).len(), "{sloped} sloped bricks");
    }

    #[test]
    fn a_band_has_the_area_of_its_ring() {
        for (radius, thickness) in [(24, 4), (60, 7), (11, 3), (100, 2)] {
            let circle = Circle { radius, thickness, depth: 3, ..Circle::default() };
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
    fn a_thick_band_is_a_disc() {
        let disc = bricks(Circle { radius: 6, thickness: 12, depth: 2, ..Circle::default() });
        let area = std::f64::consts::PI * 144.0 * 2.0;
        assert!((volume(&disc) / area - 1.0).abs() < 0.03);
        assert!(disc.iter().all(|b| (b.min[2], b.ext[2]) == (0, 2)), "it lies on the ground");
    }

    #[test]
    fn each_layer_of_a_band_is_one_set_of_bricks_as_deep_as_the_band() {
        let made = bricks(Circle { radius: 30, thickness: 4, depth: 9, ..Circle::default() });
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
            let made = bricks(Circle { radius, thickness, depth: 2, ..Circle::default() });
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

    /// Stretched along x, a circle is an oval: longer that way, the same
    /// left to right and front to back, and no longer the same turned a
    /// quarter turn.
    #[test]
    fn a_circle_stretched_is_an_oval_laid_out_with_two_mirrors() {
        let mut oval =
            Circle { radius: 20, thickness: 4, depth: 2, wide: 12, long: 0, ..Default::default() };
        oval.settle();
        let made = bricks(oval);
        let ends = |axis: usize| {
            let low = made.iter().map(|b| b.min[axis]).min().unwrap();
            let high = made.iter().map(|b| b.min[axis] + b.ext[axis] as i32).max().unwrap();
            (low, high)
        };
        assert_eq!(
            (ends(0), ends(1)),
            ((-34, 34), (-22, 22)),
            "18 to 22 round, and 12 more along x"
        );
        let area = std::f64::consts::PI * (34.0 * 22.0 - 30.0 * 18.0) * 2.0;
        assert!((volume(&made) / area - 1.0).abs() < 0.06, "{} against {area}", volume(&made));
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
            assert!(set.contains(&across) && set.contains(&upright), "{brick:?} has no image");
        }
        // Made round again, it is as wide both ways as its longer side.
        let round = oval.unstretched().unwrap();
        assert_eq!((round.radius, round.wide, round.long), (32, 0, 0));
        assert_eq!(round.unstretched(), None, "a round circle has no stretch to take away");
        // Squeezed further than it has radius, it still reaches a cell.
        let mut thin = Circle { wide: -500, ..Circle::default() };
        thin.settle();
        assert_eq!(thin.radius + thin.wide, 1);
    }
}
