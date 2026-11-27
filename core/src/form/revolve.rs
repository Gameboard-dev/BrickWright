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
use crate::numbered::{self, mirrored, SLACKS};
use crate::shape::{pieces, CUBE};
use crate::solid::Solid;
use crate::Brick;

/// How many control points the outline has.
const POINTS: usize = 3;

// The control points are set by their dots: the panel does not list them.
const RADIUS: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 / 2 };
const HEIGHT: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 };

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve", cut {
        /// How far the surface is from the axis at the first control
        /// point, in microbricks.
        radius_1: RADIUS => 0,
        /// How high the first control point is above the ground.
        height_1: HEIGHT => 30,
        /// The same for the second control point, and for the third.
        radius_2: RADIUS => 16,
        height_2: HEIGHT => 4,
        radius_3: RADIUS => 36,
        height_3: HEIGHT => 12,
        /// Whether it is a wall along its outline, and not all that lies
        /// between the outline and the axis.
        hollow: Kind::Flag => 1,
        /// How thick a hollow one's wall is, in microbricks.
        thickness: Kind::Whole { min: 2, max: LONGEST as i64 } => 8; if |form| form.hollow != 0,
    }
}

/// How many times as many numbers it is cut into as a sphere as wide. The
/// rings are furthest apart at the axis, where a sphere is nearly level
/// and needs none; a revolve can be at its narrowest and steepest there,
/// as at a hat's crown, and wants them closer.
const FINER: f64 = 3.0;

