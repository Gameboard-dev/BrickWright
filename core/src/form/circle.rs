//! The circle: a flat band round a circle, lying on the ground, and the
//! torus, which is a circle whose band is a round tube. Each is stood
//! upright by turning it, as any form is.

use super::profile::{self, layers, PROFILES, TUBE};
use super::revolve::ringed;
use super::{form, Handle, Kind, Setting};
use crate::merge::LONGEST;
use crate::numbered::{self, Round, SLACKS};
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
        /// The section across the band. As a round tube the circle is a
        /// torus.
        profile: Kind::Choice(PROFILES) => profile::NONE,
    }
}

/// A torus: a circle that starts as a round tube, 8 microbricks across.
/// It has the circle's settings and is built as the circle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Torus(pub Circle);

impl Torus {
    pub const KEY: &'static str = "torus";
    pub const DEPTH: Option<usize> = Circle::DEPTH;
    pub const SETTINGS: &'static [Setting] = &Self::ROWS;

    /// The circle's table, but for what a torus starts as.
    const ROWS: [Setting; Circle::SETTINGS.len()] = {
        let mut rows = [Circle::SETTINGS[0]; Circle::SETTINGS.len()];
        let mut row = 0;
        while row < rows.len() {
            rows[row] = Circle::SETTINGS[row];
            row += 1;
        }
        (rows[1].usual, rows[2].usual, rows[5].usual) = (8, 8, TUBE);
        rows
    };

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

    pub fn unstretched(&self) -> Option<Torus> {
        self.0.unstretched().map(Torus)
    }

    pub fn handles(&self) -> Vec<Handle> {
        self.0.handles()
    }

    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        self.0.solid(colour)
    }
}

impl Default for Torus {
    fn default() -> Torus {
        let mut circle = Circle::default();
        (0..Self::ROWS.len()).for_each(|row| circle.set(row, Self::ROWS[row].usual));
        Torus(circle)
    }
}

/// The fewest rings a round tube is across, from the hole's rim to the
/// outer rim: with three its section has a level top and a slope either
/// side, and with fewer it would be a diamond.
const RINGS: usize = 3;

/// How a round tube is cut: the cuts along x and along y, as distances
/// from the centre, numbered from 0, and the number of the ring that is
/// the hole's rim. The tube's outer rim is the last ring.
struct Tube {
    cuts: [Vec<f64>; 2],
    hole: usize,
}

impl Circle {
    /// How far the band reaches from the centre along x and along y.
    fn outer(&self) -> [i64; 2] {
        [self.wide, self.long].map(|more| self.radius + more + self.thickness - self.thickness / 2)
    }

