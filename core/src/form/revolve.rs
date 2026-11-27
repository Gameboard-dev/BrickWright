//! The revolve: an outline turned round an upright axis. Its kinds are
//! outlines with names: a pointed dome, an onion dome, a vase, and a cone
//! with its top cut off.
//!
//! An outline says how far the surface is from the axis at each height. It
//! is given as spans, one above another, along each of which that distance
//! only grows or only lessens (see [`Revolve::spans`]).
//!
//! It is built by the numbered cuts of [`crate::numbered`], whole, with no
//! steps, as the ellipsoid is. Seen from above every level is a circle,
//! `x² + y² <= r²`: a sum of one term for each axis. So x and y are cut as
//! a sphere's are, at distances numbered 0 to `K` with cut `i` at
//! `R sqrt(i / K)`, where `R` is the radius at the widest level. The
//! corners whose two numbers add up to `m` are then on the circle through
//! cut `m`, which is ring `m`. A level is cut across z wherever the outline
//! is as wide as a ring, and that cut is numbered `K - m`. A corner is in
//! the solid where its three numbers add up to `K` or less, and every
//! corner of the surface is on the outline.
//!
//! The rule needs the numbers across z to rise going up, which they do
//! where the outline narrows. A span that widens going up is built upside
//! down and turned over. Two spans meet at a cut they share, with the one
//! ring for both, so the surface carries on across it.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, mirrored, Cut, Round, HOLLOW_RADIUS, SLACKS};
use crate::solid::Solid;

const KINDS: &[&str] = &["pointed", "onion", "vase", "frustum"];
const POINTED: i64 = 0;
const ONION: i64 = 1;
const VASE: i64 = 2;
const FRUSTUM: i64 = 3;

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve" {
        /// Which outline is turned.
        kind: Kind::Choice(KINDS) => 0,
        /// Its size along x where it is widest, in microbricks.
        width: Kind::Whole { min: 4, max: LONGEST as i64 } => 48,
        /// Its size along y where it is widest.
        depth: Kind::Whole { min: 4, max: LONGEST as i64 } => 48,
        /// Its height.
        height: Kind::Whole { min: 4, max: LONGEST as i64 } => 40,
        /// How wide its narrow part is, in hundredths of its widest: an
        /// onion's foot, a vase's neck, a frustum's top. A pointed dome
        /// has none.
        neck: Kind::Whole { min: 0, max: 100 } => 60; if |form| form.kind != POINTED,
        /// Whether it is only its surface, open at its flat ends.
        hollow: Kind::Flag => 0,
        /// How thick a hollow one's wall is where it is widest.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4; if |form| form.hollow != 0,
    }
}

/// How the surface's distance from the axis goes from its value at the
/// foot of a span to its value at the top: each gives the share of the
/// change made by a share of the way up, and only ever rises.
#[derive(Clone, Copy)]
enum Ease {
    /// Evenly: a straight side.
    Line,
    /// Fast, then slowing until the side is upright at the top.
    Out,
    /// From an upright side, faster and faster.
    In,
    /// From an upright side to an upright side: an S.
    Both,
    /// An arc of a circle whose middle is on the level of the foot, this
    /// many radii beyond the axis: a pointed arch's side. With none it is
    /// a quarter of a circle.
    Arc(f64),
}

impl Ease {
    fn at(self, way: f64) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        match self {
            Ease::Line => way,
            Ease::Out => (way * FRAC_PI_2).sin(),
            Ease::In => 1.0 - (way * FRAC_PI_2).cos(),
            Ease::Both => (1.0 - (way * PI).cos()) / 2.0,
            Ease::Arc(beyond) => {
                let reach = (1.0 + beyond).powi(2) - way * way * (1.0 + 2.0 * beyond);
                1.0 + beyond - reach.max(0.0).sqrt()
            }
        }
    }
}

/// A part of an outline: from a share of the height to another, the
/// distance from the axis goes from one share of the widest to another.
struct Span {
    heights: [f64; 2],
    radii: [f64; 2],
    ease: Ease,
}

/// The cuts along x and y outward from the axis, and across z from the
/// ground up for each span, with whether the span widens going up.
type Cuts = ([Vec<Cut>; 2], Vec<(Vec<Cut>, bool)>);

