//! The arch: a band over an opening, standing upright with its span along
//! x. It is turned to face another way as any form is.
//!
//! The opening is the room under a curve: its span along the ground and its
//! rise at the crown. The band is the room under the same kind of curve set
//! outward by the band's thickness, less the opening. So both edges of the
//! band are true curves, and the band is exactly its thickness at the feet
//! and at the crown.
//!
//! The arch can stand on straight legs: the opening and the band then begin
//! that far above the ground, and go straight down to it.

use super::profile::{self, layers, PROFILES};
use super::{form, Handle, Kind};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

const KINDS: &[&str] = &["curved", "pointed"];
const CURVED: i64 = 0;
const POINTED: i64 = 1;

form! {
    /// A band over an opening, or with `filled` the opening walled up too.
    Arch, "arch", cut {
        /// The curve the opening's head follows.
        kind: Kind::Choice(KINDS) => CURVED,
        /// The opening's width along the ground, in microbricks.
        span: Kind::Whole { min: 2, max: LONGEST as i64 } => 40,
        /// The opening's height at its crown.
        rise: Kind::Whole { min: 1, max: LONGEST as i64 } => 30,
        /// How long the straight legs under the arch are. The rise is
        /// measured from their top.
        legs: Kind::Whole { min: 0, max: LONGEST as i64 } => 0,
        /// The band's width, outward from the opening.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// The arch's depth, across its plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 6,
        /// Whether the opening is walled up, which makes the arch a solid.
        filled: Kind::Flag => 0,
        /// How full the shoulders of a curved arch are: a parabola at 0,
        /// the round arch at 50, and upright sides under a flatter head
        /// at 100.
        fullness: Kind::Whole { min: 0, max: 100 } => 50; if |form| form.kind == CURVED,
        /// The section across the band.
        profile: Kind::Choice(PROFILES) => profile::NONE,
    }
}

/// How many points a curve is given for each microbrick of its width and
/// height. The curve between two points is taken as straight, which at this
/// many is out by less than a hundredth of a microbrick.
const POINTS: f64 = 8.0;

/// A curve from foot to foot: how far it reaches to either side of the
/// middle, and its height at a distance from the middle.
type Shape = (f64, Box<dyn Fn(f64) -> f64>);

/// The curve of an arch `kind` whose opening is `2 * half` wide and `rise`
/// high, set outward by `out`: its height above the ground at each distance
/// from the middle, as points from one foot to the other. `fullness` is a
/// curved arch's.
///
/// A curved arch is one of a run of curves, by how full its shoulders
/// are, between three that have names:
///
/// - with no fullness, a parabola, which a low catenary (a hanging chain
///   upside down) is close to;
///
/// - with half of it, the round arch: an arc of a circle through both feet
///   and the crown. As high as half its span, that is a half circle. No
///   arc of a circle is higher than that, so a higher arch is a half
///   circle on straight legs;
///
/// - with all of it, upright sides under a flatter head.
///
/// Between two of them, each point of the curve is that far along the
/// straight line from its place on the one to its place on the other.
fn curve(kind: i64, fullness: i64, half: f64, rise: f64, out: f64) -> Vec<[f64; 2]> {
    let (a, b) = (half + out, rise + out);
    // The height `b (1 - (x / a)²)` raised to a power: a parabola with 1,
    // half an ellipse with a half.
    let powered = |power: f64| -> Shape {
        (a, Box::new(move |x: f64| b * (1.0 - (x / a) * (x / a)).max(0.0).powf(power)))
    };
    // The band's outer arc has the same middle as the opening's, so the
    // band is as thick all the way round.
    let round = || -> Shape {
        if rise > half {
            let (legs, radius) = (rise - half, half + out);
            return (
                radius,
                Box::new(move |x: f64| legs + (radius * radius - x * x).max(0.0).sqrt()),
            );
        }
        let radius = (half * half + rise * rise) / (2.0 * rise);
        let (centre, radius) = (rise - radius, radius + out);
        let arc = move |x: f64| centre + (radius * radius - x * x).max(0.0).sqrt();
        ((radius * radius - centre * centre).sqrt(), Box::new(arc))
    };
    // The curves it is between, each with its share.
    let shapes: Vec<(f64, Shape)> = match (kind, fullness as f64 / 50.0) {
        // Two arcs that meet at a point, each centred on the ground on the
        // far side of the middle. The band's outer arcs have the same
        // centres, so its crown is pointed too.
        // https://en.wikipedia.org/wiki/Ogive
        (POINTED, _) => {
            let centre = (rise * rise - half * half) / (2.0 * half);
            let radius = centre + half + out;
            let arc = move |x: f64| (radius * radius - (x + centre) * (x + centre)).max(0.0).sqrt();
            vec![(1.0, (half + out, Box::new(arc)))]
        }
        (_, full) if full <= 1.0 => vec![(1.0 - full, powered(1.0)), (full, round())],
        (_, full) => vec![(2.0 - full, round()), (full - 1.0, powered(0.25))],
    };
    let reach = shapes.iter().map(|(_, (reach, _))| *reach).fold(0.0, f64::max);
    // The points are evenly spaced round a half turn, not along the ground:
    // they then crowd where a curve is steepest, at its feet.
    // The angle is worked out from the middle, so that the two halves are
    // each other's mirror image to the last digit.
    let count = (POINTS * (reach + rise + out)).ceil() as i64;
    (0..=count)
        .map(|i| {
            let aside = (std::f64::consts::PI * (2 * i - count) as f64 / (2 * count) as f64).sin();
            let shared = |point: [f64; 2], (share, (reach, height)): &(f64, Shape)| {
                let x = reach * aside;
                [point[0] + share * x, point[1] + share * height(x.abs()).max(0.0)]
            };
            shapes.iter().fold([0.0; 2], shared)
        })
        .collect()
}

