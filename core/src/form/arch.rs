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

use super::{form, Handle, Kind};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

const KINDS: &[&str] = &["round", "pointed", "triangular", "elliptical", "catenary", "parabolic"];
const ROUND: i64 = 0;
const POINTED: i64 = 1;
const TRIANGULAR: i64 = 2;
const ELLIPTICAL: i64 = 3;
const CATENARY: i64 = 4;

form! {
    /// A band over an opening, or with `filled` the opening walled up too.
    Arch, "arch" {
        /// The curve the opening's head follows.
        kind: Kind::Choice(KINDS) => ROUND,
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
    }
}

/// How many points a curve is given for each microbrick of its width and
/// height. The curve between two points is taken as straight, which at this
/// many is out by less than a hundredth of a microbrick.
const POINTS: f64 = 8.0;

/// The curve of an arch `kind` whose opening is `2 * half` wide and `rise`
/// high, set outward by `out`: its height above the ground at each distance
/// from the middle, as points from one foot to the other.
fn curve(kind: i64, half: f64, rise: f64, out: f64) -> Vec<[f64; 2]> {
    // Each kind gives the curve's reach to either side of the middle and
    // its height at a distance `x` from the middle.
    let (reach, height): (f64, Box<dyn Fn(f64) -> f64>) = match kind {
        // An arc of a circle through both feet and the crown. Higher than
        // a half circle, it is a half circle raised on straight legs.
        ROUND if rise <= half => {
            let radius = (half * half + rise * rise) / (2.0 * rise);
            let (centre, radius) = (rise - radius, radius + out);
            let arc = move |x: f64| centre + (radius * radius - x * x).max(0.0).sqrt();
            ((radius * radius - centre * centre).sqrt(), Box::new(arc))
        }
        ROUND => {
            let (legs, radius) = (rise - half, half + out);
            (radius, Box::new(move |x: f64| legs + (radius * radius - x * x).max(0.0).sqrt()))
        }
        // Two arcs that meet at a point, each centred on the ground on the
        // far side of the middle. The band's outer arcs have the same
        // centres, so its crown is pointed too.
        // https://en.wikipedia.org/wiki/Ogive
        POINTED => {
            let centre = (rise * rise - half * half) / (2.0 * half);
            let radius = centre + half + out;
            let arc = move |x: f64| (radius * radius - (x + centre) * (x + centre)).max(0.0).sqrt();
            (half + out, Box::new(arc))
        }
        // Half an ellipse.
        ELLIPTICAL => {
            let (a, b) = (half + out, rise + out);
            (a, Box::new(move |x: f64| b * (1.0 - (x / a) * (x / a)).max(0.0).sqrt()))
        }
        // The shape a hanging chain takes, upside down: the height is
        // `b + k - k cosh(x / k)`, with `k` such that it reaches the ground
        // at the feet.
        // https://en.wikipedia.org/wiki/Catenary_arch
        CATENARY => {
            let (a, b) = (half + out, rise + out);
            let k = chain(a, b);
            (a, Box::new(move |x: f64| b + k - k * (x / k).cosh()))
        }
        // A parabola.
        _ => {
            let (a, b) = (half + out, rise + out);
            (a, Box::new(move |x: f64| b * (1.0 - (x / a) * (x / a))))
        }
    };
    // The points are evenly spaced round a half turn, not along the ground:
    // they then crowd where a curve is steepest, at its feet.
    // The angle is worked out from the middle, so that the two halves are
    // each other's mirror image to the last digit.
    let count = (POINTS * (reach + rise + out)).ceil() as i64;
    (0..=count)
        .map(|i| {
            let turn = std::f64::consts::PI * (2 * i - count) as f64 / (2 * count) as f64;
            let x = reach * turn.sin();
            [x, height(x.abs()).max(0.0)]
        })
        .collect()
}