impl Revolve {
    /// Holds the settings to what can be built. A hollow one too narrow
    /// for a wall and a space inside is made wide enough. Its wall is a
    /// whole number of the solid's numbers thick, so a thickness between
    /// two of those is built as the nearer.
    pub fn settle(&mut self) {
        if self.hollow == 0 {
            return;
        }
        self.width = self.width.max(2 * HOLLOW_RADIUS);
        self.depth = self.depth.max(2 * HOLLOW_RADIUS);
        // What is built is shown only if asking for that builds the same:
        // the numbers a solid is cut into depend on the thickness too.
        let numbers = self.numbers();
        if let Some((count, Some(wall))) = numbers {
            let built = Revolve { thickness: self.round().thickness(count, wall), ..*self };
            if built.numbers() == numbers {
                *self = built;
            }
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Revolve> {
        None
    }

    /// A dot on each side and one on the top.
    pub fn handles(&self) -> Vec<Handle> {
        super::sized_handles()
    }

    /// Its radii where it is widest, and how far its axis is from a
    /// lattice plane along x and y: half a microbrick where a size is odd.
    fn radii(&self) -> ([f64; 2], [f64; 2]) {
        let sizes = [self.width, self.depth];
        (sizes.map(|size| size as f64 / 2.0), sizes.map(|size| (size % 2) as f64 / 2.0))
    }

    /// Its least radius where it is widest.
    fn least(&self) -> f64 {
        self.radii().0.into_iter().fold(f64::INFINITY, f64::min)
    }

    /// Its outline, from the ground up.
    ///
    /// - A pointed dome is the side of a pointed arch: an arc from the
    ///   foot to the apex, whose middle is further beyond the axis the
    ///   taller the dome. No taller than half its width, it is round.
    /// - An onion swells from its foot to its widest a third of the way
    ///   up, then draws in to a point by an S.
    /// - A vase swells from its foot to its belly, draws in to its neck by
    ///   an S, and opens a little to its lip.
    /// - A frustum's side is straight, from its foot to its top.
    fn spans(&self) -> Vec<Span> {
        let neck = self.neck as f64 / 100.0;
        let span = |heights, radii, ease| Span { heights, radii, ease };
        match self.kind {
            ONION => vec![
                span([0.0, 1.0 / 3.0], [neck, 1.0], Ease::Out),
                span([1.0 / 3.0, 1.0], [1.0, 0.0], Ease::Both),
            ],
            VASE => vec![
                span([0.0, 0.4], [(1.0 + neck) / 2.0, 1.0], Ease::Out),
                span([0.4, 0.85], [1.0, neck], Ease::Both),
                span([0.85, 1.0], [neck, neck + (1.0 - neck) * 0.35], Ease::In),
            ],
            FRUSTUM => vec![span([0.0, 1.0], [1.0, neck], Ease::Line)],
            _ => {
                // The arc reaches the apex from a middle this far beyond
                // the axis, in radii: none for a dome as tall as a radius.
                let tall = self.height as f64 / self.least();
                let beyond = ((tall * tall - 1.0) / 2.0).max(0.0);
                vec![span([0.0, 1.0], [1.0, 0.0], Ease::Arc(beyond))]
            }
        }
    }

    /// What decides how many numbers it is cut into, as for an
    /// ellipsoid: its least radius, and a hollow one's thickness.
    fn round(&self) -> Round {
        let wall = (self.hollow != 0).then_some(self.thickness as f64);
        Round { least: self.least(), wall }
    }

    /// Its cuts (see [`Revolve::cut`]), with how many numbers they have:
    /// as many as are wanted, or as many fewer as the lattice has room
    /// for. A span that is low and changes much in width has no room for
    /// a cut at every ring.
    fn cuts(&self) -> Option<(usize, Cuts)> {
        (1..=self.round().wanted()).rev().find_map(|count| Some((count, self.cut(count)?)))
    }

    /// How many numbers it is cut into, and how many of them a hollow
    /// one's wall is thick.
    fn numbers(&self) -> Option<(usize, Option<usize>)> {
        let count = self.cuts()?.0;
        Some((count, self.round().wall(count)))
    }

    /// The cuts along x and y outward from the axis, numbered 0 to
    /// `count`, and across z from the ground up for each span: those with
    /// each cut's ring, and whether the span widens going up. `None` if
    /// the lattice has no room for that many.
    fn cut(&self, count: usize) -> Option<Cuts> {
        let (radii, first) = self.radii();
        let first_u: [f64; 2] = std::array::from_fn(|k| (first[k] / radii[k]).powi(2));
        let step_u = (1.0 - first_u[0] - first_u[1]) / count as f64;
        let axis = |k: usize| {
            SLACKS.into_iter().find_map(|slack| {
                let (radius, first) = (radii[k], first[k]);
                numbered::cuts(radius, radius, first, count, first_u[k], step_u, slack, &[])
            })
        };
        let plan = [axis(0)?, axis(1)?];
        // How wide each ring is, as a share of the widest: read along the
        // axis that is cut finest, where the corners are.
        let fine = if radii[0] <= radii[1] { 0 } else { 1 };
        let ring = |m: usize| plan[fine][m] / radii[fine];
        // The ring nearest a width. Only no width at all is ring 0.
        let nearest = |wide: f64| {
            let off = |m: &usize| (ring(*m) - wide).abs();
            let from = (wide > 0.0 && count > 0) as usize;
            (from..=count).min_by(|a, b| off(a).total_cmp(&off(b))).expect("a ring")
        };
        let high = self.height as f64;
        let mut spans = Vec::new();
        for span in self.spans() {
            let [foot, top] = span.heights.map(|share| (share * high).round() as i32);
            let [from, to] = span.radii.map(nearest);
            let rings = from.abs_diff(to);
            if top - foot < rings.max(1) as i32 {
                return None;
            }
            let (wide_from, wide_to) = (ring(from), ring(to));
            // The height a ring is met at: found by halving, since the
            // width only rises or only falls along a span.
            let met = |m: usize| {
                let share = (ring(m) - wide_from) / (wide_to - wide_from);
                let (mut low, mut up) = (0.0, 1.0);
                for _ in 0..40 {
                    let middle = (low + up) / 2.0;
                    if span.ease.at(middle) < share {
                        low = middle
                    } else {
                        up = middle
                    }
                }
                foot as f64 + low * (top - foot) as f64
            };
            // Each cut on the lattice nearest where its ring is met, a
            // microbrick at least from the cut before it and with room
            // left for those after it. A span of one ring is upright: a
            // cut at its foot and one at its top, of that ring both.
            let last = rings.max(1);
            let mut cuts: Vec<Cut> = Vec::with_capacity(last + 1);
            for i in 0..=last {
                let m = if to >= from { from + i.min(rings) } else { from - i };
                let ends = (foot + i as i32, top - (last - i) as i32);
                let at = match i {
                    0 => foot,
                    _ if i == last => top,
                    _ => (met(m).round() as i32).clamp(ends.0, ends.1).max(cuts[i - 1].0 + 1),
                };
                cuts.push((at, (count - m) as i32));
            }
            spans.push((cuts, to > from));
        }
        let outward = |k: usize| -> Vec<Cut> {
            plan[k].iter().enumerate().map(|(i, t)| ((t - first[k]) as i32, i as i32)).collect()
        };
        Some(([outward(0), outward(1)], spans))
    }

    /// Its solid: bricks, as the numbered cuts give them.
    ///
    /// A hollow one is the solid less the corners its wall's numbers or
    /// more under the surface, as a hollow ellipsoid is. Its inside is
    /// then round at every level too. A level with no more rings than the
    /// wall has numbers is solid: a point is, and so is a narrow neck.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let Some((count, ([x, y], spans))) = self.cuts() else { return Solid::default() };
        let wall = self.round().wall(count).map(|wall| wall as i32);
        let (xs, ys) = (mirrored(self.width, &x), mirrored(self.depth, &y));
        let over = |n: [i32; 3]| n[0] + n[1] + n[2] - count as i32;
        let mut bricks = Vec::new();
        for (cuts, widens) in spans {
            let (foot, top) = (cuts[0].0, cuts[cuts.len() - 1].0);
            if !widens {
                bricks.extend(numbered::bricks([&xs, &ys, &cuts], over, wall, colour));
                continue;
            }
            // Built upside down between the same two heights, and turned
            // over.
            let down: Vec<Cut> = cuts.iter().rev().map(|&(at, n)| (foot + top - at, n)).collect();
            let built = numbered::bricks([&xs, &ys, &down], over, wall, colour);
            bricks.extend(built.iter().map(|brick| brick.across(2, foot + top)));
        }
        Solid { bricks: merge(bricks), ..Solid::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Form;
    use super::*;
    use crate::Brick;

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// The true volume of an outline turned round its axis: thin discs,
    /// one on another.
    fn truly(made: &Revolve) -> f64 {
        let (radii, _) = made.radii();
        let high = made.height as f64;
        let disc = |span: &Span, way: f64| {
            let wide = span.radii[0] + (span.radii[1] - span.radii[0]) * span.ease.at(way);
            std::f64::consts::PI * radii[0] * radii[1] * wide * wide
        };
        let of = |span: &Span| {
            let thick = (span.heights[1] - span.heights[0]) * high / 1000.0;
            (0..1000).map(|i| disc(span, (i as f64 + 0.5) / 1000.0) * thick).sum::<f64>()
        };
        made.spans().iter().map(of).sum()
    }

    /// Every kind fills the box its sizes give, standing on the ground,
    /// and has nearly the volume of the true solid.
    #[test]
    fn each_kind_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for kind in 0..KINDS.len() as i64 {
            for (width, depth, height) in [(48, 48, 40), (64, 64, 90), (41, 41, 57), (60, 40, 50)] {
                let made = Revolve { kind, width, depth, height, ..Revolve::default() };
                let name = format!("{} {width} by {depth} by {height}", KINDS[kind as usize]);
                let (low, high) = Form::Revolve(made).bounds();
                let (half, deep) = ((width / 2) as i32, (depth / 2) as i32);
                assert_eq!(low, [-half, -deep, 0], "{name}");
                assert_eq!(high, [width as i32 - half, depth as i32 - deep, height as i32]);
                let share = volume(&made.solid([0; 4]).bricks) / truly(&made);
                assert!((0.9..1.1).contains(&share), "{name}: {share:.3} of the true volume");
            }
        }
    }

    /// Each kind is its own mirror image across both upright planes
    /// through its axis, brick for brick.
    #[test]
    fn it_is_the_same_in_every_quarter() {
        for kind in 0..KINDS.len() as i64 {
            let made = Revolve { kind, ..Revolve::default() };
            let bricks = made.solid([0; 4]).bricks;
            for axis in 0..2 {
                let mut turned: Vec<Brick> = bricks.iter().map(|b| b.across(axis, 0)).collect();
                let mut same = bricks.clone();
                let key = |b: &Brick| (b.min, b.ext, b.shape);
                turned.sort_by_key(key);
                same.sort_by_key(key);
                assert_eq!(turned, same, "{} across axis {axis}", KINDS[kind as usize]);
            }
        }
    }

    /// Hollow, it is a wall round a space: less than the solid, and a
    /// dome has nothing by its axis on the ground. The thickness shown is
    /// the one built.
    #[test]
    fn a_hollow_one_is_a_wall_round_a_space() {
        for kind in 0..KINDS.len() as i64 {
            let mut made = Revolve { kind, hollow: 1, ..Revolve::default() };
            made.settle();
            let name = KINDS[kind as usize];
            let shell = made.solid([0; 4]).bricks;
            let solid = Revolve { hollow: 0, ..made }.solid([0; 4]).bricks;
            let share = volume(&shell) / volume(&solid);
            assert!((0.1..0.75).contains(&share), "{name}: {share:.3} of the solid");
            // A dome's foot is as wide as the dome, so the space inside
            // reaches its axis: the box beside the axis there is empty.
            let by_axis = |b: &Brick| (0..3).all(|a| b.min[a] <= 0 && b.max()[a] >= 1);
            assert!(kind != 0 || !shell.iter().any(by_axis), "a dome is open underneath");
            let mut settled = made;
            settled.settle();
            assert_eq!(settled, made, "{name}: what is shown builds the same");
        }
    }

    /// A frustum with a top as wide as its foot is a cylinder, and one
    /// with no top is a cone, which comes to a point.
    #[test]
    fn a_frustum_is_a_cylinder_or_a_cone_at_its_ends() {
        let made = |neck: i64| Revolve { kind: FRUSTUM, neck, ..Revolve::default() };
        let disc = std::f64::consts::PI * 24.0 * 24.0 * 40.0;
        let share = |neck: i64| volume(&made(neck).solid([0; 4]).bricks) / disc;
        assert!((0.95..1.05).contains(&share(100)), "a cylinder: {:.3}", share(100));
        assert!((0.3..0.36).contains(&share(0)), "a cone: {:.3}", share(0));
    }
}
