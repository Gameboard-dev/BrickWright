//! The revolve: an outline turned round an upright axis. A dome, an onion
//! dome, a vase, a cone and a cylinder are all revolves.
//!
//! The outline is given by control points, evenly spaced up the height:
//! at each, how far the surface is from the axis. A smooth curve goes
//! through them, and between two points it only widens or only narrows
//! (see [`Revolve::spans`]), so the outline has no bulge that no point
//! asks for.
//!
//! It is built by the numbered cuts of [`crate::numbered`], whole, with no
//! steps, as the sphere is. Seen from above every level is a circle,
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

/// How many control points the outline has.
const POINTS: usize = 7;
/// The place of the first control point's radius in the table.
const FIRST: usize = 1;

const RADIUS: Kind = Kind::Whole { min: 0, max: LONGEST as i64 / 2 };

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve" {
        /// Its height. The control points are evenly spaced up it.
        height: Kind::Whole { min: 2 * (POINTS as i64 - 1), max: LONGEST as i64 } => 48,
        /// How far the surface is from the axis at the ground, in
        /// microbricks.
        radius_1: RADIUS => 24,
        /// The same a sixth of the way up, and so on to the top.
        radius_2: RADIUS => 23,
        radius_3: RADIUS => 22,
        radius_4: RADIUS => 19,
        radius_5: RADIUS => 15,
        radius_6: RADIUS => 9,
        /// How far the surface is from the axis at the top: none for a
        /// point.
        radius_7: RADIUS => 0,
        /// Whether it is only its surface, open at its flat ends.
        hollow: Kind::Flag => 0,
        /// How thick a hollow one's wall is where it is widest.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4; if |form| form.hollow != 0,
    }
}

/// A part of the outline between two control points: from one height to
/// another, the distance from the axis goes from one share of the widest
/// to another, leaving the first and reaching the second at these slopes.
/// A slope is how fast the distance changes there, as a multiple of how
/// fast it would change if the side were straight between the two.
struct Span {
    heights: [i32; 2],
    radii: [f64; 2],
    slopes: [f64; 2],
}

impl Span {
    /// The share of the span's change in distance that is made by a share
    /// of the way up it: the cubic that leaves and arrives at its slopes.
    /// https://en.wikipedia.org/wiki/Cubic_Hermite_spline
    fn at(&self, way: f64) -> f64 {
        let (square, cube) = (way * way, way * way * way);
        let [leaves, arrives] = self.slopes;
        (cube - 2.0 * square + way) * leaves
            + (3.0 * square - 2.0 * cube)
            + (cube - square) * arrives
    }
}

/// The cuts outward from the axis, which x and y share, and across z from
/// the ground up for each span, with whether the span widens going up.
type Cuts = (Vec<Cut>, Vec<(Vec<Cut>, bool)>);

impl Revolve {
    /// The control points' distances from the axis, from the ground up.
    fn points(&self) -> [i64; POINTS] {
        std::array::from_fn(|point| self.get(FIRST + point))
    }

    /// Its radius where it is widest.
    fn widest(&self) -> i64 {
        self.points().into_iter().max().expect("it has points")
    }

