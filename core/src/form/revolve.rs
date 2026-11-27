//! The revolve: an outline turned round an upright axis. A dome, a bell,
//! a vase, a cone and a cylinder are all revolves.
//!
//! The outline is a smooth curve through three control points, each a
//! distance from the axis and a height: its foot, its middle and its top
//! (see [`Revolve::outline`]).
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
//! where the outline narrows. So the outline is taken a run at a time,
//! each a part of it that only widens or only narrows. A run that widens
//! going up is built upside down and turned over. Two runs meet at a cut
//! they share, with the one ring for both, so the surface carries on
//! across it.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, mirrored, Cut, Round, HOLLOW_RADIUS, SLACKS};
use crate::solid::Solid;

/// How many control points the outline has.
const POINTS: usize = 3;

// The control points are set by their dots: the panel does not list them.
const RADIUS: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 / 2 };
const HEIGHT: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 };

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve" {
        /// How far the surface is from the axis at its foot, in
        /// microbricks.
        radius_1: RADIUS => 24,
        /// How high its foot is above the ground.
        height_1: HEIGHT => 0,
        /// The same for the middle control point, and for the top one.
        radius_2: RADIUS => 20,
        height_2: HEIGHT => 24,
        radius_3: RADIUS => 0,
        height_3: HEIGHT => 40,
        /// Whether it is only its surface, open at its flat ends.
        hollow: Kind::Flag => 0,
        /// How thick a hollow one's wall is where it is widest.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4; if |form| form.hollow != 0,
    }
}

/// How many points of the curve are taken between two control points. The
/// curve between two of those is taken as straight.
const FINE: usize = 48;

/// A point of the outline: how far from the axis, and how high.
type Point = [f64; 2];

/// The cuts outward from the axis, which x and y share, and across z from
/// the ground up for each run of the outline, with whether the run widens
/// going up.
type Cuts = (Vec<Cut>, Vec<(Vec<Cut>, bool)>);

impl Revolve {
    /// The control points, from the foot up.
    fn points(&self) -> [Point; POINTS] {
        std::array::from_fn(|point| [0, 1].map(|part| self.get(2 * point + part) as f64))
    }

    /// Its radius where its control points are widest.
    fn widest(&self) -> i64 {
        (0..POINTS).map(|point| self.get(2 * point)).max().expect("it has points")
    }