    /// The cuts a round tube is built on, with a cut at each of `held`
    /// along x and along y if there is room for that, or `None` if the
    /// lattice has no room for a tube this thin.
    ///
    /// They are a sphere's cuts (see [`crate::numbered`]): cut `i` of
    /// `count` along an axis is `sqrt(i / count)` of the way out to the
    /// band's outer side there. The corners of the cuts' boxes whose two
    /// numbers add up to `n` are then on one ring, which is the outer
    /// rim made `sqrt(n / count)` as large: a circle, or the oval of a
    /// circle that is stretched. So the outer rim is the last ring, and
    /// the tube's surface passes through corners at every ring between.
    ///
    /// The hole's rim has to be a ring too, or the tube would end at a
    /// ledge there. It belongs at the number `count` times the square of
    /// its share of the outer rim, which is seldom whole. So `count` is
    /// chosen for it: of the counts up to twice the one wanted, the
    /// nearest to that one which puts a ring within a quarter of a
    /// microbrick of the rim, or failing that the one that puts a ring
    /// nearest. A cut is then held at the rim itself along each axis.
    ///
    /// The count wanted is enough for as many rings across the tube as
    /// its roundness asks: four times the square root of half its
    /// thickness, and no more than a ring to a microbrick. Cuts cannot be
    /// nearer than a microbrick, so a thin tube round a wide circle has
    /// no room for so many: the counts are tried first with every cut
    /// within a microbrick of where it belongs, and with cuts further
    /// off only if no count can be laid so.
    ///
    /// A stretched circle's tube is as thick as asked where the oval is
    /// narrowest, and thicker in proportion where it is longer.
    fn tube(&self, held: [&[f64]; 2]) -> Option<Tube> {
        let outer = self.outer().map(|side| side as f64);
        let least = outer[0].min(outer[1]);
        let thick = (self.thickness as f64).min(least);
        let share = 1.0 - thick / least;
        let across =
            (4.0 * (thick / 2.0).sqrt()).round().clamp(RINGS as f64, thick.max(RINGS as f64));
        let wanted = (across / (1.0 - share * share)).ceil() as usize;
        let wanted = wanted.max(Round { least, wall: None }.wanted());
        let hole = |count: usize| (count as f64 * share * share).round() as usize;
        // How far a count puts the hole's rim from where it belongs.
        let out = |count: &usize| {
            (least * ((hole(*count) as f64 / *count as f64).sqrt() - share)).abs().max(0.25)
        };
        let mut counts: Vec<usize> =
            (RINGS..=2 * wanted).filter(|count| count - hole(*count) >= RINGS).collect();
        counts.sort_by(|a, b| {
            out(a).total_cmp(&out(b)).then(a.abs_diff(wanted).cmp(&b.abs_diff(wanted)))
        });
        // The cuts of a count, none of them further than `slack` from
        // where it belongs.
        let laid = |slack: f64, count: usize| {
            let along = |axis: usize, held: &[f64]| {
                let (side, rim) = (outer[axis], (outer[axis] * share).round());
                let fixed: Vec<f64> =
                    held.iter().copied().chain((hole(count) > 0).then_some(rim)).collect();
                let step = 1.0 / count as f64;
                numbered::cuts(side, side, 0.0, count, 0.0, step, slack, &fixed)
                    .filter(|cuts| hole(count) == 0 || cuts[hole(count)] == rim)
            };
            let both = |held: [&[f64]; 2]| Some([along(0, held[0])?, along(1, held[1])?]);
            let cuts = both(held).or_else(|| both([&[], &[]]))?;
            Some(Tube { cuts, hole: hole(count) })
        };
        // Cuts near where they belong come before the count wanted: with
        // cuts far off, the rings are no longer round.
        SLACKS.into_iter().find_map(|slack| counts.iter().find_map(|count| laid(slack, *count)))
    }