impl Arch {
    /// Holds the settings to what can be built: a pointed arch is at
    /// least as high as half its span. Lower, its two arcs would not reach
    /// each other, so it is built at that height.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.kind == POINTED {
            self.rise = self.rise.max((self.span + 1) / 2);
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Arch> {
        None
    }

    /// Its solid: its slabs, or as a round tube, its outlines stacked and
    /// joined by sloped bricks (see [`profile::rounded`]). A tube the
    /// lattice has no room for is built in stepped bands.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let whole = match self.profile == profile::TUBE {
            true => self.tube(colour),
            false => None,
        };
        crate::solid::cut(whole.unwrap_or_else(|| Solid::of(self.slabs(colour))), &self.blocks())
    }

    /// The arch as a round tube. The tube is built lying flat, and stood
    /// up: its height along z, and its depth along y, centred.
    fn tube(&self, colour: [u8; 4]) -> Option<Solid> {
        let (thick, deep) = (self.thickness as i32, self.depth as i32);
        let chamfer = profile::tube::chamfer(thick, deep);
        let pieces = crate::solid::pieces(&self.region(0));
        let flat = profile::rounded::band(&pieces, chamfer, deep, colour)?;
        let front = -(deep / 2);
        let stood = |brick: crate::Brick| crate::Brick {
            min: [brick.min[0], front + brick.min[2], brick.min[1]],
            ext: [brick.ext[0], brick.ext[2], brick.ext[1]],
            // Each corner's place along y and along z change places.
            shape: (0..8u8)
                .filter(|corner| brick.shape >> corner & 1 == 1)
                .fold(0, |mask, c| mask | 1 << (c & 1 | (c & 2) << 1 | (c & 4) >> 1)),
            ..brick
        };
        let bricks = crate::merge::merge(flat.into_iter().map(stood).collect());
        Some(Solid { bricks, ..Solid::default() })
    }

    /// The band `inset` in from both its edges, as a region of its plane:
    /// its feet on the ground.
    fn region(&self, inset: i64) -> Region {
        let (half, rise) = (self.span as f64 / 2.0, self.rise as f64);
        // The opening's feet are on lattice lines, so the opening is as
        // wide as asked: an odd span has its middle half a microbrick over.
        // On legs, the curve begins that far up, and there is nothing
        // outside its ends, so the legs go straight down from them.
        let (middle, legs) = (half - (self.span / 2) as f64, self.legs as f64);
        let under = |out: f64| Region::Under {
            curve: curve(self.kind, self.fullness, half, rise, out)
                .iter()
                .map(|p| [p[0] + middle, p[1] + legs])
                .collect(),
        };
        let whole = under((self.thickness - inset) as f64);
        match self.filled != 0 {
            true => whole,
            false => Region::Less(Box::new(whole), Box::new(under(inset as f64))),
        }
    }

    /// A dot on each side for the span, on the top for the rise, on each
    /// face for the depth and under each leg for the legs' length. With
    /// Shift, a dot of the span or the rise changes both, by as much each
    /// way: the opening grows evenly, and the band's thickness and the
    /// arch's depth stay as they are.
    pub fn handles(&self) -> Vec<Handle> {
        // The arch grows about its middle, so the span changes by twice
        // as far as one side moves.
        const EVEN: &[(usize, i64)] = &[(1, 2), (2, 1)];
        let grows = |setting, axis, high| Handle {
            anchored: false,
            even: EVEN,
            ..Handle::new(setting, axis, high)
        };
        let span = |high| Handle { gain: 2, ..grows(1, 0, high) };
        let depth = |high| Handle { even: &[(5, 2)], ..Handle::new(5, 1, high) };
        // Under the middle of each leg. Either dot is the length of both
        // legs, and the crown stays where it is: pulled down, the legs are
        // longer. They are never shorter than nothing, which is the arch
        // with its curve from the ground.
        let leg = |high| Handle {
            even: &[(3, 1)],
            aside: Some((0, high, self.thickness)),
            ..Handle::new(3, 2, false)
        };
        let (rise, depths, legs) =
            (grows(2, 2, true), [false, true].map(depth), [false, true].map(leg));
        [vec![span(false), span(true), rise], depths.to_vec(), legs.to_vec()].concat()
    }

    /// The arch's slabs: its depth centred. One to each layer of the band
    /// (see [`layers`]): a layer narrower than the band is in from both
    /// its edges.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        let front = -(self.depth as i32 / 2);
        let slab = |(from, to, width): (i32, i32, i64)| Slab {
            region: self.region((self.thickness - width) / 2),
            axis: 1,
            from: front + from,
            to: front + to,
            colour,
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

    /// As a round tube an arch is its own mirror image left to right, of
    /// either kind and with an odd span, is as large as the plain arch,
    /// and has sloped bricks along its band.
    #[test]
    fn a_round_tube_is_its_own_mirror_image() {
        for (kind, rise, span) in
            [(CURVED, 30, 40), (POINTED, 40, 40), (CURVED, 30, 41), (POINTED, 36, 40)]
        {
            let plain = Arch { kind, rise, span, thickness: 8, depth: 8, ..Arch::default() };
            let made = Arch { profile: profile::TUBE, ..plain };
            let bricks = made.tube([0; 4]).expect("it has room").bricks;
            assert!(bricks.iter().any(|brick| brick.shape != 0xff), "{kind} {span} {rise}");
            let set: std::collections::HashSet<Brick> = bricks.iter().copied().collect();
            let mirrored = |brick: &Brick| set.contains(&brick.across(0, (span % 2) as i32));
            assert!(bricks.iter().all(mirrored), "{kind} {span} {rise}: not its own mirror image");
            // A pointed crown is blunted by the chamfer that goes round
            // it, and so is a little lower.
            let ((low, high), (under, over)) =
                (crate::form::Form::Arch(made).bounds(), crate::form::Form::Arch(plain).bounds());
            assert_eq!((low, &high[..2]), (under, &over[..2]), "{kind} {span} {rise}");
            assert!((0..=2).contains(&(over[2] - high[2])), "{kind} {span} {rise}: {high:?}");
        }
    }

    fn arch(kind: i64) -> Arch {
        Arch { kind, ..Arch::default() }
    }

    /// The area of the arch's face, in cells: a ramp is half its box.
    fn face(bricks: &[Brick], depth: i64) -> f64 {
        let share = |b: &Brick| if b.shape == 0xff { 1.0 } else { 0.5 };
        let volume: f64 = bricks
            .iter()
            .map(|b| share(b) * b.ext.iter().map(|&e| e as f64).product::<f64>())
            .sum();
        volume / depth as f64
    }

    /// In stepped bands, an arch is as large as it was, its face is the
    /// same at half its depth, and its front and back are narrower: there
    /// is less of it.
    #[test]
    fn stepped_bands_narrow_towards_the_front_and_the_back() {
        let plain = Arch { thickness: 10, depth: 12, ..Arch::default() };
        let stepped = Arch { profile: profile::BANDS, ..plain };
        let (was, now) = (build(&plain.solid([0; 4])), build(&stepped.solid([0; 4])));
        let exact = |b: &[Brick]| b.iter().map(Brick::volume6).sum::<i64>();
        let share = exact(&now) as f64 / exact(&was) as f64;
        // An oval is pi / 4 of the rectangle round it.
        assert!((share - std::f64::consts::FRAC_PI_4).abs() < 0.08, "{share:.3}");
        let bounds = |arch: Arch| crate::form::Form::Arch(arch).bounds();
        assert_eq!(bounds(stepped), bounds(plain));
    }

    #[test]
    fn every_curve_goes_through_its_feet_and_its_crown() {
        for kind in 0..KINDS.len() as i64 {
            for (half, rise) in [(20.0, 30.0), (20.0, 20.0), (30.0, 12.0), (7.5, 40.0)] {
                if kind == POINTED && rise < half {
                    continue;
                }
                let points = curve(kind, 50, half, rise, 0.0);
                let (first, last) = (points[0], points[points.len() - 1]);
                let crown = points[points.len() / 2];
                let name = KINDS[kind as usize];
                // A round arch higher than a half circle stands on straight
                // legs, which its curve begins and ends at the top of.
                let legs = if kind == CURVED { (rise - half).max(0.0) } else { 0.0 };
                for (foot, x) in [(first, -half), (last, half)] {
                    assert!(
                        (foot[0] - x).abs() < 1e-6 && (foot[1] - legs).abs() < 1e-3,
                        "{name}: {foot:?}"
                    );
                }
                assert!(
                    crown[0].abs() < 1e-9 && (crown[1] - rise).abs() < 1e-6,
                    "{name}: {crown:?}"
                );
                assert!(
                    points.windows(2).all(|pair| pair[1][0] >= pair[0][0]),
                    "{name}: left to right"
                );
                // Each is its own mirror image.
                let n = points.len() - 1;
                assert!((0..=n).all(|i| (points[i][1] - points[n - i][1]).abs() < 1e-6), "{name}");
            }
        }
    }

    /// The cells of the arch's face, as it is laid on the lattice.
    fn laid(made: &Arch) -> std::collections::BTreeMap<[i32; 2], u8> {
        crate::quantise::shape_of(&crate::solid::pieces(&made.slabs([0; 4])[0].region))
    }

    #[test]
    fn the_opening_is_as_wide_and_as_high_as_asked_and_the_band_as_thick() {
        for kind in 0..KINDS.len() as i64 {
            for (span, rise) in [(40, 30), (41, 30), (24, 12), (16, 50)] {
                let mut made = Arch { span, rise, thickness: 5, ..arch(kind) };
                made.settle();
                let cells = laid(&made);
                let name = format!("{} {span} by {rise}", KINDS[kind as usize]);
                // Along the ground: nothing in the opening, and the band's
                // feet either side of it.
                let low = -(span as i32 / 2);
                // A low arch leaves the ground at a slant, so the cell at
                // each foot of the opening may be part filled; none is whole.
                let whole = |x: &i32| cells.get(&[*x, 0]) == Some(&0xf);
                let open = (low..low + span as i32).filter(whole).count();
                assert_eq!(open, 0, "{name}: nothing stands in the opening");
                let feet = [low - 1, low + span as i32];
                assert!(feet.iter().all(|x| cells.contains_key(&[*x, 0])), "{name}: its feet");
                // The crown is at least the band's thickness above the
                // opening's. A pointed band's is higher: its sides meet
                // further up.
                let top = cells.keys().map(|cell| cell[1] + 1).max().unwrap();
                let wanted = made.rise as i32 + 5;
                let peaked = kind == POINTED;
                assert!(top >= wanted - 1 && (peaked || top <= wanted + 1), "{name}: top at {top}");
                assert!(cells.keys().all(|cell| cell[1] >= 0), "{name}: nothing under the ground");
                let bricks = build(&made.solid([9, 9, 9, 255]));
                assert!(
                    bricks.iter().all(|b| (b.min[1], b.ext[1]) == (-3, 6)),
                    "{name}: the depth"
                );
            }
        }
    }

    #[test]
    fn a_round_arch_has_the_area_of_its_half_ring_and_filled_of_its_half_disc() {
        let made = Arch { span: 60, rise: 30, thickness: 6, ..arch(CURVED) };
        let ring = std::f64::consts::PI * (36.0f64.powi(2) - 30.0f64.powi(2)) / 2.0;
        let band = face(&build(&made.solid([0; 4])), made.depth);
        assert!((band / ring - 1.0).abs() < 0.03, "{band} against {ring}");
        let filled = Arch { filled: 1, ..made };
        let disc = std::f64::consts::PI * 36.0f64.powi(2) / 2.0;
        let solid = face(&build(&filled.solid([0; 4])), made.depth);
        assert!((solid / disc - 1.0).abs() < 0.02, "{solid} against {disc}");
    }

    /// On legs, an arch is the same arch that far up, on two straight
    /// legs as wide as its band is thick.
    #[test]
    fn legs_raise_the_arch_and_stand_straight_under_it() {
        for kind in 0..KINDS.len() as i64 {
            let plain = arch(kind);
            let legged = Arch { legs: 7, ..plain };
            let name = KINDS[kind as usize];
            let (low, high) = (build(&plain.solid([9; 4])), build(&legged.solid([9; 4])));
            // Up to the top of the legs there are cubes only: two legs,
            // each the band's thickness wide.
            let legs: Vec<&Brick> = high.iter().filter(|b| b.min[2] < 7).collect();
            assert!(legs.iter().all(|b| b.shape == 0xff), "{name}");
            let below = |b: &&Brick| {
                (7 - b.min[2]).min(b.ext[2] as i32) as i64 * b.ext[0] as i64 * b.ext[1] as i64
            };
            let stood: i64 = legs.iter().map(below).sum();
            assert_eq!(stood, 2 * 7 * plain.thickness * plain.depth, "{name}");
            // Above them is the arch, that far up. Its feet are laid a
            // little differently off the ground (a pointed arch's by 2%
            // of its volume), so it holds nearly as much and not exactly.
            let volume = |bricks: &[Brick]| bricks.iter().map(Brick::volume6).sum::<i64>() as f64;
            let share = (volume(&high) - 6.0 * stood as f64) / volume(&low);
            assert!((0.97..1.03).contains(&share), "{name}: {share}");
            let top = |bricks: &[Brick]| bricks.iter().map(|b| b.max()[2]).max();
            assert_eq!(top(&high), top(&low).map(|top| top + 7), "{name}");
        }
    }

    #[test]
    fn an_arch_is_its_own_mirror_image() {
        for kind in 0..KINDS.len() as i64 {
            for span in [40, 41] {
                let cells = laid(&Arch { span, ..arch(kind) });
                // Mirrored about the opening's middle, which for an odd
                // span is half a microbrick over.
                let sum = span as i32 % 2;
                for (cell, bits) in &cells {
                    let mirrored = (bits & 0b0101) << 1 | (bits & 0b1010) >> 1;
                    let found = cells.get(&[sum - cell[0] - 1, cell[1]]);
                    let name = KINDS[kind as usize];
                    assert_eq!(found, Some(&mirrored), "{name} span {span}: no mirror of {cell:?}");
                }
            }
        }
    }

    /// Its bricks are laid out as their own mirror image too.
    #[test]
    fn an_arch_is_laid_out_as_its_own_mirror_image() {
        for kind in 0..KINDS.len() as i64 {
            for span in [40, 41] {
                let made = build(&Arch { span, ..arch(kind) }.solid([0; 4]));
                let set: std::collections::HashSet<Brick> = made.iter().copied().collect();
                let sum = span as i32 % 2;
                for brick in &made {
                    let shape = (0..8u8)
                        .filter(|c| brick.shape >> c & 1 == 1)
                        .fold(0, |mask, c| mask | 1 << (c ^ 1));
                    let min =
                        [sum - brick.min[0] - brick.ext[0] as i32, brick.min[1], brick.min[2]];
                    let image = Brick { min, shape, ..*brick };
                    let name = KINDS[kind as usize];
                    assert!(set.contains(&image), "{name} span {span}: no image of {brick:?}");
                }
            }
        }
    }

    /// The two sides of an arch's outline, the outer and the inner, each
    /// as its edges in the order they are walked from one foot over the
    /// crown to the other: how far each goes along and up. They are what
    /// is left of the outline when the edges along the ground are taken
    /// away.
    fn sides(made: &Arch) -> Option<Vec<Vec<[i64; 2]>>> {
        let loops = crate::taut::outlines(&crate::solid::pieces(&made.slabs([0; 4])[0].region))?;
        let [ring] = &loops[..] else { return None };
        let n = ring.len();
        let grounded = |k: usize| ring[k % n][1] == 0 && ring[(k + 1) % n][1] == 0;
        // Each side begins after an edge along the ground.
        let starts = (0..n).filter(|k| grounded(*k) && !grounded(k + 1));
        let side = |start: usize| -> Vec<[i64; 2]> {
            (start + 1..)
                .take_while(|k| !grounded(*k))
                .map(|k| [0, 1].map(|a| (ring[(k + 1) % n][a] - ring[k % n][a]) as i64))
                .collect()
        };
        Some(starts.map(side).collect())
    }

    /// Both sides of a band, the outer and the inner, are steepest at the
    /// feet and grow gentler all the way up to the crown: no edge is
    /// steeper than the one below it. In the terms of a curve, its height
    /// has a second derivative that is never above nothing. Walked from
    /// foot to foot, the steepness falls to the crown and rises after it,
    /// and never does the one after the other.
    #[test]
    fn a_curved_arch_grows_gentler_from_its_feet_to_its_crown() {
        let sizes = [
            (40, 30, 4),
            (44, 37, 4),
            (46, 40, 4),
            (44, 36, 4),
            (80, 40, 6),
            (30, 60, 3),
            (120, 60, 8),
            (200, 100, 10),
            (200, 100, 12),
            (60, 90, 5),
            (41, 33, 4),
            (100, 140, 6),
            (108, 43, 4),
            (69, 93, 4),
            (102, 68, 4),
        ];
        // Whether edge `a` is steeper than edge `b`: its rise over its
        // run is more, compared in whole numbers, upright the steepest.
        let steeper = |a: [i64; 2], b: [i64; 2]| (a[1] * b[0]).abs() > (b[1] * a[0]).abs();
        for kind in 0..KINDS.len() as i64 {
            for (span, rise, thickness) in sizes {
                let mut made = Arch { span, rise, thickness, ..arch(kind) };
                made.settle();
                let name = format!("{} {span} by {rise}, {thickness} thick", KINDS[kind as usize]);
                let sides = sides(&made).expect("one outline");
                assert_eq!(sides.len(), 2, "{name}: an outer side and an inner");
                for side in sides {
                    let rises = |k: usize| steeper(side[k + 1], side[k]);
                    let falls = |k: usize| steeper(side[k], side[k + 1]);
                    let first_rise = (0..side.len() - 1).find(|k| rises(*k)).unwrap_or(side.len());
                    let later_fall = (first_rise..side.len() - 1).find(|k| falls(*k));
                    assert_eq!(later_fall, None, "{name}: steeper again at edge {later_fall:?}");
                }
            }
        }
    }

    #[test]
    fn a_pointed_arch_too_low_is_raised() {
        let mut low = Arch { span: 41, rise: 10, ..arch(POINTED) };
        low.settle();
        assert_eq!(low.rise, 21, "the control shows what was built");
        let mut round = Arch { span: 41, rise: 10, ..arch(CURVED) };
        round.settle();
        assert_eq!(round.rise, 10, "any other kind is as low as asked");
    }

    /// A curved arch is a parabola with no fullness and round with half
    /// of it: an arc of a circle through its feet and crown, a half
    /// circle where it is as high as half its span, and a half circle on
    /// straight legs where it is higher. The fuller it is, the more of its
    /// box it fills.
    #[test]
    fn a_curved_arch_fills_out_with_its_fullness() {
        let at = |fullness: i64, x: f64| {
            let points = curve(CURVED, fullness, 20.0, 30.0, 0.0);
            let near = |p: &&[f64; 2]| ((p[0] - x).abs() * 1e6) as i64;
            points.iter().min_by_key(near).expect("points")[1]
        };
        // Three quarters of the way out, a parabola is at 7/16 of its rise.
        assert!((at(0, 15.0) - 30.0 * 7.0 / 16.0).abs() < 0.2, "{}", at(0, 15.0));
        assert!(at(0, 15.0) < at(25, 15.0) && at(25, 15.0) < at(50, 15.0));
        // 40 wide and 30 high, the round arch is a half circle of radius
        // 20 on legs 10 long.
        for point in curve(CURVED, 50, 20.0, 30.0, 0.0) {
            let far = point[0].hypot(point[1] - 10.0);
            assert!(point[1] < 10.0 + 1e-9 || (far - 20.0).abs() < 1e-6, "{point:?}");
        }
        // 60 wide and 30 high, it is a half circle and nothing else.
        for point in curve(CURVED, 50, 30.0, 30.0, 0.0) {
            assert!((point[0].hypot(point[1]) - 30.0).abs() < 1e-6, "{point:?}");
        }
        // 60 wide and 12 high, it is an arc of the circle of radius 43.5
        // whose middle is 31.5 under the ground.
        for point in curve(CURVED, 50, 30.0, 12.0, 0.0) {
            let far = point[0].hypot(point[1] + 31.5);
            assert!((far - 43.5).abs() < 1e-6, "{point:?} is {far} from the middle");
        }
        let area = |fullness: i64| {
            let made = Arch { fullness, filled: 1, ..arch(CURVED) };
            face(&build(&made.solid([9, 9, 9, 255])), made.depth)
        };
        assert!(area(0) < area(50) && area(50) < area(100));
    }
}