    /// Holds the settings to what can be built. Each control point is
    /// higher than the one before it, by two microbricks at least. It is
    /// somewhere wide enough to hold a brick, and a hollow one wide enough
    /// for a wall and a space inside: one too narrow is made that wide,
    /// every point in proportion. A hollow one's wall is a whole number of
    /// the solid's numbers thick, so a thickness between two of those is
    /// built as the nearer.
    pub fn settle(&mut self) {
        for point in 1..POINTS {
            let under = self.get(2 * point - 1);
            self.set(2 * point + 1, self.get(2 * point + 1).max(under + 2));
        }
        let (least, widest) = (if self.hollow != 0 { HOLLOW_RADIUS } else { 1 }, self.widest());
        if widest < least {
            for point in 0..POINTS {
                // With no width anywhere, the middle is given some.
                let grown = match widest {
                    0 => least * (point == 1) as i64,
                    _ => (self.get(2 * point) * least + widest - 1) / widest,
                };
                self.set(2 * point, grown);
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

    /// A dot for each control point, on the surface where the point is.
    /// It moves out and in for the point's distance from the axis, and up
    /// and down for its height.
    pub fn handles(&self) -> Vec<Handle> {
        let far = self.reach();
        let point = |point: usize| Handle {
            anchored: false,
            inset: far - self.get(2 * point),
            aside: Some((2, false, 2 * (self.get(2 * point + 1) - self.height_1))),
            also: Some((2 * point + 1, 2, true)),
            ..Handle::new(2 * point, 0, true)
        };
        (0..POINTS).map(point).collect()
    }

    /// Its outline, from the foot up: the points of a smooth curve through
    /// the control points.
    ///
    /// Between two control points the curve is a cubic that leaves the one
    /// and arrives at the other along given directions. At the middle
    /// point the direction is the one half way between the straight lines
    /// to its two neighbours, so the curve turns evenly through it. At an
    /// end on the axis the curve meets the axis square on, which is what
    /// makes the surface smooth there: a dome's top is round, not a point.
    /// At an end off the axis it carries straight on from the way it came.
    /// https://en.wikipedia.org/wiki/Cubic_Hermite_spline
    ///
    /// The curve is held to its own side of the axis, and never comes back
    /// down: a part that would is level.
    fn outline(&self) -> Vec<Point> {
        let points = self.points();
        let towards = |from: Point, to: Point| {
            let (out, up) = (to[0] - from[0], to[1] - from[1]);
            let far = out.hypot(up).max(1e-9);
            ([out / far, up / far], far)
        };
        let chords = [towards(points[0], points[1]), towards(points[1], points[2])];
        let unit = |way: Point| towards([0.0; 2], way).0;
        let middle = unit([0, 1].map(|part| chords[0].0[part] + chords[1].0[part]));
        // An end's direction: level, towards or away from the axis, if it
        // is on the axis; or the chord's own turned back by as much as the
        // middle's direction is turned from it.
        let end = |at: Point, chord: Point, outward: f64| match at[0] == 0.0 {
            true => [outward, 0.0],
            false => unit([0, 1].map(|part| 2.0 * chord[part] - middle[part])),
        };
        let ways = [end(points[0], chords[0].0, 1.0), middle, end(points[2], chords[1].0, -1.0)];
        let mut outline: Vec<Point> = vec![points[0]];
        for span in 0..POINTS - 1 {
            let (from, to, far) = (points[span], points[span + 1], chords[span].1);
            for step in 1..=FINE {
                let way = step as f64 / FINE as f64;
                let (square, cube) = (way * way, way * way * way);
                let ends = [2.0 * cube - 3.0 * square + 1.0, 3.0 * square - 2.0 * cube];
                let ways_by = [(cube - 2.0 * square + way) * far, (cube - square) * far];
                let at: Point = std::array::from_fn(|part| {
                    ends[0] * from[part]
                        + ends[1] * to[part]
                        + ways_by[0] * ways[span][part]
                        + ways_by[1] * ways[span + 1][part]
                });
                let under = outline[outline.len() - 1][1];
                outline.push([at[0].max(0.0), at[1].max(under)]);
            }
        }
        outline
    }

    /// How far from the axis the outline reaches, on the lattice: the
    /// curve can swell past its control points.
    fn reach(&self) -> i64 {
        let widest = self.outline().iter().map(|point| point[0]).fold(0.0, f64::max);
        (widest.round() as i64).max(1)
    }

    /// The outline a run at a time: each a part of it, as points, along
    /// which it only widens or only narrows.
    fn runs(&self) -> Vec<Vec<Point>> {
        let outline = self.outline();
        let mut runs: Vec<Vec<Point>> = vec![vec![outline[0]]];
        for pair in outline.windows(2) {
            let run = runs.last_mut().expect("a run");
            // Which way the run has gone so far, and which way this step
            // goes: a step the other way begins a run.
            let so_far = run[run.len() - 1][0] - run[0][0];
            if so_far * (pair[1][0] - pair[0][0]) < 0.0 {
                runs.push(vec![pair[0]]);
            }
            runs.last_mut().expect("a run").push(pair[1]);
        }
        runs
    }

    /// What decides how many numbers it is cut into, as for a sphere: its
    /// radius where it is widest, and a hollow one's thickness.
    fn round(&self) -> Round {
        let wall = (self.hollow != 0).then_some(self.thickness as f64);
        Round { least: self.reach() as f64, wall }
    }

    /// Its cuts (see [`Revolve::cut`]), with how many numbers they have:
    /// as many as are wanted, or as many fewer as the lattice has room
    /// for. A run that changes much in width over little height has no
    /// room for a cut at every ring.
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
    /// from the ground up for each run: those with each cut's ring, and
    /// whether the run widens going up. `None` if the lattice has no room
    /// for that many.
    fn cut(&self, count: usize) -> Option<Cuts> {
        let reach = self.reach() as f64;
        let step = 1.0 / count as f64;
        let plan = SLACKS
            .into_iter()
            .find_map(|slack| numbered::cuts(reach, reach, 0.0, count, 0.0, step, slack, &[]))?;
        // The ring nearest a width. Only no width at all is ring 0.
        let nearest = |wide: f64| {
            let off = |m: &usize| (plan[*m] - wide).abs();
            let from = (wide > 0.0 && count > 0) as usize;
            (from..=count).min_by(|a, b| off(a).total_cmp(&off(b))).expect("a ring")
        };
        let mut spans = Vec::new();
        for run in self.runs() {
            let (first, last) = (run[0], run[run.len() - 1]);
            let [foot, top] = [first[1], last[1]].map(|high| high.round() as i32);
            let [from, to] = [first[0], last[0]].map(nearest);
            let rings = from.abs_diff(to);
            if top == foot && rings == 0 {
                continue;
            }
            if top - foot < rings.max(1) as i32 {
                return None;
            }
            // The height a ring is met at: on the straight line between
            // the two points of the run that it lies between.
            let met = |m: usize| {
                let past = |point: &Point| (point[0] - plan[m]) * (last[0] - first[0]) >= 0.0;
                let at = run.partition_point(|point| !past(point)).clamp(1, run.len() - 1);
                let (a, b) = (run[at - 1], run[at]);
                let share = if a[0] == b[0] { 0.0 } else { (plan[m] - a[0]) / (b[0] - a[0]) };
                a[1] + share.clamp(0.0, 1.0) * (b[1] - a[1])
            };
            // Each cut on the lattice nearest where its ring is met, a
            // microbrick at least from the cut before it and with room
            // left for those after it. A run of one ring is upright: a
            // cut at its foot and one at its top, of that ring both.
            let ends = rings.max(1);
            let mut cuts: Vec<Cut> = Vec::with_capacity(ends + 1);
            for i in 0..=ends {
                let m = if to >= from { from + i.min(rings) } else { from - i };
                let room = (foot + i as i32, top - (ends - i) as i32);
                let at = match i {
                    0 => foot,
                    _ if i == ends => top,
                    _ => (met(m).round() as i32).clamp(room.0, room.1).max(cuts[i - 1].0 + 1),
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
        let across = mirrored(2 * self.reach(), &outward);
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

    /// A revolve with these control points: each a distance from the axis
    /// and a height.
    fn made(points: [[i64; 2]; POINTS]) -> Revolve {
        let mut made = Revolve::default();
        (0..2 * POINTS).for_each(|at| made.set(at, points[at / 2][at % 2]));
        made
    }

    /// Outlines to try: the usual dome, a bell, a vase, a cone, a
    /// cylinder, and a ball.
    const OUTLINES: [(&str, [[i64; 2]; POINTS]); 6] = [
        ("dome", [[24, 0], [20, 24], [0, 40]]),
        ("bell", [[30, 0], [14, 22], [0, 44]]),
        ("vase", [[12, 0], [26, 30], [14, 70]]),
        ("cone", [[30, 0], [15, 30], [0, 60]]),
        ("cylinder", [[20, 0], [20, 20], [20, 40]]),
        ("ball", [[0, 0], [24, 24], [0, 48]]),
    ];

    /// The true volume of the outline turned round its axis: a slice for
    /// each step of it.
    fn truly(made: &Revolve) -> f64 {
        let slice = |pair: &[Point]| {
            let (a, b) = (pair[0], pair[1]);
            std::f64::consts::PI * (a[0] * a[0] + a[0] * b[0] + b[0] * b[0]) / 3.0 * (b[1] - a[1])
        };
        made.outline().windows(2).map(slice).sum()
    }

    /// The curve goes through every control point, stays on its side of
    /// the axis, never comes back down, and meets the axis level.
    #[test]
    fn the_outline_is_a_smooth_curve_through_its_points() {
        for (name, points) in OUTLINES {
            let made = made(points);
            let outline = made.outline();
            for (at, point) in made.points().into_iter().enumerate() {
                let on = outline[at * FINE];
                assert!((0..2).all(|part| (on[part] - point[part]).abs() < 1e-9), "{name}: {on:?}");
            }
            assert!(outline.iter().all(|point| point[0] >= 0.0), "{name}");
            assert!(outline.windows(2).all(|pair| pair[1][1] >= pair[0][1]), "{name}");
            // Its runs are the whole of it, each widening or narrowing.
            let runs = made.runs();
            assert_eq!(runs.iter().map(|run| run.len() - 1).sum::<usize>(), outline.len() - 1);
            for run in &runs {
                let ways: Vec<f64> = run.windows(2).map(|pair| pair[1][0] - pair[0][0]).collect();
                assert!(ways.iter().all(|w| *w >= 0.0) || ways.iter().all(|w| *w <= 0.0), "{name}");
            }
        }
        // A top on the axis is met level: the last step of the curve rises
        // far less than it comes in.
        let dome = made(OUTLINES[0].1).outline();
        let (last, before) = (dome[dome.len() - 1], dome[dome.len() - 2]);
        assert!((last[1] - before[1]) < 0.1 * (before[0] - last[0]), "{before:?} to {last:?}");
    }

    /// It is as wide as its outline reaches and as high as its points,
    /// and has nearly the volume of the true solid.
    #[test]
    fn it_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for (name, points) in OUTLINES {
            let made = made(points);
            let (low, high) = Form::Revolve(made).bounds();
            let reach = made.reach() as i32;
            assert_eq!(low, [-reach, -reach, points[0][1] as i32], "{name}");
            assert_eq!(high, [reach, reach, points[2][1] as i32], "{name}");
            let share = volume(&made.solid([0; 4]).bricks) / truly(&made);
            assert!((0.9..1.1).contains(&share), "{name}: {share:.3} of the true volume");
        }
    }

    /// It is its own mirror image across both upright planes through its
    /// axis, brick for brick.
    #[test]
    fn it_is_the_same_in_every_quarter() {
        for (name, points) in OUTLINES {
            let bricks = made(points).solid([0; 4]).bricks;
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
        for (name, points) in OUTLINES {
            let mut hollow = Revolve { hollow: 1, ..made(points) };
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
        let mut narrow = Revolve { hollow: 1, ..made([[4, 0], [3, 20], [0, 40]]) };
        narrow.settle();
        assert_eq!(narrow.points().map(|point| point[0]), [12.0, 9.0, 0.0]);
    }

    /// Each control point is kept above the one before it, and a revolve
    /// with no width anywhere is given some. Each point has a dot where it
    /// is, which moves it both ways.
    #[test]
    fn its_points_are_kept_in_order_and_each_has_a_dot() {
        let mut made = made([[0, 30], [0, 10], [0, 11]]);
        made.settle();
        assert_eq!(made.points(), [[0.0, 30.0], [1.0, 32.0], [0.0, 34.0]]);
        let dome = Revolve::default();
        let dots = dome.handles();
        assert_eq!(dots.len(), POINTS);
        for (point, dot) in dots.iter().enumerate() {
            assert_eq!((dot.setting, dot.also), (2 * point, Some((2 * point + 1, 2, true))));
            assert_eq!(dot.inset, dome.reach() - dome.get(2 * point));
            assert_eq!(dot.aside, Some((2, false, 2 * dome.get(2 * point + 1))));
        }
    }
}