/// The `k` of the chain `k (cosh(a / k) - 1) = b`: the one that hangs `b`
/// low between two points `2 a` apart. The left side falls as `k` grows, so
/// the answer is found by halving a stretch that holds it.
fn chain(a: f64, b: f64) -> f64 {
    let hang = |k: f64| k * ((a / k).cosh() - 1.0);
    // The low end hangs at least as low as any `b` a setting allows; cosh
    // of more than about 700 is past what a number holds.
    let (mut low, mut high) = (a / 700.0, 1e9_f64.max(a));
    for _ in 0..200 {
        let k = (low + high) / 2.0;
        if hang(k) > b {
            low = k;
        } else {
            high = k;
        }
    }
    (low + high) / 2.0
}

impl Arch {
    /// Holds the settings to what can be built.
    ///
    /// A pointed arch is at least as high as half its span: lower, its two
    /// arcs would not reach each other, so it is built at that height.
    ///
    /// A triangular arch's sides rise in steps (see [`Arch::step`]), and
    /// each side is one wedge repeated: a step along and a step up. The
    /// wedge must fit in the band, so a step is no further along than the
    /// band is thick. A rise whose step is longer is built as the nearest
    /// rise whose step is not: with half the span 22 and a thickness of 4,
    /// a step can be 1 or 2 along, which are the rises that are a multiple
    /// of 11. The band is then a whole number of steps thick: a thickness
    /// between is built as the nearest that is.
    pub fn settle(&mut self) {
        match self.kind {
            POINTED => self.rise = self.rise.max((self.span + 1) / 2),
            TRIANGULAR => {
                let run = self.span / 2;
                // A step `along` needs a rise that is a multiple of this.
                let nearest = |along: i64| {
                    let each = run / along;
                    ((self.rise + each / 2) / each).clamp(1, LONGEST as i64 / each) * each
                };
                let fits = (1..=self.thickness.min(run)).filter(|along| run % along == 0);
                let rise = fits.map(nearest).min_by_key(|rise| (rise - self.rise).abs());
                self.rise = rise.expect("a step of 1 always fits");
                let step = self.step()[0] as i64;
                self.thickness = (self.thickness + step / 2) / step * step;
            }
            _ => {}
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Arch> {
        None
    }

    /// Its solid: its slabs.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        Solid::of(self.slabs(colour))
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

    /// The arch's slab: its feet on the ground, its depth centred.
    pub fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        let from = -(self.depth as i32 / 2);
        let slab = |region| Slab { region, axis: 1, from, to: from + self.depth as i32, colour };
        if self.kind == TRIANGULAR {
            return vec![slab(self.triangle())];
        }
        let (half, rise) = (self.span as f64 / 2.0, self.rise as f64);
        // The opening's feet are on lattice lines, so the opening is as
        // wide as asked: an odd span has its middle half a microbrick over.
        // On legs, the curve begins that far up, and there is nothing
        // outside its ends, so the legs go straight down from them.
        let (middle, legs) = (half - (self.span / 2) as f64, self.legs as f64);
        let under = |out: f64| Region::Under {
            curve: curve(self.kind, half, rise, out)
                .iter()
                .map(|p| [p[0] + middle, p[1] + legs])
                .collect(),
        };
        let whole = under(self.thickness as f64);
        let region = if self.filled != 0 {
            whole
        } else {
            Region::Less(Box::new(whole), Box::new(under(0.0)))
        };
        vec![slab(region)]
    }

    /// One step along a side of the triangular arch, in the fewest whole
    /// microbricks: how far along the ground, and how far up. A span of 40
    /// and a rise of 30 step 2 along and 3 up.
    fn step(&self) -> [i32; 2] {
        Self::step_of(self.span, self.rise)
    }

    fn step_of(span: i64, rise: i64) -> [i32; 2] {
        let (run, rise) = (span as i32 / 2, rise as i32);
        let steps = crate::gcd(run as i64, rise as i64) as i32;
        [run / steps, rise / steps]
    }

    /// The triangular arch: two straight sides. It has no curve to be laid
    /// on the lattice, so it is described by its corners, which are all
    /// lattice points, and each side is then wedges of one slope end to
    /// end.
    ///
    /// The band is its thickness wide along the ground at each foot, which
    /// is a whole number of steps (see [`Arch::settle`]). Its sides are
    /// the opening's sides moved out by those steps: the same angle,
    /// through lattice points all the way, so the same wedge repeated. An
    /// odd span has a crown one microbrick wide, so that both sides still
    /// run between lattice points.
    fn triangle(&self) -> Region {
        let (span, rise, thick) = (self.span as i32, self.rise as i32, self.thickness as i32);
        let (run, legs) = (span / 2, self.legs as i32);
        let (left, right) = (-run, span - run);
        // The crown: one point, or two a microbrick apart, above the legs.
        let crown = |height: i32| [[left + run, legs + height], [right - run, legs + height]];
        let [along, up] = self.step();
        // The band's crown: as many steps up as its feet are steps out.
        let above = thick / along * up;
        let [crown_left, crown_right] = crown(rise + above);
        let mut corners = vec![[left - thick, 0]];
        if self.filled == 0 {
            let [inner_left, inner_right] = crown(rise);
            corners.extend([[left, 0], [left, legs], inner_left, inner_right]);
            corners.extend([[right, legs], [right, 0]]);
        }
        corners.extend([[right + thick, 0], [right + thick, legs], crown_right, crown_left]);
        corners.push([left - thick, legs]);
        // A crown of one point is one corner, not two, and with no legs
        // the top of a leg is its foot.
        corners.dedup();
        if corners.last() == corners.first() {
            corners.pop();
        }
        Region::Polygon(corners)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::build;
    use crate::Brick;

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

    #[test]
    fn every_curve_goes_through_its_feet_and_its_crown() {
        // The triangular arch is corners, not a curve.
        for kind in (0..KINDS.len() as i64).filter(|kind| *kind != TRIANGULAR) {
            for (half, rise) in [(20.0, 30.0), (20.0, 20.0), (30.0, 12.0), (7.5, 40.0)] {
                if kind == POINTED && rise < half {
                    continue;
                }
                let points = curve(kind, half, rise, 0.0);
                let (first, last) = (points[0], points[points.len() - 1]);
                let crown = points[points.len() / 2];
                let name = KINDS[kind as usize];
                // A round arch higher than a half circle stands on straight
                // legs, which its curve begins and ends at the top of.
                let legs = if kind == ROUND { (rise - half).max(0.0) } else { 0.0 };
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
                // opening's. A pointed band's and a triangular one's are
                // higher: their sides meet further up.
                let top = cells.keys().map(|cell| cell[1] + 1).max().unwrap();
                let wanted = made.rise as i32 + 5;
                let peaked = kind == POINTED || kind == TRIANGULAR;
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
        let made = Arch { span: 60, rise: 30, thickness: 6, ..arch(ROUND) };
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

    /// A triangular arch's sides are each one slope: every sloped brick is
    /// a whole number of the same step, 2 along and 3 up for a span of 40
    /// and a rise of 30.
    #[test]
    fn a_triangular_arch_is_one_ramp_repeated() {
        let cases = [
            (40, 30, 4, [2, 3]),
            (40, 20, 6, [1, 1]),
            (41, 30, 5, [2, 3]),
            (30, 45, 3, [1, 3]),
            (16, 50, 5, [4, 25]),
        ];
        for (span, rise, thickness, step) in cases {
            let mut made = Arch { kind: TRIANGULAR, span, rise, thickness, ..Arch::default() };
            made.settle();
            // A thickness that is no whole number of steps is built as the
            // nearest that is.
            assert_eq!(made.thickness % step[0] as i64, 0, "span {span}, rise {rise}");
            assert_eq!(made.thickness == thickness, thickness % step[0] as i64 == 0);
            let bricks = build(&made.solid([0; 4]));
            let sloped: Vec<&Brick> = bricks.iter().filter(|b| b.shape != 0xff).collect();
            assert!(!sloped.is_empty());
            for brick in sloped {
                let (along, up) = (brick.ext[0] as i32, brick.ext[2] as i32);
                let name = format!("span {span}, rise {rise}: a ramp {along} by {up}");
                assert!(along % step[0] == 0 && up % step[1] == 0, "{name}");
                assert_eq!(along / step[0], up / step[1], "{name}");
            }
            // It is its thickness wide along the ground at each foot.
            let low = bricks.iter().map(|b| b.min[0]).min().unwrap();
            assert_eq!(low as i64, -(span / 2) - made.thickness, "span {span}, rise {rise}");
            assert!(bricks.iter().all(|b| b.min[2] >= 0));
        }
        // A rise whose step would be wider than the band is passed over:
        // the nearest whose wedge fits is built.
        for (span, rise, thickness, built) in [(40, 29, 4, 30), (44, 36, 4, 33), (46, 30, 4, 23)] {
            let mut made = Arch { kind: TRIANGULAR, span, rise, thickness, ..Arch::default() };
            made.settle();
            assert_eq!((made.rise, made.thickness), (built, thickness), "span {span}, rise {rise}");
            assert!(made.step()[0] as i64 <= thickness);
            let mut again = made.clone();
            again.settle();
            assert_eq!(again.rise, made.rise, "what was built is kept");
        }
    }

    /// How many times the arch's outline changes between bending left and
    /// bending right, walked once round.
    fn changes(made: &Arch) -> Option<usize> {
        let loops = crate::taut::outlines(&crate::solid::pieces(&made.slabs([0; 4])[0].region))?;
        let [ring] = &loops[..] else { return None };
        let n = ring.len();
        let bend: Vec<i64> = (0..n)
            .map(|k| {
                let (a, b, c) = (ring[k], ring[(k + 1) % n], ring[(k + 2) % n]);
                ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])).signum() as i64
            })
            .collect();
        Some((0..n).filter(|&k| bend[k] != bend[(k + 1) % n]).count())
    }

    /// Both sides of a band bend one way from foot to foot: its outline
    /// bends left round the outside and the feet, and right round the
    /// opening, and changes between the two only twice. A side whose slope
    /// goes shallow and then steep again changes it more often.
    #[test]
    fn a_curved_arch_bends_one_way_along_each_side() {
        let sizes = [
            (40, 30, 4),
            (44, 37, 4),
            (46, 40, 4),
            (44, 36, 4),
            (80, 40, 6),
            (30, 60, 3),
            (120, 60, 8),
            (200, 100, 10),
            (60, 90, 5),
            (41, 33, 4),
            (100, 140, 6),
            (108, 43, 4),
            (69, 93, 4),
            (102, 68, 4),
        ];
        for kind in (0..KINDS.len() as i64).filter(|kind| *kind != TRIANGULAR) {
            for (span, rise, thickness) in sizes {
                let mut made = Arch { span, rise, thickness, ..arch(kind) };
                made.settle();
                let name = format!("{} {span} by {rise}, {thickness} thick", KINDS[kind as usize]);
                assert_eq!(changes(&made), Some(2), "{name}");
            }
        }
    }

    #[test]
    fn a_pointed_arch_too_low_is_raised() {
        let mut low = Arch { span: 41, rise: 10, ..arch(POINTED) };
        low.settle();
        assert_eq!(low.rise, 21, "the control shows what was built");
        let mut round = Arch { span: 41, rise: 10, ..arch(ROUND) };
        round.settle();
        assert_eq!(round.rise, 10, "any other kind is as low as asked");
    }

    #[test]
    fn a_chain_hangs_as_low_as_asked() {
        for (a, b) in [(20.0, 30.0), (30.0, 5.0), (5.0, 400.0), (2000.0, 1.0)] {
            let k = chain(a, b);
            assert!((k * ((a / k).cosh() - 1.0) - b).abs() < 1e-6 * b.max(1.0), "{a}, {b}: {k}");
        }
    }
}
