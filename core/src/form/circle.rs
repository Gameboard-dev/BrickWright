//! The circle: a flat band round a circle, lying on the ground; the
//! ellipse, which is a circle stretched into an oval; and the torus, which
//! is a circle whose band is a round tube. Each is stood upright by
//! turning it, as any form is.

use super::profile::tube;
use super::profile::{self, layers, PROFILES, TUBE};
use super::{form, Handle, Kind, Setting};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

/// How far a circle may be stretched or squeezed along an axis.
const STRETCH: i64 = LONGEST as i64 / 2;

form! {
    /// A ring, or a disc where the band reaches the centre. Stretched
    /// along x or y it is an oval.
    Circle, "circle", cut flat 2 {
        /// The radius of the circle the band follows, in microbricks. The
        /// panel shows it while the circle is round.
        radius: Kind::Whole { min: 1, max: LONGEST as i64 / 2 } => 24; if |form| form.wide == form.long,
        /// The band's width in the circle's plane: half of it inside the
        /// circle, rounded down, and the rest outside. Where that reaches
        /// the centre there is no hole left, and the circle is a disc.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// The band's depth across the plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// How much further than its radius the circle reaches along x,
        /// and along y: less than nothing where it is squeezed. Both are
        /// set by dragging the dots on its sides. While the circle is
        /// stretched, which is while the two differ, the panel shows them
        /// in its radius's place, as how far the oval reaches along x and
        /// along y.
        wide: Kind::Plus { of: 0, min: -STRETCH, max: STRETCH } => 0; if |form| form.wide != form.long,
        long: Kind::Plus { of: 0, min: -STRETCH, max: STRETCH } => 0; if |form| form.wide != form.long,
        /// The section across the band. As a round tube the circle is a
        /// torus.
        profile: Kind::Choice(PROFILES) => profile::NONE,
    }
}