/// How far clear of the surface a control point's dot stands, in
/// microbricks.
const CLEAR: f64 = 2.0;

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

    /// Holds the settings to what can be built: it is somewhere wide
    /// enough to hold a brick, so with no width anywhere its second point
    /// is given some.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.widest() == 0 {
            self.radius_2 = 1;
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Revolve> {
        None
    }

    /// A dot for each control point. It moves out and in for the point's
    /// distance from the axis, and up and down for its height. With Shift,
    /// every point that is off the axis moves out or in with it, so the
    /// whole revolve is made wider or narrower.
    ///
    /// The dot stands off its point, square to the outline there, by half
    /// the wall's thickness and [`CLEAR`] more: outward from the axis, or
    /// upward where the outline is level. On the point itself it would be
    /// inside the wall, where it could not be seen or taken hold of.
    pub fn handles(&self) -> Vec<Handle> {
        // The radii that Shift changes together, by which points are off
        // the axis: bit 0 for the first.
        const EVEN: [&[(usize, i64)]; 8] = [
            &[],
            &[(0, 1)],
            &[(2, 1)],
            &[(0, 1), (2, 1)],
            &[(4, 1)],
            &[(0, 1), (4, 1)],
            &[(2, 1), (4, 1)],
            &[(0, 1), (2, 1), (4, 1)],
        ];
        let off = |point: &usize| self.get(2 * point) > 0;
        let off_axis = (0..POINTS).filter(off).fold(0, |bits, point| bits | 1 << point);
        let (far, foot, outline) = (self.reach(), self.foot(), self.outline());
        let point = |point: usize| {
            // The way the outline runs through the point, from the points
            // of the curve either side of it, and the way square to that.
            let at = point * FINE;
            let (before, after) =
                (outline[at.saturating_sub(1)], outline[(at + 1).min(outline.len() - 1)]);
            let (out, up) = (after[0] - before[0], after[1] - before[1]);
            let long = out.hypot(up).max(1e-9);
            let square =
                if up - out >= 0.0 { [up / long, -out / long] } else { [-up / long, out / long] };
            let off = self.half() + CLEAR;
            let stands = [outline[at][0] + square[0] * off, outline[at][1] + square[1] * off];
            Handle {
                anchored: false,
                even: EVEN[off_axis],
                inset: far - stands[0].round() as i64,
                aside: Some((2, false, 2 * (stands[1].round() as i64 - foot))),
                also: Some((2 * point + 1, 2, true)),
                ..Handle::new(2 * point, 0, true)
            }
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

    /// Half a hollow one's thickness: how far its wall stands out from
    /// its outline on either side.
    fn half(&self) -> f64 {
        if self.hollow != 0 {
            self.thickness as f64 / 2.0
        } else {
            0.0
        }
    }

    /// How far from the axis it reaches, on the lattice: the curve can
    /// swell past its control points, and a wall stands out from it.
    fn reach(&self) -> i64 {
        let widest = self.outline().iter().map(|point| point[0]).fold(0.0, f64::max);
        ((widest + self.half()).round() as i64).max(1)
    }

    /// The lowest lattice plane it reaches down to.
    fn foot(&self) -> i64 {
        let lowest = self.outline().iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
        (lowest - self.half()).round() as i64
    }

    /// How many numbers it is cut into: [`FINER`] times as many as a
    /// sphere as wide, and no more than half its reach, since cuts cannot
    /// be nearer than a microbrick and the rings are that near at the rim
    /// with so many.
    fn count(&self) -> usize {
        let reach = self.reach() as f64;
        ((FINER * 2.0 * reach.sqrt()).min(reach / 2.0).round() as usize).max(1)
    }

    /// For each ring, at these distances from the axis, the heights at
    /// which it goes into a hollow one's wall and comes out of it again,
    /// in turn from the lowest, on the lattice.
    ///
    /// A point is in the wall if it is within half the thickness of the
    /// outline. Near the axis the rings are far apart, and a wall that
    /// climbs steeply between two of them would touch each at a different
    /// height and neither box between: so a ring is also in the wall at
    /// every height the outline is at while it is between that ring and
    /// the next one out. The wall is then whole. Its inner side is thicker
    /// where it is steep and the rings are few, and no more: a crown comes
    /// to a point on the axis, as a cone does.
    fn walled(&self, outline: &[Point], rings: &[f64]) -> Vec<Vec<i32>> {
        let half = self.half();
        let heights = outline.iter().map(|point| point[1]);
        let (low, high) = heights.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let (low, high) = ((low - half).floor() as i32, (high + half).ceil() as i32);
        // How far a point is from a step of the outline, squared.
        let apart = |p: Point, a: Point, b: Point| {
            let (step, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let long = step[0] * step[0] + step[1] * step[1];
            let along = ((to[0] * step[0] + to[1] * step[1]) / long.max(1e-12)).clamp(0.0, 1.0);
            (to[0] - along * step[0]).powi(2) + (to[1] - along * step[1]).powi(2)
        };
        let ring = |m: usize| {
            let far = rings[m];
            let near = |z: i32| {
                outline
                    .windows(2)
                    .any(|pair| apart([far, z as f64], pair[0], pair[1]) <= half * half)
            };
            let mut within: Vec<bool> = (low..=high).map(near).collect();
            let outer = rings.get(m + 1).copied().unwrap_or(f64::MAX);
            for pair in outline.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a[0].max(b[0]) >= far && a[0].min(b[0]) <= outer {
                    let (from, to) = (a[1].min(b[1]).round() as i32, a[1].max(b[1]).round() as i32);
                    (from..=to).for_each(|z| within[(z - low) as usize] = true);
                }
            }
            // Each run of heights in the wall, from its first to its last:
            // a microbrick high at least.
            let mut crossed = Vec::new();
            let mut at = 0;
            while at < within.len() {
                let run = within[at..].iter().take_while(|inside| **inside).count();
                if run > 0 {
                    crossed.extend([low + at as i32, low + (at + run).max(at + 2) as i32 - 1]);
                }
                at += run.max(1);
            }
            crossed
        };
        (0..rings.len()).map(ring).collect()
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
    /// Where a block is cut out of it (see [`crate::solid::holes`]), cuts
    /// of its own are put at the block's sides: across z at those heights,
    /// and along x and y by rings being held there. So no brick lies
    /// across a side of the block, where the lattice has room for that.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let (reach, count) = (self.reach(), self.count());
        let outline = self.outline();
        let closed = self.closed();
        let heights = closed.iter().map(|point| point[1]);
        let (low, high) = heights.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let (low, high) = ((low - self.half()).round() as i32, (high + self.half()).round() as i32);
        let far = reach as i32;
        let holes = crate::solid::holes([-far, -far, low], [far, far, high], &self.blocks());
        // The blocks' sides along x and y, as distances from the axis.
        let sides = holes.iter().flat_map(|hole| hole[..2].iter().flatten());
        let mut held: Vec<f64> = sides.map(|side| side.abs() as f64).collect();
        held.sort_by(f64::total_cmp);
        held.dedup();
        // As many numbers as are wanted, or as many fewer as the lattice
        // has room for, with a ring held at each of the blocks' sides if
        // there is room for that too.
        let plan = |count: usize, held: &[f64]| {
            let step = 1.0 / count as f64;
            SLACKS.into_iter().find_map(|slack| {
                numbered::cuts(reach as f64, reach as f64, 0.0, count, 0.0, step, slack, held)
            })
        };
        let fits = |count: usize| plan(count, &held).or_else(|| plan(count, &[]));
        let Some(plan) = (1..=count).rev().find_map(fits) else { return Solid::default() };
        // Ring 0 is the axis itself, which the outline is closed along,
        // and the last ring is as far out as the outline reaches: each is
        // taken a hair inside, where it is plainly in or out.
        let widest = closed.iter().map(|point| point[0]).fold(0.0, f64::max);
        let within = |far: &f64| far.clamp(1e-6, (widest - 1e-6).max(1e-6));
        let rings: Vec<Vec<i32>> = match self.hollow {
            0 => plan.iter().map(|far| Self::crossings(&closed, within(far))).collect(),
            _ => self.walled(&outline, &plan),
        };
        let mut levels: Vec<i32> = rings.concat();
        levels.extend(holes.iter().flat_map(|hole| hole[2]));
        levels.sort_unstable();
        levels.dedup();
        // Whether the corner on each ring at each level is in the solid:
        // between where the ring goes in and where it next comes out.
        let inside: Vec<Vec<bool>> = rings
            .iter()
            .map(|crossed| {
                let holds = |level: &i32| {
                    crossed
                        .chunks(2)
                        .any(|pair| pair[0] <= *level && *level <= pair[pair.len() - 1])
                };
                levels.iter().map(holds).collect()
            })
            .collect();
        // The bricks of an upright column of boxes, by the rings of its
        // four corners: each from one level to another, with its shape.
        // Whole boxes one on another are one brick. Every column whose
        // corners are on the same rings is the same, and there are far
        // fewer kinds of column than columns, so each is worked out once.
        let column = |corners: [usize; 4]| -> Vec<(i32, i32, u8)> {
            let mut stack: Vec<(i32, i32, u8)> = Vec::new();
            for level in 0..levels.len() - 1 {
                // Bit 0 of a corner is its side along x, bit 1 along y,
                // bit 2 along z.
                let holds = |c: &usize| {
                    inside.get(corners[c & 3]).is_some_and(|ring| ring[level + (c >> 2)])
                };
                let mask = (0..8).filter(holds).fold(0, |mask, c| mask | 1 << c);
                for &shape in pieces(mask) {
                    match stack.last_mut() {
                        Some(under)
                            if shape == CUBE && *under == (under.0, levels[level], CUBE) =>
                        {
                            under.1 = levels[level + 1]
                        }
                        _ => stack.push((levels[level], levels[level + 1], shape)),
                    }
                }
            }
            stack
        };
        let mut columns = std::collections::BTreeMap::new();
        let outward: Vec<_> =
            plan.iter().enumerate().map(|(i, far)| (*far as i32, i as i32)).collect();
        let across = mirrored(2 * reach, &outward);
        let mut bricks = Vec::new();
        for x in across.windows(2) {
            for y in across.windows(2) {
                let corners: [usize; 4] =
                    std::array::from_fn(|c| (x[c & 1].1 + y[c >> 1 & 1].1) as usize);
                let stack: &Vec<(i32, i32, u8)> =
                    columns.entry(corners).or_insert_with(|| column(corners));
                for &(from, to, shape) in stack {
                    let ext = [x[1].0 - x[0].0, y[1].0 - y[0].0, to - from].map(|e| e as u16);
                    bricks.push(Brick {
                        min: [x[0].0, y[0].0, from],
                        ext,
                        shape,
                        material: 0,
                        colour,
                    });
                }
            }
        }
        Solid { bricks: merge(crate::solid::trimmed(bricks, &holes)), ..Solid::default() }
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

    /// A solid revolve with these control points: each a distance from
    /// the axis and a height.
    fn made(points: [[i64; 2]; POINTS]) -> Revolve {
        let mut made = Revolve { hollow: 0, ..Revolve::default() };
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

    /// Hollow, it is a wall along its outline, as thick as asked: a
    /// cylinder's is a tube with the volume of one, and a dome has nothing
    /// by its axis on the ground. The wall is whole all the way along,
    /// near the axis too, where the rings it is cut by are far apart: from
    /// the top of a dome down to its foot, each level has some of it.
    #[test]
    fn a_hollow_one_is_a_wall_along_its_outline() {
        let wall = |points| Revolve { hollow: 1, ..made(points) }.solid([0; 4]).bricks;
        let tube = wall([[20, 0], [20, 20], [20, 40]]);
        // Radii 16 to 24, and 40 high with half the thickness past each end.
        let truly = std::f64::consts::PI * (24.0f64.powi(2) - 16.0f64.powi(2)) * 48.0;
        let share = volume(&tube) / truly;
        assert!((0.8..1.2).contains(&share), "{share:.3} of a tube");
        let dome = wall([[24, 0], [20, 24], [0, 40]]);
        let by_axis = |b: &Brick| (0..3).all(|a| b.min[a] <= 0 && b.max()[a] >= 1);
        assert!(!dome.iter().any(by_axis), "a dome is open underneath");
        for z in 0..40 {
            assert!(dome.iter().any(|b| b.min[2] <= z && z < b.max()[2]), "nothing at {z}");
        }
        // A hat's wall follows its dip: it is thin where the brim is low.
        let hat = wall([[0, 30], [16, 4], [36, 12]]);
        let top = |x: i32| {
            let over = |b: &&Brick| (0..2).all(|a| b.min[a] <= [x, 0][a] && [x, 0][a] < b.max()[a]);
            hat.iter().filter(over).map(|b| b.max()[2]).max()
        };
        assert!(top(16) < top(1) && top(16) < top(34), "{:?}", [1, 16, 34].map(top));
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
        let mut flat = made([[0, 30], [0, 10], [0, 11]]);
        flat.settle();
        assert_eq!(flat.points(), [[0.0, 30.0], [1.0, 10.0], [0.0, 11.0]]);
        let dome = Revolve { hollow: 1, ..made([[24, 0], [20, 24], [0, 40]]) };
        let dots = dome.handles();
        assert_eq!(dots.len(), POINTS);
        for (point, dot) in dots.iter().enumerate() {
            assert_eq!((dot.setting, dot.also), (2 * point, Some((2 * point + 1, 2, true))));
            // It stands clear of the wall: further from the outline than
            // half the wall's thickness.
            let Some((_, _, halves)) = dot.aside else { panic!("a dot has its height") };
            let stands = [(dome.reach() - dot.inset) as f64, (halves / 2 + dome.foot()) as f64];
            let from = dome.points()[point];
            let far = (stands[0] - from[0]).hypot(stands[1] - from[1]);
            assert!(far > dome.half() + 1.0 && far < dome.half() + 4.0, "point {point}: {far}");
            assert_eq!(dot.even, &[(0, 1), (2, 1)], "Shift moves the points off the axis");
        }
    }

    /// A hollow hat has some of its wall over every place from its axis
    /// to its rim, along x, along y and between them: no hole through it.
    #[test]
    fn a_hats_wall_has_no_hole_through_it() {
        let hat = Revolve::default();
        let bricks = hat.solid([0; 4]).bricks;
        let reach = hat.reach() as i32;
        let over = |x: i32, y: i32| {
            bricks
                .iter()
                .any(|b| b.min[0] <= x && x < b.max()[0] && b.min[1] <= y && y < b.max()[1])
        };
        let open: Vec<[i32; 2]> = (0..reach)
            .flat_map(|x| (0..reach).map(move |y| [x, y]))
            .filter(|[x, y]| x * x + y * y < (reach - 6) * (reach - 6) && !over(*x, *y))
            .collect();
        assert!(open.is_empty(), "{} open: {:?}", open.len(), &open[..open.len().min(12)]);
    }
}
