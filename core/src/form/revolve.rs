//! The revolve: an outline turned round an upright axis. A dome, a bell,
//! a vase, a cone, a cylinder and a hat with its brim turned up are all
//! revolves.
//!
//! The outline is a smooth curve through three control points, each a
//! distance from the axis and a height (see [`Revolve::outline`]). The
//! solid is what lies between the curve and the axis, the curve being
//! closed from each of its ends to the axis (see [`Revolve::closed`]).
//!
//! It is built whole, with no steps, on cuts like the sphere's. Seen from
//! above every level is circles, `x² + y² = r²`: a sum of one term for
//! each axis. So x and y are cut as a sphere's are, at distances numbered
//! 0 to `K` with cut `i` at `R sqrt(i / K)`, where `R` is as far out as
//! the outline reaches. The corners whose two numbers add up to `m` are
//! then on the circle through cut `m`, which is ring `m`. Across z it is
//! cut at every height where the outline crosses a ring. So wherever the
//! surface passes a ring, it passes through corners of the cuts' boxes.
//!
//! Each corner is then in the solid or out of it, going by its ring and
//! its height, and each box is filled with the bricks that have its
//! corners in the solid for their own (see [`crate::shape::pieces`]). Most
//! boxes take one brick. A box at the bottom of a dip in the surface, or
//! at the top of a ridge, takes two. Neighbouring boxes share their
//! corners, so their bricks meet along every edge and the surface has no
//! steps, whichever way the outline turns.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, mirrored, Round, HOLLOW_RADIUS, SLACKS};
use crate::shape::{pieces, rest, shape, CUBE};
use crate::solid::Solid;
use crate::Brick;

/// How many control points the outline has.
const POINTS: usize = 3;

// The control points are set by their dots: the panel does not list them.
const RADIUS: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 / 2 };
const HEIGHT: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 };

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve" {
        /// How far the surface is from the axis at the first control
        /// point, in microbricks.
        radius_1: RADIUS => 24,
        /// How high the first control point is above the ground.
        height_1: HEIGHT => 0,
        /// The same for the second control point, and for the third.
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

impl Revolve {
    /// The control points, in turn.
    fn points(&self) -> [Point; POINTS] {
        std::array::from_fn(|point| [0, 1].map(|part| self.get(2 * point + part) as f64))
    }

    /// Its radius where its control points are widest.
    fn widest(&self) -> i64 {
        (0..POINTS).map(|point| self.get(2 * point)).max().expect("it has points")
    }