/// Declares a circle by another name: a form that has the circle's
/// settings and is built as the circle is, but starts as something else
/// (see the editor's previews), and is listed under its own name.
macro_rules! named {
    ($(#[$doc:meta])* $name:ident, $key:literal) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name(pub Circle);

        impl $name {
            pub const KEY: &'static str = $key;
            pub const DEPTH: Option<usize> = Circle::DEPTH;
            pub const SETTINGS: &'static [Setting] = Circle::SETTINGS;

            pub fn get(&self, i: usize) -> i64 {
                self.0.get(i)
            }

            pub fn uses(&self, i: usize) -> bool {
                self.0.uses(i)
            }

            pub fn set(&mut self, i: usize, value: i64) {
                self.0.set(i, value)
            }

            pub fn settle(&mut self) {
                self.0.settle()
            }

            pub fn unstretched(&self) -> Option<$name> {
                self.0.unstretched().map($name)
            }

            pub fn handles(&self) -> Vec<Handle> {
                self.0.handles()
            }

            pub fn solid(&self, colour: [u8; 4]) -> Solid {
                self.0.solid(colour)
            }
        }
    };
}

named! {
    /// A torus: a circle that starts as a round tube.
    Torus, "torus"
}

named! {
    /// An ellipse: a circle that starts stretched into an oval.
    Ellipse, "ellipse"
}

impl Circle {
    /// What the circle is now, by the key of the form that starts as it:
    /// a torus while its band is a round tube, an ellipse while it is
    /// stretched, and otherwise a circle. The editor lists it by this.
    pub fn called(&self) -> &'static str {
        match (self.profile == TUBE, self.wide != self.long) {
            (true, _) => Torus::KEY,
            (false, true) => Ellipse::KEY,
            (false, false) => Self::KEY,
        }
    }

    /// How far the band reaches from the centre along x and along y.
    fn outer(&self) -> [i64; 2] {
        [self.wide, self.long].map(|more| self.radius + more + self.thickness - self.thickness / 2)
    }

    /// Its solid: its slabs, or as a round tube, outlines stacked and
    /// joined by sloped bricks (see [`tube`]). A tube the lattice has no
    /// room for is built in stepped bands.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let outer = self.outer().map(|side| side as i32);
        let (thick, deep) = (self.thickness as i32, self.depth as i32);
        let low = [-outer[0], -outer[1], 0];
        let holes = crate::solid::holes(low, [outer[0], outer[1], deep], &self.blocks());
        let tube = (self.profile == TUBE)
            .then(|| tube::ring(outer, thick, deep, &holes, colour))
            .flatten();
        tube.unwrap_or_else(|| crate::solid::cut(Solid::of(self.slabs(colour)), &self.blocks()))
    }

    /// A circle reaches at least one microbrick each way, however far its
    /// sides are dragged in. A round tube is three microbricks thick at
    /// the least and two deep: room for a chamfer and a top.
    ///
    /// A circle stretched alike both ways is round: its stretch is made
    /// its radius, so that a round circle has none and the panel shows its
    /// one radius.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.wide == self.long && self.wide != 0 {
            self.radius = Self::SETTINGS[0].kind.clamp(self.radius + self.wide);
            (self.wide, self.long) = (0, 0);
        }
        let least = 1 - self.radius;
        (self.wide, self.long) = (self.wide.max(least), self.long.max(least));
        if self.profile == TUBE {
            (self.thickness, self.depth) = (self.thickness.max(3), self.depth.max(2));
        }
    }

    /// The circle made round again, if it is not: as wide both ways as it
    /// is now along its longer side. A round tube is made round across
    /// its band as well: as deep as it is thick, which is the section of
    /// a true torus.
    pub fn unstretched(&self) -> Option<Circle> {
        let radius = self.radius + self.wide.max(self.long);
        let tube = self.profile == TUBE;
        let depth = if tube { self.thickness } else { self.depth };
        (self.wide != self.long || depth != self.depth).then_some(Circle {
            radius,
            wide: 0,
            long: 0,
            depth,
            ..*self
        })
    }

    /// A dot on each of its four sides, which stretches it along that
    /// axis, and one on its top for the depth. With Shift, a side's dot
    /// changes the radius instead, which grows the circle evenly along x
    /// and y and leaves its thickness and its depth alone.
    ///
    /// A round tube is a solid of three sizes that belong together, so
    /// with Shift a side's dot resizes all of it in proportion: it is
    /// first made round, along x and y and across its band, and then its
    /// radius, its thickness and its depth grow together. The torus keeps
    /// its shape, neither thinner nor fatter for its size.
    pub fn handles(&self) -> Vec<Handle> {
        const EVEN: &[(usize, i64)] = &[(0, 1)];
        const WHOLE: &[(usize, i64)] = &[(0, 1), (1, 1), (2, 1)];
        let tube = self.profile == TUBE;
        // The circle grows about its centre, so each side's dot moves the
        // opposite side as far the other way.
        let side = |setting, axis, high| Handle {
            anchored: false,
            even: if tube { WHOLE } else { EVEN },
            scaled: tube,
            ..Handle::new(setting, axis, high)
        };
        // The depth rises from the ground. With Shift it grows as far
        // downward as upward, about the circle's middle.
        let depth = Handle { even: &[(2, 2)], ..Handle::new(2, 2, true) };
        vec![side(3, 0, false), side(3, 0, true), side(4, 1, false), side(4, 1, true), depth]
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
        layers(self.profile != profile::NONE, self.thickness, self.depth)
            .into_iter()
            .map(slab)
            .collect()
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

    /// How far from the centre the hole's rim is where it crosses an
    /// axis, on the high side, at half the band's depth: the first whole
    /// microbrick along the axis that a brick holds the middle of.
    fn hole(bricks: &[Brick], axis: usize, deep: i64) -> i32 {
        let held = |far: i32| {
            let mut p = [1, 1, deep];
            p[axis] = 2 * far as i64 + 1;
            bricks.iter().any(|b| {
                let at: [i64; 3] = std::array::from_fn(|a| p[a] - 2 * b.min[a] as i64);
                let ext: [i64; 3] = std::array::from_fn(|a| 2 * b.ext[a] as i64);
                (0..3).all(|a| (0..=ext[a]).contains(&at[a]))
                    && crate::shape::shape(b.shape).unwrap().holds(ext, at)
            })
        };
        (0..4000).find(|far| held(*far)).expect("a brick on the axis")
    }

    /// The solid's volume: a ramp is half its box.
    fn volume(bricks: &[Brick]) -> f64 {
        let share = |b: &Brick| if b.shape == 0xff { 1.0 } else { 0.5 };
        bricks.iter().map(|b| share(b) * b.ext.iter().map(|&e| e as f64).product::<f64>()).sum()
    }

    /// Rounded either way, the band's section is the oval that fits in
    /// it: the circle is as large as it was, and has nearly the volume of
    /// a torus. A round tube has no level top to its bricks but at its
    /// crown and its foot.
    #[test]
    fn a_rounded_band_is_a_torus() {
        let exact = |b: &[Brick]| b.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0;
        for profile in [TUBE, 2] {
            for (radius, thickness) in [(60, 20), (24, 12), (24, 4), (100, 4), (40, 9)] {
                let circle =
                    Circle { radius, thickness, depth: thickness, profile, ..Circle::default() };
                let made = bricks(circle);
                let half = thickness as f64 / 2.0;
                let middle = (radius - thickness / 2) as f64 + half;
                let torus = 2.0 * std::f64::consts::PI.powi(2) * middle * half * half;
                let share = exact(&made) / torus;
                // Stepped bands are narrowed two microbricks at a time, and
                // a thin band is few bricks across.
                // A tube's section is an octagon, which is a twentieth
                // more than the circle in it.
                let near = if thickness > 4 { 0.12 } else { 0.3 };
                assert!((share - 1.0).abs() < near, "{radius} {thickness} {profile}: {share:.3}");
                let far = (radius - thickness / 2 + thickness) as i32;
                let form = crate::form::Form::Circle(circle);
                let bounds = ([-far, -far, 0], [far, far, thickness as i32]);
                assert_eq!(form.bounds(), bounds, "{radius} {thickness} {profile}");
            }
        }
        let tube = Circle { thickness: 12, depth: 12, profile: TUBE, ..Circle::default() };
        let sloped = bricks(tube).iter().filter(|b| b.shape != 0xff).count();
        assert!(sloped * 2 > bricks(tube).len(), "{sloped} sloped bricks");
    }

    /// A round tube's hole is as wide as the band's, on each axis, and
    /// the tube is the same above its middle height as below.
    #[test]
    fn a_tubes_hole_is_the_bands_and_it_is_the_same_turned_over() {
        for (radius, thickness, depth) in [(24, 12, 12), (60, 20, 20), (30, 8, 5), (100, 4, 4)] {
            let tube = Circle { radius, thickness, depth, profile: TUBE, ..Circle::default() };
            let made = bricks(tube);
            let inner = (radius - thickness / 2) as i32;
            let holes = (hole(&made, 0, depth), hole(&made, 1, depth));
            assert_eq!(holes, (inner, inner), "{radius} {thickness}");
            let set: std::collections::HashSet<Brick> = made.iter().copied().collect();
            for brick in &made {
                let over = Brick {
                    min: [brick.min[0], brick.min[1], depth as i32 - brick.max()[2]],
                    shape: moved(brick.shape, |c| c ^ 4),
                    ..*brick
                };
                assert!(set.contains(&over), "{radius} {thickness}: {brick:?} has no image");
            }
        }
    }

    /// A round tube is stretched as a circle is: it reaches as far along
    /// each axis as the circle does, and is as thick as asked where it
    /// crosses each. A tube too thin to build is made the thinnest that
    /// can be.
    #[test]
    fn a_tube_is_stretched_as_a_circle_is() {
        let mut oval =
            Circle { thickness: 8, depth: 8, wide: 14, profile: TUBE, ..Circle::default() };
        oval.settle();
        assert_eq!((oval.wide, oval.long, oval.thickness), (14, 0, 8));
        let plain = Circle { profile: profile::NONE, ..oval };
        let (tube, band) = (crate::form::Form::Circle(oval), crate::form::Form::Circle(plain));
        assert_eq!(tube.bounds(), band.bounds());
        let made = bricks(oval);
        assert_eq!((hole(&made, 0, 8), hole(&made, 1, 8)), (34, 20), "8 thick along both");
        let mut thin = Circle { thickness: 1, depth: 1, profile: TUBE, ..Circle::default() };
        thin.settle();
        assert!(thin.thickness >= 3 && thin.depth == 2 && !bricks(thin).is_empty());
        // With Shift a tube's side resizes all of it, and it is first
        // made round across its band: as deep as it is thick.
        let fat = Circle { depth: 20, ..oval };
        let round = fat.unstretched().unwrap();
        assert_eq!((round.wide, round.long, round.depth, round.thickness), (0, 0, 8, 8));
        assert!(fat.handles()[0].scaled && fat.handles()[0].even.len() == 3);
        assert!(!plain.handles()[0].scaled && plain.handles()[0].even.len() == 1);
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
        // Stretched alike both ways, it is round: a larger radius.
        let mut even = Circle { wide: 5, long: 5, ..Circle::default() };
        even.settle();
        assert_eq!((even.radius, even.wide, even.long), (29, 0, 0));
        let form = crate::form::Form::Circle(even);
        assert!(form.uses(0) && !form.uses(3) && !form.uses(4), "one radius shown");
        let form = crate::form::Form::Circle(oval);
        assert!(!form.uses(0) && form.uses(3) && form.uses(4), "x and y shown");
        // It is named by what it is now, whatever it started as.
        assert_eq!(crate::form::Form::Circle(even).called(), "circle");
        assert_eq!(crate::form::Form::Torus(super::Torus(oval)).called(), "ellipse");
        let tube = Circle { profile: TUBE, ..oval };
        assert_eq!(crate::form::Form::Ellipse(super::Ellipse(tube)).called(), "torus");
        // Squeezed further than it has radius, it still reaches a cell.
        let mut thin = Circle { wide: -500, ..Circle::default() };
        thin.settle();
        assert_eq!(thin.radius + thin.wide, 1);
    }
}