    /// Its solid: its slabs.
    ///
    /// As a round tube it is built on rings (see [`Circle::tube`]), with
    /// the bricks a revolve is built of (see [`ringed`]). Across the tube
    /// from the hole's rim to the outer rim, each ring goes into the
    /// solid and comes out as far below and above the tube's middle
    /// height as an oval does: nothing at the two rims, and half the
    /// depth at the ring nearest half way across, whose height the others
    /// are measured against so that the tube is as deep as asked.
    /// https://en.wikipedia.org/wiki/Torus#Geometry
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let outer = self.outer().map(|side| side as i32);
        let depth = self.depth as i32;
        let low = [-outer[0], -outer[1], 0];
        let holes = crate::solid::holes(low, [outer[0], outer[1], depth], &self.blocks());
        // The sides of the blocks cut out of it: a cut is held at each.
        let sides = |axis: usize| {
            let mut sides: Vec<f64> =
                holes.iter().flat_map(|hole| hole[axis]).map(|side| side.abs() as f64).collect();
            sides.sort_by(f64::total_cmp);
            sides.dedup();
            sides
        };
        let tube = (self.profile == TUBE).then(|| self.tube([&sides(0), &sides(1)])).flatten();
        let Some(tube) = tube else {
            return crate::solid::cut(Solid::of(self.slabs(colour)), &self.blocks());
        };
        let count = (tube.cuts[0].len() - 1) as f64;
        let least = outer[0].min(outer[1]) as f64;
        // Across the tube, as shares of the outer rim: half its width,
        // and from there in to its middle. A band that reaches the centre
        // has its middle where it would be if there were room for all of
        // it.
        let half = match self.thickness as f64 >= least {
            true => self.thickness as f64 / 2.0 / least,
            false => (1.0 - (tube.hole as f64 / count).sqrt()) / 2.0,
        };
        // How high above the tube's middle a ring is, as a share of half
        // its depth, if it is in the tube.
        let rise = |ring: f64| {
            let across = ((ring / count).sqrt() - (1.0 - half)) / half;
            (across.abs() <= 1.0 + 1e-9).then(|| (1.0 - across * across).max(0.0).sqrt())
        };
        let rings = (0..tube.cuts[0].len()).filter_map(|ring| rise(ring as f64));
        let top = rings.fold(1e-9, f64::max);
        let odd = (depth % 2) as f64 / 2.0;
        let trace = |ring: f64, _: [f64; 2]| -> Vec<i32> {
            let Some(rise) = rise(ring).filter(|_| ring <= count) else { return Vec::new() };
            // An odd depth has its middle in the middle of a layer.
            let above = (depth as f64 / 2.0 * (rise / top).min(1.0) - odd).round().max(0.0) as i32;
            vec![depth / 2 - above, depth - depth / 2 + above]
        };
        let also: Vec<i32> = holes.iter().flat_map(|hole| hole[2]).collect();
        let levels = tube.cuts.each_ref().map(std::slice::from_ref);
        ringed(levels, &trace, &also, &holes, colour)
    }

    /// A circle reaches at least one microbrick each way, however far its
    /// sides are dragged in. A round tube is three microbricks thick at
    /// the least, a ring to a microbrick, and two deep, and it is thicker
    /// if the lattice has no room for one so thin.
    pub fn settle(&mut self) {
        self.hold_cuts();
        let least = 1 - self.radius;
        (self.wide, self.long) = (self.wide.max(least), self.long.max(least));
        if self.profile == TUBE {
            (self.thickness, self.depth) = (self.thickness.max(RINGS as i64), self.depth.max(2));
            for _ in 0..6 {
                if self.tube([&[], &[]]).is_some() {
                    break;
                }
                self.thickness += 1;
            }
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
    /// and y and leaves its thickness and its depth alone.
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

    /// How far from the centre the hole's rim is where it crosses an axis,
    /// on the high side: the nearest that a brick lying against the axis
    /// reaches along it. A brick reaches the low end of its box there
    /// only if it has a corner of the box at that end, on the axis.
    fn hole(bricks: &[Brick], axis: usize) -> i32 {
        let other = 1 - axis;
        let against = bricks.iter().filter(|b| b.min[other] == 0 && b.min[axis] >= 0);
        let reach = |b: &Brick| {
            let low = (0..8u8)
                .any(|c| b.shape >> c & 1 == 1 && c >> axis & 1 == 0 && c >> other & 1 == 0);
            if low {
                b.min[axis]
            } else {
                b.max()[axis]
            }
        };
        against.map(reach).min().expect("a brick against the axis")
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
                let near = match (thickness > 4, profile == TUBE) {
                    (true, true) => 0.08,
                    (true, false) => 0.12,
                    (false, _) => 0.25,
                };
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
            assert_eq!((hole(&made, 0), hole(&made, 1)), (inner, inner), "{radius} {thickness}");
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
    /// each axis as the circle does, and is as thick as asked where it is
    /// narrowest. A tube too thin to build is made the thinnest that can
    /// be. A torus starts as a round tube.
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
        assert_eq!(hole(&made, 1), 20, "8 thick along y, where it is narrowest");
        let along = hole(&made, 0);
        assert!(along < 34 && along > 28, "and thicker along x: {along}");
        let mut thin = Circle { thickness: 1, depth: 1, profile: TUBE, ..Circle::default() };
        thin.settle();
        assert!(thin.thickness >= 3 && thin.depth == 2 && !bricks(thin).is_empty());
        let torus = Torus::default();
        assert_eq!((torus.0.profile, torus.0.thickness, torus.0.depth), (TUBE, 8, 8));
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