    /// Holds the settings to what can be built. It is somewhere wide
    /// enough to hold a brick, and a hollow one wide enough for a wall and
    /// a space inside: one too narrow is made that wide, every point in
    /// proportion. A hollow one's wall is a whole number of the solid's
    /// numbers thick, so a thickness between two of those is built as the
    /// nearer.
    pub fn settle(&mut self) {
        let (least, widest) = (if self.hollow != 0 { HOLLOW_RADIUS } else { 1 }, self.widest());
        if widest < least {
            for point in 0..POINTS {
                let grown = if widest == 0 { least } else { self.get(FIRST + point) * least };
                self.set(FIRST + point, (grown + widest.max(1) - 1) / widest.max(1));
            }
        }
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

    /// A dot for each control point, on the surface at the point's height,
    /// which moves in and out; and a dot on the top for the height.
    pub fn handles(&self) -> Vec<Handle> {
        let (widest, heights) = (self.widest(), self.heights());
        let point = |point: usize| Handle {
            anchored: false,
            inset: widest - self.get(FIRST + point),
            aside: Some((2, false, 2 * heights[point] as i64)),
            ..Handle::new(FIRST + point, 0, true)
        };
        (0..POINTS).map(point).chain([Handle::new(0, 2, true)]).collect()
    }

    /// The height of each control point: evenly spaced, on the lattice.
    fn heights(&self) -> [i32; POINTS] {
        let last = POINTS as i64 - 1;
        std::array::from_fn(|point| ((2 * point as i64 * self.height + last) / (2 * last)) as i32)
    }

    /// Its outline, from the ground up: a span between each control point
    /// and the next.
    ///
    /// The curve through the points is smooth, and never turns back
    /// between two of them: where the points go on widening, or go on
    /// narrowing, it passes through each at a slope between those of the
    /// straight lines either side, and where they change from one to the
    /// other, it is upright there. So each span only widens or only
    /// narrows, which is what the cuts need, and a point dragged out makes
    /// a bulge at that point and nowhere else.
    /// https://en.wikipedia.org/wiki/Monotone_cubic_interpolation
    fn spans(&self) -> Vec<Span> {
        let widest = self.widest().max(1) as f64;
        let radii = self.points().map(|radius| radius as f64 / widest);
        let heights = self.heights();
        // How fast the distance changes along each span, were its side
        // straight.
        let straight: Vec<f64> = (0..POINTS - 1)
            .map(|span| {
                (radii[span + 1] - radii[span]) / (heights[span + 1] - heights[span]) as f64
            })
            .collect();
        // How fast it changes at each point: between its two spans the
        // harmonic mean of theirs, which is nothing where they disagree.
        // At an end, the end span's own, carried on from the next.
        let within = |a: f64, b: f64| if a * b > 0.0 { 2.0 * a * b / (a + b) } else { 0.0 };
        let end = |own: f64, next: f64| {
            let carried = (3.0 * own - next) / 2.0;
            match carried * own > 0.0 {
                false => 0.0,
                true if own * next <= 0.0 && carried.abs() > 3.0 * own.abs() => 3.0 * own,
                true => carried,
            }
        };
        let last = POINTS - 2;
        let slope = |point: usize| match point {
            0 => end(straight[0], straight[1]),
            _ if point == POINTS - 1 => end(straight[last], straight[last - 1]),
            _ => within(straight[point - 1], straight[point]),
        };
        (0..POINTS - 1)
            .map(|span| {
                // An upright span has no change to share out.
                let level = straight[span];
                let slopes =
                    [span, span + 1]
                        .map(|point| if level == 0.0 { 0.0 } else { slope(point) / level });
                Span {
                    heights: [heights[span], heights[span + 1]],
                    radii: [radii[span], radii[span + 1]],
                    slopes,
                }
            })
            .collect()
    }

    /// What decides how many numbers it is cut into, as for a sphere: its
    /// radius where it is widest, and a hollow one's thickness.
    fn round(&self) -> Round {
        let wall = (self.hollow != 0).then_some(self.thickness as f64);
        Round { least: self.widest() as f64, wall }
    }

    /// Its cuts (see [`Revolve::cut`]), with how many numbers they have:
    /// as many as are wanted, or as many fewer as the lattice has room
    /// for. A span that changes much in width has no room for a cut at
    /// every ring.
    fn cuts(&self) -> Option<(usize, Cuts)> {
        (1..=self.round().wanted()).rev().find_map(|count| Some((count, self.cut(count)?)))
    }

    /// How many numbers it is cut into, and how many of them a hollow
    /// one's wall is thick.
    fn numbers(&self) -> Option<(usize, Option<usize>)> {
        let count = self.cuts()?.0;
        Some((count, self.round().wall(count)))
    }

    /// The cuts outward from the axis, numbered 0 to `count`, and across z
    /// from the ground up for each span: those with each cut's ring, and
    /// whether the span widens going up. `None` if the lattice has no room
    /// for that many.
    fn cut(&self, count: usize) -> Option<Cuts> {
        let widest = self.widest() as f64;
        let step = 1.0 / count as f64;
        let plan = SLACKS
            .into_iter()
            .find_map(|slack| numbered::cuts(widest, widest, 0.0, count, 0.0, step, slack, &[]))?;
        // How wide each ring is, as a share of the widest.
        let ring = |m: usize| plan[m] / widest;
        // The ring nearest a width. Only no width at all is ring 0.
        let nearest = |wide: f64| {
            let off = |m: &usize| (ring(*m) - wide).abs();
            let from = (wide > 0.0 && count > 0) as usize;
            (from..=count).min_by(|a, b| off(a).total_cmp(&off(b))).expect("a ring")
        };
        let mut spans = Vec::new();
        for span in self.spans() {
            let [foot, top] = span.heights;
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
                    if span.at(middle) < share {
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
        let outward = plan.iter().enumerate().map(|(i, far)| (*far as i32, i as i32)).collect();
        Some((outward, spans))
    }

    /// Its solid: bricks, as the numbered cuts give them.
    ///
    /// A hollow one is the solid less the corners its wall's numbers or
    /// more under the surface, as a hollow sphere is. Its inside is
    /// then round at every level too. A level with no more rings than the
    /// wall has numbers is solid: a point is, and so is a narrow neck.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let Some((count, (outward, spans))) = self.cuts() else { return Solid::default() };
        let wall = self.round().wall(count).map(|wall| wall as i32);
        let across = mirrored(2 * self.widest(), &outward);
        let over = |n: [i32; 3]| n[0] + n[1] + n[2] - count as i32;
        let mut bricks = Vec::new();
        for (cuts, widens) in spans {
            let (foot, top) = (cuts[0].0, cuts[cuts.len() - 1].0);
            if !widens {
                bricks.extend(numbered::bricks([&across, &across, &cuts], over, wall, colour));
                continue;
            }
            // Built upside down between the same two heights, and turned
            // over.
            let down: Vec<Cut> = cuts.iter().rev().map(|&(at, n)| (foot + top - at, n)).collect();
            let built = numbered::bricks([&across, &across, &down], over, wall, colour);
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

    /// A revolve of a height with these control points.
    fn made(height: i64, points: [i64; POINTS]) -> Revolve {
        let mut made = Revolve { height, ..Revolve::default() };
        (0..POINTS).for_each(|point| made.set(FIRST + point, points[point]));
        made
    }

    /// Outlines to try: the usual pointed dome, an onion, a vase, a cone
    /// with its top cut off, and a cylinder.
    const OUTLINES: [(&str, i64, [i64; POINTS]); 5] = [
        ("dome", 48, [24, 23, 22, 19, 15, 9, 0]),
        ("onion", 90, [22, 30, 32, 27, 16, 6, 0]),
        ("vase", 80, [16, 24, 23, 17, 11, 10, 14]),
        ("frustum", 48, [30, 27, 24, 21, 18, 15, 12]),
        ("cylinder", 40, [20, 20, 20, 20, 20, 20, 20]),
    ];

    /// The true volume of an outline turned round its axis: thin discs,
    /// one on another.
    fn truly(made: &Revolve) -> f64 {
        let widest = made.widest() as f64;
        let of = |span: &Span| {
            let thick = (span.heights[1] - span.heights[0]) as f64 / 1000.0;
            let disc = |i: i32| {
                let share = span.at((i as f64 + 0.5) / 1000.0);
                let radius = widest * (span.radii[0] + (span.radii[1] - span.radii[0]) * share);
                std::f64::consts::PI * radius * radius * thick
            };
            (0..1000).map(disc).sum::<f64>()
        };
        made.spans().iter().map(of).sum()
    }

    /// The curve goes through every control point, and between two of
    /// them it only widens or only narrows.
    #[test]
    fn the_outline_goes_through_its_points_and_never_turns_back_between_them() {
        for (name, height, points) in OUTLINES {
            let made = made(height, points);
            for (span, at) in made.spans().iter().zip(0..) {
                assert!((span.at(0.0), span.at(1.0)) == (0.0, 1.0), "{name}, span {at}");
                let widest = made.widest() as f64;
                let ends = [points[at], points[at + 1]].map(|radius| radius as f64 / widest);
                assert_eq!(span.radii, ends, "{name}, span {at}");
                let steps: Vec<f64> = (0..=100).map(|i| span.at(i as f64 / 100.0)).collect();
                assert!(
                    steps.windows(2).all(|pair| pair[1] >= pair[0] - 1e-12),
                    "{name}, span {at}"
                );
            }
        }
    }

    /// It is as wide as its widest point and as high as asked, standing
    /// on the ground, and has nearly the volume of the true solid.
    #[test]
    fn it_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for (name, height, points) in OUTLINES {
            let made = made(height, points);
            let (low, high) = Form::Revolve(made).bounds();
            let widest = made.widest() as i32;
            assert_eq!(low, [-widest, -widest, 0], "{name}");
            assert_eq!(high, [widest, widest, height as i32], "{name}");
            let share = volume(&made.solid([0; 4]).bricks) / truly(&made);
            assert!((0.9..1.1).contains(&share), "{name}: {share:.3} of the true volume");
        }
    }

    /// It is its own mirror image across both upright planes through its
    /// axis, brick for brick.
    #[test]
    fn it_is_the_same_in_every_quarter() {
        for (name, height, points) in OUTLINES {
            let bricks = made(height, points).solid([0; 4]).bricks;
            for axis in 0..2 {
                let mut turned: Vec<Brick> = bricks.iter().map(|b| b.across(axis, 0)).collect();
                let mut same = bricks.clone();
                let key = |b: &Brick| (b.min, b.ext, b.shape);
                turned.sort_by_key(key);
                same.sort_by_key(key);
                assert_eq!(turned, same, "{name} across axis {axis}");
            }
        }
    }

    /// Hollow, it is a wall round a space: less than the solid, and a
    /// dome has nothing by its axis on the ground. The thickness shown is
    /// the one built, and one too narrow for a wall is made wide enough.
    #[test]
    fn a_hollow_one_is_a_wall_round_a_space() {
        for (name, height, points) in OUTLINES {
            let mut hollow = Revolve { hollow: 1, ..made(height, points) };
            hollow.settle();
            let shell = hollow.solid([0; 4]).bricks;
            let solid = Revolve { hollow: 0, ..hollow }.solid([0; 4]).bricks;
            let share = volume(&shell) / volume(&solid);
            assert!((0.1..0.8).contains(&share), "{name}: {share:.3} of the solid");
            // A dome's foot is as wide as the dome, so the space inside
            // reaches its axis: the box beside the axis there is empty.
            let by_axis = |b: &Brick| (0..3).all(|a| b.min[a] <= 0 && b.max()[a] >= 1);
            assert!(name != "dome" || !shell.iter().any(by_axis), "a dome is open underneath");
            let mut settled = hollow;
            settled.settle();
            assert_eq!(settled, hollow, "{name}: what is shown builds the same");
        }
        let mut narrow = Revolve { hollow: 1, ..made(48, [4, 4, 3, 3, 2, 1, 0]) };
        narrow.settle();
        assert_eq!(narrow.points(), [12, 12, 9, 9, 6, 3, 0]);
        let mut none = made(48, [0; POINTS]);
        none.settle();
        assert_eq!(none.widest(), 1, "somewhere wide enough for a brick");
    }

    /// A dot stands on the surface at each control point, and moving it
    /// moves that point alone.
    #[test]
    fn each_control_point_has_a_dot_at_its_height_on_the_surface() {
        let made = made(48, [24, 23, 22, 19, 15, 9, 0]);
        let dots = made.handles();
        assert_eq!(dots.len(), POINTS + 1, "and one for the height");
        for (point, dot) in dots[..POINTS].iter().enumerate() {
            assert_eq!(dot.setting, FIRST + point);
            assert_eq!(dot.inset, 24 - made.points()[point]);
            assert_eq!(dot.aside, Some((2, false, 16 * point as i64)), "8 up for each point");
        }
    }
}