    /// Holds the settings to what can be built. It is somewhere wide
    /// enough to hold a brick, and a hollow one wide enough
    /// for a wall and a space inside: one too narrow is made that wide,
    /// every point in proportion. A hollow one's wall is a whole number of
    /// the solid's numbers thick, so a thickness between two of those is
    /// built as the nearer.
    pub fn settle(&mut self) {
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
        let numbers = |made: &Revolve| {
            let count = made.round().wanted();
            (count, made.round().wall(count))
        };
        if let (count, Some(wall)) = numbers(self) {
            let built = Revolve { thickness: self.round().thickness(count, wall), ..*self };
            if numbers(&built) == numbers(self) {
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
            aside: Some((2, false, 2 * (self.get(2 * point + 1) - self.foot()))),
            also: Some((2 * point + 1, 2, true)),
            ..Handle::new(2 * point, 0, true)
        };
        (0..POINTS).map(point).collect()
    }

    /// Its outline: the points of a smooth curve through the control
    /// points in turn.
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
    /// The curve is held to its own side of the axis.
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
                outline.push([at[0].max(0.0), at[1]]);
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

    /// The lowest lattice plane it reaches down to.
    fn foot(&self) -> i64 {
        self.outline().iter().map(|point| point[1]).fold(f64::INFINITY, f64::min).round() as i64
    }

    /// What decides how many numbers it is cut into, as for a sphere: its
    /// radius where it is widest, and a hollow one's thickness.
    fn round(&self) -> Round {
        let wall = (self.hollow != 0).then_some(self.thickness as f64);
        Round { least: self.reach() as f64, wall }
    }

    /// The outline closed into a loop round the solid's half section: the
    /// curve, joined from each of its ends to the axis.
    ///
    /// An end is joined to the axis by a level line: a vase's top is flat
    /// across, and so is a dome's foot. An end whose level line would pass
    /// through the curve is joined straight down to the curve's lowest
    /// level instead, and along that to the axis. That is a brim that
    /// turns up: what is above its dip is then left open, and the hat is
    /// solid under its surface.
    fn closed(&self) -> Vec<Point> {
        let outline = self.outline();
        let lowest = outline.iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
        // Whether a level line from a point to the axis meets a step of
        // the curve that the point is no end of.
        let barred = |end: Point| {
            outline.windows(2).any(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let crosses = (a[1] < end[1]) != (b[1] < end[1]) && a != end && b != end;
                crosses && a[0] + (end[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) < end[0]
            })
        };
        // From an end to the axis, the end first.
        let joined = |end: Point| match barred(end) {
            true => vec![[end[0], lowest], [0.0, lowest]],
            false => vec![[0.0, end[1]]],
        };
        let (first, last) = (outline[0], outline[outline.len() - 1]);
        let (before, after) = (joined(first), joined(last));
        before.into_iter().rev().chain(outline).chain(after).collect()
    }

    /// The heights at which a ring this far from the axis goes into the
    /// solid and comes out of it again, in turn from the lowest, on the
    /// lattice: where the upright line at that distance crosses the closed
    /// outline.
    fn crossings(closed: &[Point], far: f64) -> Vec<i32> {
        let steps = (0..closed.len()).map(|at| (closed[at], closed[(at + 1) % closed.len()]));
        // A step crosses where its ends are either side.
        let crossed = steps.filter(|(a, b)| (a[0] <= far) != (b[0] <= far));
        let mut heights: Vec<i32> = crossed
            .map(|(a, b)| (a[1] + (far - a[0]) / (b[0] - a[0]) * (b[1] - a[1])).round() as i32)
            .collect();
        heights.sort_unstable();
        heights
    }

    /// Its solid: bricks, a box of the cuts at a time.
    ///
    /// A hollow one is the solid less the corners its wall's numbers or
    /// more of rings in from the surface, as a hollow sphere is. A level
    /// with no more rings than the wall has numbers is solid: near the
    /// axis it is, and so is a slim neck.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let (reach, count) = (self.reach(), self.round().wanted());
        let step = 1.0 / count as f64;
        let plan = SLACKS.into_iter().find_map(|slack| {
            numbered::cuts(reach as f64, reach as f64, 0.0, count, 0.0, step, slack, &[])
        });
        let Some(plan) = plan else { return Solid::default() };
        let closed = self.closed();
        // Ring 0 is the axis itself, which the outline is closed along,
        // and the last ring is as far out as the outline reaches: each is
        // taken a hair inside, where it is plainly in or out.
        let widest = closed.iter().map(|point| point[0]).fold(0.0, f64::max);
        let within = |far: &f64| far.clamp(1e-6, (widest - 1e-6).max(1e-6));
        let rings: Vec<Vec<i32>> =
            plan.iter().map(|far| Self::crossings(&closed, within(far))).collect();
        let mut levels = rings.concat();
        levels.sort_unstable();
        levels.dedup();
        // Whether the corner on a ring at a level is in the solid: between
        // where the ring goes in and where it next comes out.
        let holds = |ring: usize, level: i32| {
            rings.get(ring).is_some_and(|crossed| {
                crossed.chunks_exact(2).any(|pair| pair[0] <= level && level <= pair[1])
            })
        };
        let wall = self.round().wall(count);
        let outward: Vec<_> =
            plan.iter().enumerate().map(|(i, far)| (*far as i32, i as i32)).collect();
        let across = mirrored(2 * reach, &outward);
        let mut bricks = Vec::new();
        for x in across.windows(2) {
            for y in across.windows(2) {
                for z in levels.windows(2) {
                    // The corners of the box that are in the solid, or
                    // with `deep` that many rings in from being out of it:
                    // bit 0 of a corner is its side along x, bit 1 along
                    // y, bit 2 along z.
                    let mask = |deep: usize| {
                        let ring = |c: usize| (x[c & 1].1 + y[c >> 1 & 1].1) as usize + deep;
                        (0..8)
                            .filter(|c| holds(ring(*c), z[c >> 2]))
                            .fold(0, |mask, c| mask | 1 << c)
                    };
                    let (outer, hollow) = (mask(0), wall.map_or(0, mask));
                    // A box the hollow cuts through holds what is left of
                    // it, if the solid has all of the box.
                    let filled = match shape(hollow) {
                        Some(_) if outer == CUBE => rest(hollow),
                        _ => Some(outer),
                    };
                    for &shape in filled.map_or(&[][..], pieces) {
                        let ext = [x[1].0 - x[0].0, y[1].0 - y[0].0, z[1] - z[0]].map(|e| e as u16);
                        let min = [x[0].0, y[0].0, z[0]];
                        bricks.push(Brick { min, ext, shape, material: 0, colour });
                    }
                }
            }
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
    /// cylinder, a ball, and a hat whose brim dips and turns up.
    const OUTLINES: [(&str, [[i64; 2]; POINTS]); 7] = [
        ("dome", [[24, 0], [20, 24], [0, 40]]),
        ("bell", [[30, 0], [14, 22], [0, 44]]),
        ("vase", [[12, 0], [26, 30], [14, 70]]),
        ("cone", [[30, 0], [15, 30], [0, 60]]),
        ("cylinder", [[20, 0], [20, 20], [20, 40]]),
        ("ball", [[0, 0], [24, 24], [0, 48]]),
        ("hat", [[0, 30], [16, 4], [36, 12]]),
    ];

    /// The true volume of the closed outline turned round its axis: a
    /// slice for each step of it, added up with their signs.
    fn truly(made: &Revolve) -> f64 {
        let closed = made.closed();
        let slice = |at: usize| {
            let (a, b) = (closed[at], closed[(at + 1) % closed.len()]);
            std::f64::consts::PI * (a[0] * a[0] + a[0] * b[0] + b[0] * b[0]) / 3.0 * (b[1] - a[1])
        };
        (0..closed.len()).map(slice).sum::<f64>().abs()
    }

    /// The curve goes through every control point, stays on its side of
    /// the axis, and meets the axis level.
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
            let heights = made.outline().into_iter().map(|point| point[1]);
            let ends =
                heights.fold((f64::MAX, f64::MIN), |(a, b), high| (a.min(high), b.max(high)));
            assert_eq!(
                (low[0], low[1], high[0], high[1]),
                (-reach, -reach, reach, reach),
                "{name}"
            );
            assert!(
                (low[2] as f64 - ends.0).abs() <= 1.0 && (high[2] as f64 - ends.1).abs() <= 1.0
            );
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
            // A hat is thin at its brim, which a wall leaves nearly whole.
            assert!((0.1..0.9).contains(&share), "{name}: {share:.3} of the solid");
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

    /// A dip in the surface is built as a dip: a hat whose brim turns up
    /// has nothing over the lowest part of its brim, and is whole under
    /// it. Its surface there has no brick with a level top or bottom but
    /// at its foot: every box at the dip is filled to its corners.
    #[test]
    fn a_dip_is_built_as_a_dip() {
        let hat = made([[0, 30], [16, 4], [36, 12]]);
        let bricks = hat.solid([0; 4]).bricks;
        let holds = |p: [i32; 3]| {
            bricks.iter().any(|b| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]))
        };
        // Out along x: the crown is high at the axis, the brim low 16 out
        // and higher again at its rim.
        let top = |x: i32| (0..40).rev().find(|z| holds([x, 0, *z])).map_or(0, |z| z + 1);
        assert!(top(1) > 24 && top(16) < 9 && top(33) > top(16) + 3, "{:?}", [1, 16, 33].map(top));
        // Each kind of brick two of which fill a box at a dip or a ridge
        // is there, and no box is left open under the surface.
        assert!((0..35).all(|x| holds([x, 0, 4]) || top(x) <= 4), "whole under its surface");
    }

    /// A revolve with no width anywhere is given some. Each point has a
    /// dot where it is, which moves it both ways.
    #[test]
    fn it_is_given_some_width_and_each_point_has_a_dot() {
        let mut made = made([[0, 30], [0, 10], [0, 11]]);
        made.settle();
        assert_eq!(made.points(), [[0.0, 30.0], [1.0, 10.0], [0.0, 11.0]]);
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
