//! The revolve: an outline turned round an upright axis. A dome, a bell,
//! a vase, a cone, a cylinder and a hat with its brim turned up are all
//! revolves.
//!
//! The outline is a smooth curve through four control points, each a
//! distance from the axis and a height (see [`Revolve::outline`]). The
//! solid is what lies between the curve and the axis, the curve being
//! closed from each of its ends to the axis (see [`Revolve::closed`]).
//!
//! It is built whole, with no steps, on cuts like the sphere's. Seen from
//! above every level is circles, `x² + y² = r²`: a sum of one term for
//! each axis. So x and y are cut as a sphere's are, at distances numbered
//! 0 to `K` with cut `i` at `R sqrt(i / K)`, where `R` is as far out as
//! the outline reaches. The corners whose two numbers add up to `m` are
//! then on the circle through cut `m`, which is ring `m`. So wherever the
//! surface passes a ring, it passes through corners of the cuts' boxes.
//!
//! Each corner is then in the solid or out of it, going by its ring and
//! its height. An upright column of boxes is cut across at every height
//! where one of its four corners goes into the solid or comes out, so a
//! brick's sloped face runs straight from one ring's height to the next
//! ring's (see [`slabs`]). Each box is filled with the bricks that have its corners in the solid
//! for their own (see [`crate::shape::pieces`]). Most boxes take one
//! brick. A box at the bottom of a dip in the surface, or at the top of a
//! ridge, takes two. Neighbouring boxes share their corners, so their
//! bricks meet along every edge and the surface has no steps, whichever
//! way the outline turns.
//!
//! Rings so numbered are close together at the rim and far apart at the
//! axis: the first is a square on its corner, and the second has eight
//! sides. That suits a sphere, which is nearly level at its axis. A revolve
//! can be at its narrowest and steepest there, as at the crown of a hat.
//! So the cuts are finer towards the axis (see [`Revolve::grid`]): a
//! square about the axis, about half as wide as the whole, is cut at the
//! numbers half way between as well, and a square within that one at the
//! numbers half way between those, and so on down. A crown as thin as a
//! few microbricks is then still cut by several rings, and is round.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, Round, SLACKS};
use crate::shape::{pieces, CUBE};
use crate::solid::Solid;
use crate::Brick;
use std::collections::BTreeMap;

/// How many control points the outline has.
const POINTS: usize = 4;

// The control points are set by their dots: the panel does not list them.
const RADIUS: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 / 2 };
const HEIGHT: Kind = Kind::Unseen { min: 0, max: LONGEST as i64 };

form! {
    /// An outline turned round an upright axis.
    Revolve, "revolve", cut {
        /// How far the surface is from the axis at the first control
        /// point, in microbricks.
        radius_1: RADIUS => 8,
        /// How high the first control point is above the ground.
        height_1: HEIGHT => 2,
        /// The same for each control point after it.
        radius_2: RADIUS => 22,
        height_2: HEIGHT => 32,
        radius_3: RADIUS => 13,
        height_3: HEIGHT => 48,
        radius_4: RADIUS => 21,
        height_4: HEIGHT => 60,
        /// Whether it is a wall along its outline, and not all that lies
        /// between the outline and the axis.
        hollow: Kind::Flag => 1,
        /// How thick a hollow one's wall is, in microbricks, and how
        /// thick any revolve is under the lowest part of a dip.
        thickness: Kind::Whole { min: 2, max: LONGEST as i64 } => 8,
    }
}

/// Outlines to start from, each by its key: the control points in turn,
/// each a distance from the axis and a height, and how thick a wall suits
/// it: a vortex is a thin shell, and a vase has a thick wall. Choosing one sets the points and the wall's thickness
/// and nothing else, and both can then be changed as before. They are in
/// the order of the alphabet, as the panel lists them.
pub const PRESETS: [(&str, [[i64; 2]; POINTS], i64); 7] = [
    ("bell", [[30, 0], [21, 12], [14, 22], [0, 44]], 8),
    ("bowl", [[0, 0], [22, 6], [29, 18], [30, 24]], 8),
    ("bulb", [[16, 0], [22, 6], [28, 22], [0, 56]], 8),
    ("jet", [[0, 46], [19, 13], [21, 35], [19, 0]], 8),
    ("tube", [[20, 0], [20, 6], [20, 20], [20, 40]], 8),
    ("vase", [[8, 2], [22, 32], [13, 48], [21, 60]], 8),
    ("vortex", [[21, 2], [9, 14], [16, 29], [40, 48]], 4),
];

/// How far the surface may step along the side of a finer square of cuts,
/// in microbricks (see [`Turned::grid`]): half of one, which is as near
/// as a height on the lattice is to the surface anywhere.
const FLUSH: f64 = 0.5;

/// How far clear of the surface a control point's dot stands, in
/// microbricks.
const CLEAR: f64 = 4.0;

/// How many points of the curve are taken between two control points. The
/// curve between two of those is taken as straight.
const FINE: usize = 48;

/// A point of the outline: how far from the axis, and how high.
type Point = [f64; 2];

/// The heights at which each kind of corner goes into the solid and comes
/// out of it again, in turn from the lowest: it is in the solid from each
/// height at an even place to the next, both ends too.
type Runs = BTreeMap<usize, Vec<i32>>;

/// A stretch of heights at which a corner of a column is in the solid:
/// which of the column's four corners (bit 0 of its place is its side
/// along x, bit 1 its side along y), and the heights it goes in at and
/// comes out at.
type Run = (usize, i32, i32);

/// One body of a column of boxes, built: the heights it is between, its
/// bricks, each from one height to another with its shape, and, if it is
/// one sheet with a single upper face and under face, where each of the
/// column's corners goes into it and comes out.
struct Piece {
    low: i32,
    high: i32,
    sheet: Option<[[i32; 2]; 4]>,
    bricks: Vec<(i32, i32, u8)>,
}

/// The runs of a column's corners, sorted into bodies: the pieces of the
/// solid that pass through the column apart from one another. Two runs are
/// of one body if they share a height, or share one with a run that does,
/// and so on: a wall that climbs across the column is one body, and the
/// brim of a hat and a top that overhangs it are two.
fn bodies(runs: &[Run]) -> Vec<Vec<Run>> {
    let mut body: Vec<usize> = (0..runs.len()).collect();
    for one in 0..runs.len() {
        for other in 0..one {
            if runs[one].1 <= runs[other].2 && runs[other].1 <= runs[one].2 {
                let (from, to) = (body[one], body[other]);
                body.iter_mut().filter(|body| **body == from).for_each(|body| *body = to);
            }
        }
    }
    let mut sorted: Vec<Vec<Run>> = vec![Vec::new(); runs.len()];
    (0..runs.len()).for_each(|run| sorted[body[run]].push(runs[run]));
    sorted.retain(|body| !body.is_empty());
    sorted
}

/// The heights one body of a column is cut across at, lowest first, and at
/// each which corners are in it. It is cut where any corner goes into it
/// or comes out, and at those of the heights in `also` that are within it.
///
/// A brick's sloped face runs from one such height to the next: from where
/// one corner comes out up to where another does, which are both on the
/// body's upper face, and the same for its under face. Nothing of another
/// body comes between, which is why each body is cut on its own: from the
/// top of a brim up to the underside of a top that overhangs it there is
/// no face, and a column cut at both alike would have one.
///
/// A corner that comes out of the body and goes in again higher up is out
/// of it between. If no other corner goes in or comes out between those
/// two heights, the body is cut a microbrick inside each end of the gap,
/// so that the corner is seen to be out of it there.
fn slabs(body: &[Run], also: &[i32]) -> Vec<(i32, u8)> {
    let ends = body.iter().flat_map(|run| [run.1, run.2]);
    let (low, high) = ends.clone().fold((i32::MAX, i32::MIN), |(a, b), z| (a.min(z), b.max(z)));
    let within = also.iter().copied().filter(|level| low < *level && *level < high);
    let mut levels: Vec<i32> = ends.chain(within).collect();
    for (at, run) in body.iter().enumerate() {
        // The same corner's next run: its runs are in turn from the lowest.
        let Some(next) = body[at + 1..].iter().find(|next| next.0 == run.0) else { continue };
        if !levels.iter().any(|level| run.2 < *level && *level < next.1) {
            levels.extend([run.2 + 1, next.1 - 1]);
        }
    }
    levels.sort_unstable();
    levels.dedup();
    let mask = |level: i32| {
        let held = body.iter().filter(|run| run.1 <= level && level <= run.2);
        held.fold(0, |mask, run| mask | 1 << run.0)
    };
    levels.into_iter().map(|level| (level, mask(level))).collect()
}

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

    /// It with the control points of an outline, as one of the
    /// [`PRESETS`] has.
    pub fn preset(mut self, points: [[i64; 2]; POINTS]) -> Revolve {
        (0..2 * POINTS).for_each(|at| self.set(at, points[at / 2][at % 2]));
        self
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Revolve> {
        None
    }

    /// A dot for each control point. It moves out and in for the point's
    /// distance from the axis, and up and down for its height. With Shift
    /// the whole revolve is resized: every point moves out from the axis
    /// and up from the ground in proportion, as far as the dot does, so
    /// the outline keeps its shape.
    ///
    /// The dot stands off its point, square to the outline there, by
    /// [`CLEAR`]: outward from the axis, or upward where the outline is
    /// level. On the point itself it would be half in the surface. No dot
    /// stands lower than the revolve's foot, where the ground would hide
    /// it.
    pub fn handles(&self) -> Vec<Handle> {
        // Every point's distance from the axis and its height.
        const WHOLE: &[(usize, i64)] =
            &[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1)];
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
            let stands = [outline[at][0] + square[0] * CLEAR, outline[at][1] + square[1] * CLEAR];
            // Square to a wall that leans out from its foot is downward,
            // into the ground the revolve stands on. There the dot stands
            // as far out, and a microbrick above the foot.
            let stands = match stands[1].round() < foot as f64 {
                true => [stands[0], outline[at][1].max(foot as f64 + 1.0)],
                false => stands,
            };
            Handle {
                anchored: false,
                even: WHOLE,
                scaled: true,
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
    /// and arrives at the other along given directions. At a point between
    /// two others the direction is the one half way between the straight
    /// lines to its two neighbours, so the curve turns evenly through it.
    /// At an end off the axis it carries straight on from the way it came.
    /// At an end on the axis it sets off half way between level and
    /// straight for the next point. Level, the surface would be round
    /// there, as the top of a ball is; straight, it would be as sharp as a
    /// cone's tip. Between the two it is a blunt point, as the crown of a
    /// sombrero is.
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
        let chords: [(Point, f64); POINTS - 1] =
            std::array::from_fn(|span| towards(points[span], points[span + 1]));
        let unit = |way: Point| towards([0.0; 2], way).0;
        let between =
            |at: usize| unit([0, 1].map(|part| chords[at - 1].0[part] + chords[at].0[part]));
        // An end's direction: half way between the chord and level if it is
        // on the axis; or the chord's own turned back by as much as the
        // direction at the point beside it is turned from it.
        let end = |at: usize, chord: Point, beside: usize| match points[at][0] == 0.0 {
            true => unit([chord[0] + chord[0].signum(), chord[1]]),
            false => unit([0, 1].map(|part| 2.0 * chord[part] - between(beside)[part])),
        };
        let ways: [Point; POINTS] = std::array::from_fn(|at| match at {
            0 => end(0, chords[0].0, 1),
            at if at == POINTS - 1 => end(at, chords[at - 1].0, at - 1),
            at => between(at),
        });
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

    /// How far from the axis it reaches, on the lattice: the curve can
    /// swell past its control points.
    fn reach(&self) -> i64 {
        reach(&self.outline())
    }

    /// The lowest lattice plane it reaches down to.
    fn foot(&self) -> i64 {
        let lowest = self.closed().iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
        lowest.round() as i64
    }

    /// The heights at which a ring this `far` from the axis goes into a
    /// hollow one's wall and comes out of it again, in turn from the
    /// lowest, on the lattice. `solid` is the same for the solid one.
    ///
    /// The wall is the part of the solid that is within `thick` of the
    /// outline. So the outline is the wall's outer face, a crown comes to
    /// the point its outline does, and the wall is as thick as `asked`
    /// inward from there.
    ///
    /// Where the wall is steep it is thicker than asked if it must be.
    /// A box of the cuts holds one brick, which has one sloped face. A
    /// thin wall climbing steeply has its outer face and its inner face
    /// in one box at the same heights, and the bricks that come of that
    /// are sunk into the wall in a pattern, not smooth. The two faces
    /// are clear of each other where the wall is as thick, measured
    /// upright, as its face rises across a box, which is two rings: so by
    /// each step of the outline it is at least twice what the rings are
    /// `apart`, by how steep the step is, and a microbrick for rounding.
    /// A level wall needs nothing more, and an upright one twice the gap.
    ///
    /// The wall is never made so thick for its bricks' sake that it
    /// reaches the axis: by each step it is thinner than the step is far
    /// from the axis, by a microbrick. The rings are furthest apart next
    /// to the axis, and a pillar's wall made thick enough for those would
    /// fill the pillar, which is then not hollow at all.
    fn walled(outline: &[Point], solid: &[i32], far: f64, asked: f64, apart: f64) -> Vec<i32> {
        let (Some(&low), Some(&high)) = (solid.first(), solid.last()) else { return Vec::new() };
        // Whether each height from the lowest in the solid to the highest
        // is by the outline. Only the heights by a step of the outline can
        // be within the thickness of it, and only if the ring passes by
        // that step.
        let mut near = vec![false; (high - low + 1) as usize];
        for pair in outline.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let step = [b[0] - a[0], b[1] - a[1]];
            let long = step[0] * step[0] + step[1] * step[1];
            // By this step the wall is as thick as asked, or as thick as
            // its bricks need: see above.
            let steep = step[1].abs() / long.sqrt().max(1e-12);
            let needed = (2.0 * apart * steep + 1.0).min(a[0].min(b[0]) - 1.0);
            let thick = asked.max(needed);
            if a[0].min(b[0]) - thick > far || far > a[0].max(b[0]) + thick {
                continue;
            }
            let from = ((a[1].min(b[1]) - thick).floor() as i32).max(low);
            for z in from..=((a[1].max(b[1]) + thick).ceil() as i32).min(high) {
                let to = [far - a[0], z as f64 - a[1]];
                let along = ((to[0] * step[0] + to[1] * step[1]) / long.max(1e-12)).clamp(0.0, 1.0);
                let apart = (to[0] - along * step[0]).hypot(to[1] - along * step[1]);
                near[(z - low) as usize] |= apart <= thick;
            }
        }
        let mut crossed: Vec<i32> = Vec::new();
        for run in solid.chunks(2) {
            for z in (run[0]..=run[run.len() - 1]).filter(|z| near[(z - low) as usize]) {
                match crossed.last_mut() {
                    Some(end) if *end + 1 == z => *end = z,
                    _ => crossed.extend([z, z]),
                }
            }
        }
        crossed
    }

    /// The outline closed into a loop round the solid's half section: the
    /// curve, joined from each of its ends to the axis.
    ///
    /// An end is joined to the axis by a level line: a vase's top is flat
    /// across, and so is a dome's foot. An end whose level line would pass
    /// through the curve is joined straight down instead, to the wall's
    /// thickness under the curve's lowest level, and along that to the
    /// axis. That is a brim that turns up: what is above its dip is then
    /// left open, and the hat is solid under its surface, with that much
    /// of it under the lowest part of the dip.
    fn closed(&self) -> Vec<Point> {
        let outline = self.outline();
        let lowest = outline.iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
        let lowest = lowest - self.thickness as f64;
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
    /// solid and comes out of it again, in turn from the lowest: where the
    /// upright line at that distance crosses the closed outline.
    fn heights(closed: &[Point], far: f64) -> Vec<f64> {
        let steps = (0..closed.len()).map(|at| (closed[at], closed[(at + 1) % closed.len()]));
        // A step crosses where its ends are either side.
        let crossed = steps.filter(|(a, b)| (a[0] <= far) != (b[0] <= far));
        let mut heights: Vec<f64> =
            crossed.map(|(a, b)| a[1] + (far - a[0]) / (b[0] - a[0]) * (b[1] - a[1])).collect();
        heights.sort_by(f64::total_cmp);
        heights
    }

    /// The same on the lattice.
    fn crossings(closed: &[Point], far: f64) -> Vec<i32> {
        Self::heights(closed, far).into_iter().map(|height| height.round() as i32).collect()
    }

    /// What is turned round the axis to make it.
    fn turned(&self) -> Turned {
        Turned {
            outline: self.outline(),
            closed: self.closed(),
            wall: (self.hollow != 0).then_some(self.thickness as f64),
            blocks: self.blocks(),
        }
    }

    /// Its solid: see [`Turned::solid`].
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        self.turned().solid(colour)
    }
}

/// How far from the axis an outline reaches, on the lattice.
fn reach(outline: &[Point]) -> i64 {
    let widest = outline.iter().map(|point| point[0]).fold(0.0, f64::max);
    (widest.round() as i64).max(1)
}

/// A curve turned round the upright axis: what a revolve is built from,
/// and a circle whose band is a round tube.
pub(crate) struct Turned {
    /// The curve the surface follows, by which its steepness is judged
    /// and along which a wall is built.
    pub outline: Vec<Point>,
    /// The loop round the solid's half section: the outline, closed.
    pub closed: Vec<Point>,
    /// How thick a wall along the outline it is, if it is one, and not
    /// all that the loop goes round.
    pub wall: Option<f64>,
    /// The blocks cut out of it.
    pub blocks: [crate::solid::Block; super::BLOCKS],
}

impl Turned {
    /// The cuts along x and along y, as distances from the axis: first
    /// those of the whole revolve, then those of each square about the axis
    /// that is cut finer than the last, as far as the square's side. Each
    /// has every other one of its cuts where the last has one, and its
    /// numbers count twice as fast. Nothing if the lattice has no room.
    ///
    /// The whole is cut into as many numbers as a sphere as wide, or as
    /// many fewer as the lattice has room for, with a cut held at each of
    /// `held` (the sides of the blocks cut out of it) if there is room for
    /// that too. A square is cut finer if it is small enough that twice
    /// its numbers are no more than a sphere as wide as the square would
    /// have, and if the outline is steep in its outer half: the largest
    /// such square, each time. So where the surface is steep by the axis the
    /// cuts are about as fine as they would be for a revolve that reached
    /// only that far, and the finest square is a few microbricks across.
    ///
    /// Where a finer square meets the coarser boxes round it, the two
    /// surfaces can differ by a microbrick, which shows as a line. So a
    /// square is not cut finer for a surface that is nearly level there,
    /// as the top of a dome is, which the coarser cuts follow well, and
    /// the outermost square of a hat ends where its crown levels out
    /// into its brim.
    fn grid(&self, held: &[f64]) -> Vec<Vec<f64>> {
        let reach = reach(&self.outline) as f64;
        let wanted = |reach: f64| Round { least: reach, wall: None }.wanted();
        // Cuts out to `side` whose numbers each stand for `share` of the
        // whole's, with a cut at each of `fixed`.
        let plan = |side: f64, count: usize, share: f64, fixed: &[f64]| {
            SLACKS
                .into_iter()
                .find_map(|slack| numbered::cuts(reach, side, 0.0, count, 0.0, share, slack, fixed))
        };
        let whole = |count: usize| {
            let share = 1.0 / count as f64;
            plan(reach, count, share, held).or_else(|| plan(reach, count, share, &[]))
        };
        let mut levels: Vec<Vec<f64>> =
            (1..=wanted(reach)).rev().find_map(whole).into_iter().collect();
        // Whether the outline is steep in the outer half of a square with
        // this side: its steps that lie between half that distance from
        // the axis and all of it rise and fall, added up, by more than
        // half as much as they go out and in. A ball's are nearly level
        // there, at its top and at its foot. The outline is as good as
        // steep where it ends off the axis, since the solid ends there:
        // that is the rim of a hole, which wants to be round.
        //
        // A wall has two faces, and its inner one is the outline moved in
        // by the wall's thickness: the hole down a hollow pillar is round
        // only if the cuts are fine where that face is.
        let inner = self.wall.map(|thick| -> Vec<Point> {
            self.outline.iter().map(|point| [(point[0] - thick).max(0.0), point[1]]).collect()
        });
        let faces: Vec<&[Point]> =
            std::iter::once(&self.outline[..]).chain(inner.as_deref()).collect();
        let steep = |side: f64| {
            let within = |point: &Point| side / 2.0 <= point[0] && point[0] <= side;
            faces.iter().any(|face| {
                let steps = face.windows(2).filter(|pair| within(&pair[0]) && within(&pair[1]));
                let (out, up) = steps.fold((0.0, 0.0), |(out, up), pair| {
                    (out + (pair[1][0] - pair[0][0]).abs(), up + (pair[1][1] - pair[0][1]).abs())
                });
                let ends = [face[0], face[face.len() - 1]];
                up > out / 2.0 || ends.iter().any(|end| end[0] > 0.0 && within(end))
            })
        };
        // How far the surface steps along the side of a finer square: at
        // each corner of its boxes that is part-way along an edge of a
        // coarser box outside it, how far the surface there is from the
        // straight line between the surface at the edge's two ends, which
        // is the coarser box's face. The corner is on the ring half way
        // between the rings of the edge's ends, and the finer boxes'
        // faces come to that ring's height there, wherever on the edge
        // the lattice has put the corner. So the two stand that far
        // apart: a dent along the square's side, where a short brick is
        // behind a long one.
        let widest = self.closed.iter().map(|point| point[0]).fold(0.0, f64::max);
        let surface =
            |far: f64| Revolve::heights(&self.closed, far.clamp(1e-6, (widest - 1e-6).max(1e-6)));
        let stepped = |last: &[f64], cuts: &[f64], to: usize| -> f64 {
            let edge = |from: usize| {
                let ends = [last[from], cuts[2 * from + 1], last[from + 1]];
                let [near, far] = [ends[0], ends[2]].map(|y| last[to].hypot(y));
                let ring = ((near * near + far * far) / 2.0).sqrt();
                let [low, at, high] = [near, ring, far].map(surface);
                // Where the surface is crossed more often at one end than
                // the other, the box is no one face to step from.
                if low.len() != at.len() || at.len() != high.len() {
                    return f64::INFINITY;
                }
                let share = (ends[1] - ends[0]) / (ends[2] - ends[0]);
                let off = |k: usize| (at[k] - low[k] - share * (high[k] - low[k])).abs();
                (0..at.len()).map(off).fold(0.0, f64::max)
            };
            (0..to).map(edge).fold(0.0, f64::max)
        };
        while let Some(last) = levels.last() {
            let share = 1.0 / ((levels[0].len() - 1) << levels.len()) as f64;
            // The square out to cut `to` of the last, cut twice as fine,
            // with whether it is small enough to want that, and how far
            // the surface steps along its side.
            let finer = |to: usize| {
                let cuts = plan(last[to], 2 * to, share, &last[1..to])?;
                let fits = steep(last[to]) && (0..=to).all(|cut| cuts[2 * cut] == last[cut]);
                let small = 2 * to <= wanted(last[to]);
                fits.then(|| (small, stepped(last, &cuts, to), cuts))
            };
            type Square = (bool, f64, Vec<f64>);
            let squares: Vec<Square> = (1..last.len() - 1).filter_map(finer).collect();
            // The largest small square, as long as its side is flush, or
            // cannot be judged. Where the surface steps along its side,
            // the square whose side is flush that is nearest it in size,
            // and the larger of two as near: on a steep surface that is a
            // square larger than it would want to be, with finer bricks
            // out to where the surface is gentle, and no step. Where no
            // side is flush, the one that steps least.
            let Some(usual) = squares.iter().rposition(|square| square.0) else { break };
            let flush = |at: &usize| squares[*at].1 <= FLUSH;
            let known = (0..squares.len()).filter(|at| squares[*at].1.is_finite());
            let least = |one: &usize, other: &usize| squares[*one].1.total_cmp(&squares[*other].1);
            let chosen = match squares[usual].1.is_finite() && !flush(&usual) {
                false => usual,
                true => (known.clone().filter(flush))
                    .min_by_key(|at| (at.abs_diff(usual), std::cmp::Reverse(*at)))
                    .or_else(|| known.rev().min_by(least))
                    .unwrap_or(usual),
            };
            levels.push(squares[chosen].2.clone());
        }
        levels
    }

    /// Its solid: bricks, a box of the cuts at a time.
    ///
    /// Where a block is cut out of it (see [`crate::solid::holes`]), cuts
    /// of its own are put at the block's sides: across z at those heights,
    /// and along x and y by rings being held there. So no brick lies
    /// across a side of the block, where the lattice has room for that.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let reach = reach(&self.outline);
        let (outline, closed) = (&self.outline, &self.closed);
        let heights = closed.iter().map(|point| point[1]);
        let (low, high) = heights.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let (low, high) = (low.round() as i32, high.round() as i32);
        let far = reach as i32;
        let holes = crate::solid::holes([-far, -far, low], [far, far, high], &self.blocks);
        // The blocks' sides along x and y, as distances from the axis, and
        // across z.
        let sides = holes.iter().flat_map(|hole| hole[..2].iter().flatten());
        let mut held: Vec<f64> = sides.map(|side| side.abs() as f64).collect();
        held.sort_by(f64::total_cmp);
        held.dedup();
        let also: Vec<i32> = holes.iter().flat_map(|hole| hole[2]).collect();
        let levels = self.grid(&held);
        // The axis itself, which the outline is closed along, and the rim,
        // as far out as the outline reaches, are each taken a hair inside,
        // where a ring is plainly in or out.
        let widest = closed.iter().map(|point| point[0]).fold(0.0, f64::max);
        // The runs of a ring this far from the axis, among rings this far
        // apart.
        let trace = |far: f64, apart: f64| -> Vec<i32> {
            let far = far.clamp(1e-6, (widest - 1e-6).max(1e-6));
            let solid = Revolve::crossings(closed, far);
            let mut runs = match self.wall {
                None => solid,
                Some(thick) => Revolve::walled(outline, &solid, far, thick, apart),
            };
            // A run is a microbrick high at least. Where the solid thins
            // to an edge, as at the rim of a flared foot, its true height
            // is under a microbrick: rounded, it would be one at some
            // rings and nothing at others, and the rim would be ragged.
            for run in runs.chunks_exact_mut(2).filter(|run| run[0] == run[1]) {
                match run[1] < high {
                    true => run[1] += 1,
                    false => run[0] -= 1,
                }
            }
            runs
        };
        ringed(&levels, &trace, &also, &holes, colour)
    }
}

/// The bricks of a solid whose every level is rings about an upright axis,
/// a box of the cuts at a time: a revolve, and a torus.
///
/// `levels` is the cuts along x, and along y alike, as distances from the
/// axis: first those of the whole, then those of each square about the
/// axis that is cut finer than the last (see [`Turned::grid`]). The corner
/// of cuts `a` and `b` is on ring `a + b`. `trace` gives the heights at
/// which a ring goes into the solid and comes out of it, by how far the
/// ring is from the axis, among rings so far apart. The column of every
/// box is cut across at `also` as well, and what is in `holes` is taken
/// out.
///
/// **How far out a ring is.** The cuts are placed so that the corners of
/// one ring are all one distance from the axis, but each cut is then
/// moved to a whole microbrick, by half of one at most. So a ring is
/// taken to be as far out as its corners truly are, on average, and not
/// as far as it would be were its cuts not moved: on a steep surface, as
/// the crown of a hat, half a microbrick out is more than a microbrick
/// down, which showed as dents where the cuts were moved most. The average
/// is over the ring's corners at every level, and a ring is never nearer
/// the axis than the one before it: rings whose distances were out of
/// step with their neighbours' would be a bulge in the surface.
pub(crate) fn ringed(
    levels: &[Vec<f64>],
    trace: &dyn Fn(f64, f64) -> Vec<i32>,
    also: &[i32],
    holes: &[crate::solid::Hole],
    colour: [u8; 4],
) -> Solid {
    let Some(last) = levels.len().checked_sub(1) else { return Solid::default() };
    // Everything from here is counted in the numbers of the finest
    // level: how many of them a level's cuts are apart, how many the
    // side of its square is from the axis, and how many the rim is.
    let step = |level: usize| 1usize << (last - level);
    let side = |level: usize| (levels[level].len() - 1) * step(level);
    let kinds = last + 1;
    // The kind of the corner with these two numbers, as a key to its
    // runs. Corners of a kind are alike: on one ring, among boxes of
    // one level, which is the coarsest that is not wholly nearer the
    // axis than the corner.
    let corner = |a: usize, b: usize| {
        let level = (0..=last).rev().find(|level| a.max(b) < side(*level)).unwrap_or(0);
        (a + b) * kinds + level
    };
    // A box of a level, by which of the level's cuts it begins at along
    // x and y: where it begins and ends along each, and its corners'
    // kinds.
    let placed = |level: usize, i: usize, j: usize| {
        let at = |cut: usize| (levels[level][cut] as i32, cut * step(level));
        let (x, y) = ([at(i), at(i + 1)], [at(j), at(j + 1)]);
        let corners: [usize; 4] = std::array::from_fn(|c| corner(x[c & 1].1, y[c >> 1 & 1].1));
        (x.map(|cut| cut.0), y.map(|cut| cut.0), corners)
    };
    // Whether a box is within the next level's square, and so has four
    // boxes of that level in it.
    let halved = |level: usize, i: usize, j: usize| {
        levels.get(level + 1).is_some_and(|finer| i.max(j) < (finer.len() - 1) / 2)
    };
    // Every box of one quarter, the coarsest level's first.
    let all = |level: usize| {
        let count = levels[level].len() - 1;
        (0..count).flat_map(move |i| (0..count).map(move |j| (level, i, j)))
    };
    let boxes: Vec<(usize, usize, usize)> = (0..=last).flat_map(all).collect();
    // How far from the axis each ring is: the root of the mean of its
    // corners' distances squared, over the boxes of every level, and no
    // nearer than the ring before it. A ring with no corner is where the
    // ring before it is.
    let corners: Vec<(usize, f64)> = boxes
        .iter()
        .flat_map(|&(level, i, j)| {
            let (x, y, kinds) = placed(level, i, j);
            (0..4).map(move |c| (kinds[c], (x[c & 1] as f64).hypot(y[c >> 1] as f64)))
        })
        .collect();
    let rings = corners.iter().map(|(kind, _)| kind / kinds).max().map_or(0, |most| most + 1);
    let mut sums = vec![(0.0, 0.0); rings];
    for &(kind, far) in &corners {
        let (sum, count) = &mut sums[kind / kinds];
        (*sum, *count) = (*sum + far * far, *count + 1.0);
    }
    let mut reach = Vec::with_capacity(rings);
    for (sum, count) in sums {
        let before = reach.last().copied().unwrap_or(0.0);
        reach.push(if count > 0.0 { (sum / count).sqrt().max(before) } else { before });
    }
    let far = |kind: usize| reach[kind / kinds];
    // How far apart the rings are at a kind's: its ring and the next of
    // its level, were their cuts not moved to whole microbricks.
    let (rim, outer) = (side(0) as f64, levels[0].last().copied().unwrap_or(1.0));
    let apart = |kind: usize| {
        let (ring, level) = ((kind / kinds) as f64, kind % kinds);
        outer * (((ring + step(level) as f64) / rim).sqrt() - (ring / rim).sqrt())
    };
    // No ring past the rim is in the solid.
    let mut runs = Runs::new();
    for &(kind, _) in &corners {
        if runs.contains_key(&kind) {
            continue;
        }
        let within = (kind / kinds) as f64 <= rim;
        runs.insert(kind, if within { trace(far(kind), apart(kind)) } else { Vec::new() });
    }
    // The heights a column is cut across at for the sake of one of its
    // edges, between corners of these two kinds, besides those at
    // which its corners go in and come out. Between two such heights,
    // one of each corner, a brick's face is a straight slope from the
    // one corner to the other. That is right where the surface slopes
    // between the two rings, which it is taken to do if the ring half
    // way between them goes in and comes out about half way between
    // their heights: within a quarter of the way, and a microbrick
    // for each height's rounding. Where it does not, the surface is a
    // cliff between the rings: the column is then cut a microbrick
    // inside each of the two heights, so that the slope is that short
    // and what is past it is upright. Only where all three rings go in
    // and come out as often can their heights be told apart so.
    let steep = |one: usize, other: usize| -> Vec<i32> {
        let of = |kind: usize| runs.get(&kind).map_or(&[][..], Vec::as_slice);
        let rings = [one, other].map(far);
        let between = trace((rings[0] + rings[1]) / 2.0, (rings[0] - rings[1]).abs());
        if of(one).len() != of(other).len() || between.len() != of(one).len() {
            return Vec::new();
        }
        let pairs = of(one).iter().zip(of(other)).zip(&between);
        let steep = pairs
            .filter(|((a, b), half)| (2 * **half - **a - **b).abs() > (**a - **b).abs() / 2 + 2);
        steep.flat_map(|((a, b), _)| [a.min(b) + 1, a.max(b) - 1]).collect()
    };
    // Many columns share an edge's two kinds, so each is worked out once.
    let cliffs = std::cell::RefCell::new(BTreeMap::new());
    let cliff = |one: usize, other: usize| -> Vec<i32> {
        cliffs.borrow_mut().entry((one, other)).or_insert_with(|| steep(one, other)).clone()
    };
    // The pieces of an upright column of boxes, by the kinds of its
    // four corners: each body of it, as bricks from one height to
    // another with their shapes. Whole boxes one on another are one
    // brick. Every column whose corners are of the same kinds is the
    // same, and there are far fewer kinds of column than columns, so
    // each is worked out once.
    let column = |corners: [usize; 4]| -> Vec<Piece> {
        let edges = [(0, 1), (0, 2), (1, 3), (2, 3)];
        let cliffs: Vec<i32> =
            edges.into_iter().flat_map(|(a, b)| cliff(corners[a], corners[b])).collect();
        let across: Vec<i32> = cliffs.iter().chain(also).copied().collect();
        let of = |corner: usize| runs.get(&corners[corner]).map_or(&[][..], Vec::as_slice);
        let all: Vec<Run> = (0..4)
            .flat_map(|corner| of(corner).chunks_exact(2).map(move |run| (corner, run[0], run[1])))
            .collect();
        let piece = |body: Vec<Run>| {
            let (low, high) = body
                .iter()
                .fold((i32::MAX, i32::MIN), |(low, high), run| (low.min(run.1), high.max(run.2)));
            // It is one sheet if each corner is in it once, and no
            // edge of it is a cliff.
            let once = body.len() == 4 && (0..4).all(|c| body.iter().any(|run| run.0 == c));
            let sloped = !cliffs.iter().any(|level| low < *level && *level < high);
            let end = |c: usize| body.iter().find(|run| run.0 == c).map_or([0; 2], |r| [r.1, r.2]);
            let sheet = (once && sloped).then(|| std::array::from_fn(end));
            let mut bricks: Vec<(i32, i32, u8)> = Vec::new();
            for pair in slabs(&body, &across).windows(2) {
                let ((low, under), (high, over)) = (pair[0], pair[1]);
                for &shape in pieces(under | over << 4) {
                    match bricks.last_mut() {
                        Some(last) if shape == CUBE && *last == (last.0, low, CUBE) => {
                            last.1 = high
                        }
                        _ => bricks.push((low, high, shape)),
                    }
                }
            }
            Piece { low, high, sheet, bricks }
        };
        bodies(&all).into_iter().map(piece).collect()
    };
    let mut columns: BTreeMap<[usize; 4], Vec<Piece>> = BTreeMap::new();
    for &(level, i, j) in &boxes {
        let corners = placed(level, i, j).2;
        columns.entry(corners).or_insert_with(|| column(corners));
    }
    // Whether a box that has finer boxes in it can keep a piece of its
    // own, from `low` to `high`, and leave them none of it: whether
    // the finer cuts would add nothing to it. That is so if the piece
    // is one sheet, and every corner of every finer box within the box
    // goes into the solid and comes out, once, within half a microbrick of
    // where the sheet's own faces are there. The top of a ball is kept by the coarsest
    // boxes so, while the rim of a hole at its foot, in the same
    // square, is built of the finest.
    let keeps = |level: usize, i: usize, j: usize, low: i32, high: i32| -> bool {
        let mut over = columns[&placed(level, i, j).2]
            .iter()
            .filter(|piece| piece.low <= high && low <= piece.high);
        let (Some(piece), None) = (over.next(), over.next()) else { return false };
        let Some(sheet) = piece.sheet else { return false };
        // How far across the box a place is, along one axis.
        let share = |at: f64, from: usize| {
            let cuts = &levels[level];
            (at - cuts[from]) / (cuts[from + 1] - cuts[from])
        };
        (level + 1..=last).all(|finer| {
            let (cuts, by) = (&levels[finer], step(finer));
            // The level's cuts that are within the box, along one axis.
            let within = |from: usize| {
                (from << (finer - level)..=(from + 1) << (finer - level))
                    .filter(|cut| *cut < cuts.len())
            };
            within(i).all(|a| {
                within(j).all(|b| {
                    let (along, up) = (share(cuts[a], i), share(cuts[b], j));
                    // The sheet is two flat faces that meet along
                    // the line between the two corners on one ring.
                    let weights = match along + up <= 1.0 {
                        true => [1.0 - along - up, along, up, 0.0],
                        false => [0.0, 1.0 - up, 1.0 - along, along + up - 1.0],
                    };
                    let found = runs.get(&corner(a * by, b * by)).map_or(&[][..], Vec::as_slice);
                    let mut by_it = found
                        .chunks_exact(2)
                        .filter(|run| run[0] <= piece.high && piece.low <= run[1]);
                    let (Some(run), None) = (by_it.next(), by_it.next()) else { return false };
                    (0..2).all(|end| {
                        let flat: f64 = (0..4).map(|c| weights[c] * sheet[c][end] as f64).sum();
                        (run[end] as f64 - flat).abs() <= 0.5
                    })
                })
            })
        })
    };
    // Each box builds the pieces of its column that no box it is in
    // has kept: all of them if it has no finer boxes in it, and else
    // those it can keep, the rest being left to the boxes inside it.
    let mut bricks = Vec::new();
    let mut open: Vec<(usize, usize, usize, Vec<[i32; 2]>)> =
        all(0).map(|(level, i, j)| (level, i, j, Vec::new())).collect();
    while let Some((level, i, j, mut kept)) = open.pop() {
        let (x, y, corners) = placed(level, i, j);
        let halved = halved(level, i, j);
        for piece in &columns[&corners] {
            let taken = kept.iter().any(|kept| kept[0] <= piece.high && piece.low <= kept[1]);
            if taken || (halved && !keeps(level, i, j, piece.low, piece.high)) {
                continue;
            }
            if halved {
                kept.push([piece.low, piece.high]);
            }
            for &(from, to, shape) in &piece.bricks {
                let ext = [x[1] - x[0], y[1] - y[0], to - from].map(|e| e as u16);
                let brick = Brick { min: [x[0], y[0], from], ext, shape, material: 0, colour };
                // The other three quarters are this one's mirror images.
                let across = brick.across(0, 0);
                bricks.extend([brick, across, brick.across(1, 0), across.across(1, 0)]);
            }
        }
        if halved {
            let inside = (0..4).map(|child| (2 * i + child % 2, 2 * j + child / 2));
            open.extend(inside.map(|(i, j)| (level + 1, i, j, kept.clone())));
        }
    }
    Solid { bricks: merge(crate::solid::trimmed(bricks, holes)), ..Solid::default() }
}

#[cfg(test)]
mod tests {
    use super::super::Form;
    use super::*;
    use crate::Brick;

    /// The control points of one of the outlines to start from.
    fn preset(key: &str) -> [[i64; 2]; POINTS] {
        PRESETS.iter().find(|preset| preset.0 == key).expect("a preset's key").1
    }

    /// The top of the bricks over a place given in sixteenths.
    fn top(bricks: &[Brick], px: i64, py: i64) -> Option<i64> {
        let over = |b: &&Brick| {
            let (x, y) = (px - 16 * b.min[0] as i64, py - 16 * b.min[1] as i64);
            0 <= x && x <= 16 * b.ext[0] as i64 && 0 <= y && y <= 16 * b.ext[1] as i64
        };
        let over: Vec<&Brick> = bricks.iter().filter(over).collect();
        let high = over.iter().map(|b| 16 * b.max()[2] as i64).max()?;
        let low = over.iter().map(|b| 16 * b.min[2] as i64).min()?;
        let held = |z: &i64| {
            over.iter().any(|b| {
                let min = b.min.map(|low| 16 * low as i64);
                let at = [px - min[0], py - min[1], z - min[2]];
                let ext = b.ext.map(|side| 16 * side as i64);
                (0..=ext[2]).contains(&at[2])
                    && crate::shape::shape(b.shape).unwrap().holds(ext, at)
            })
        };
        (low..=high).rev().find(held)
    }

    /// The surface has no step along the side of a finer square of cuts,
    /// where a long brick outside meets two short ones inside: on a hat
    /// and on a bell, seen from above, the top of the bricks just either
    /// side of any lattice line is never a microbrick apart.
    #[test]
    fn the_surface_is_flush_where_finer_bricks_meet_coarser() {
        for (key, points, thickness) in [("hat", OUTLINES[6].1, 3), ("bell", preset("bell"), 8)] {
            let made = Revolve { hollow: 1, thickness, ..Revolve::default() }.preset(points);
            let (bricks, reach) = (made.solid([0; 4]).bricks, made.reach());
            // Either side of the line a whole number along x, and along y,
            // at places a quarter of a microbrick apart along it.
            for (line, along) in
                (1..reach).flat_map(|k| (1..16 * reach).step_by(4).map(move |t| (k, t)))
            {
                let sides = [16 * line - 1, 16 * line + 1];
                for [one, other] in [sides.map(|x| [x, along]), sides.map(|y| [along, y])] {
                    // The rim is an edge, not a step.
                    if (one[0] as f64).hypot(one[1] as f64) / 16.0 > reach as f64 - 2.0 {
                        continue;
                    }
                    let tops = [one, other].map(|at| top(&bricks, at[0], at[1]));
                    let [Some(a), Some(b)] = tops else { continue };
                    let step = (a - b).abs() as f64 / 16.0;
                    assert!(step <= 1.0, "{key}: a step of {step:.2} at {one:?}, in sixteenths");
                }
            }
        }
    }

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// A solid revolve with these control points: each a distance from
    /// the axis and a height.
    fn made(points: [[i64; 2]; POINTS]) -> Revolve {
        Revolve { hollow: 0, ..Revolve::default() }.preset(points)
    }

    /// Outlines to try: a dome, a bell, a vase, a cone, a cylinder, a
    /// ball, and a hat whose brim dips and turns up.
    const OUTLINES: [(&str, [[i64; 2]; POINTS]); 7] = [
        ("dome", [[24, 0], [24, 11], [20, 24], [0, 40]]),
        ("bell", [[30, 0], [21, 12], [14, 22], [0, 44]]),
        ("vase", [[12, 0], [26, 30], [21, 57], [14, 70]]),
        ("cone", [[30, 0], [20, 20], [15, 30], [0, 60]]),
        ("cylinder", [[20, 0], [20, 6], [20, 20], [20, 40]]),
        ("ball", [[0, 0], [24, 24], [10, 43], [0, 48]]),
        ("hat", [[0, 30], [16, 4], [30, 7], [36, 12]]),
    ];

    /// Every outline to start from builds, hollow as it is added.
    #[test]
    fn every_preset_builds() {
        for (name, points, thickness) in PRESETS {
            let bricks =
                Revolve { thickness, ..Revolve::default() }.preset(points).solid([0; 4]).bricks;
            assert!(!bricks.is_empty(), "{name}");
        }
    }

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
    /// the axis, and comes to a blunt point on the axis.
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
        // A top on the axis is a blunt point: the curve arrives there
        // rising, and less steeply than the straight line from the middle
        // point, which rises 16 in 20.
        let dome = made(OUTLINES[0].1).outline();
        let (last, before) = (dome[dome.len() - 1], dome[dome.len() - 2]);
        let (rise, run) = (last[1] - before[1], before[0] - last[0]);
        assert!(rise / run > 0.2 && rise / run < 0.6, "{before:?} to {last:?}");
    }

    /// It is as wide as its outline reaches and as high as its points,
    /// and has nearly the volume of the true solid: within a tenth, and
    /// the half microbrick over its whole plan that its foot and its top
    /// are each rounded by, which is much of a solid as thin as the hat.
    #[test]
    fn it_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for (name, points) in OUTLINES {
            let made = made(points);
            let (low, high) = Form::Revolve(made).bounds();
            let reach = made.reach() as i32;
            let heights = made.closed().into_iter().map(|point| point[1]);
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
            let rounded = std::f64::consts::PI * (reach * reach) as f64 / truly(&made);
            assert!((share - 1.0).abs() < 0.1 + rounded, "{name}: {share:.3} of the true volume");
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
        let tube = wall(OUTLINES[4].1);
        // Radii 12 to 20, and 40 high.
        let truly = std::f64::consts::PI * (20.0f64.powi(2) - 12.0f64.powi(2)) * 40.0;
        let share = volume(&tube) / truly;
        assert!((0.8..1.2).contains(&share), "{share:.3} of a tube");
        let dome = wall(OUTLINES[0].1);
        let by_axis = |b: &Brick| (0..3).all(|a| b.min[a] <= 0 && b.max()[a] >= 1);
        assert!(!dome.iter().any(by_axis), "a dome is open underneath");
        for z in 0..40 {
            assert!(dome.iter().any(|b| b.min[2] <= z && z < b.max()[2]), "nothing at {z}");
        }
        // A hat's wall follows its dip: it is thin where the brim is low.
        let hat = wall(OUTLINES[6].1);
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
        let hat = made(OUTLINES[6].1);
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
        let mut flat = made([[0, 30], [0, 10], [0, 11], [0, 12]]);
        flat.settle();
        assert_eq!(flat.points(), [[0.0, 30.0], [1.0, 10.0], [0.0, 11.0], [0.0, 12.0]]);
        let dome = Revolve { hollow: 1, ..made(OUTLINES[0].1) };
        let dots = dome.handles();
        assert_eq!(dots.len(), POINTS);
        for (point, dot) in dots.iter().enumerate() {
            assert_eq!((dot.setting, dot.also), (2 * point, Some((2 * point + 1, 2, true))));
            // It stands clear of the wall, whose outer face the outline is.
            let Some((_, _, halves)) = dot.aside else { panic!("a dot has its height") };
            let stands = [(dome.reach() - dot.inset) as f64, (halves / 2 + dome.foot()) as f64];
            let from = dome.points()[point];
            let far = (stands[0] - from[0]).hypot(stands[1] - from[1]);
            // As far as [`CLEAR`], to the nearest lattice point.
            assert!(far > 1.0 && far < CLEAR + 0.5, "point {point}: {far}");
            assert!(dot.scaled && dot.even.len() == 2 * POINTS, "Shift resizes all of it");
        }
    }

    /// Every brick of a wall is by the outline: its middle is no further
    /// from the curve than the wall is thick, and a few microbricks for
    /// the size of a brick. A top that overhangs a brim has open air
    /// under it, and a neck has open air round it: no brick reaches from
    /// the one down to the other, or stands out from the neck.
    #[test]
    fn a_walls_bricks_are_all_by_its_outline() {
        let shapes = [
            ("funnel", [[70, 60], [20, 20], [38, 23], [45, 30]]),
            ("hourglass", [[40, 60], [18, 30], [32, 16], [40, 14]]),
            ("ball", [[14, 0], [32, 13], [50, 50], [0, 100]]),
            ("hat", OUTLINES[6].1),
        ];
        for (name, points) in shapes {
            let wall = Revolve { hollow: 1, ..made(points) };
            let outline = wall.outline();
            for brick in wall.solid([0; 4]).bricks {
                let (low, high) = (brick.min, brick.max());
                let middle = [0, 1, 2].map(|a| (low[a] + high[a]) as f64 / 2.0);
                let at = [middle[0].hypot(middle[1]), middle[2]];
                let far = outline.iter().map(|p| (p[0] - at[0]).hypot(p[1] - at[1]));
                let far = far.fold(f64::MAX, f64::min);
                assert!(far <= wall.thickness as f64 + 6.0, "{name}: {brick:?} is {far:.1} off");
            }
        }
    }

    /// A hollow pillar is open down its axis: a vortex whose pillar is 10
    /// from the axis, with a wall 4 thick, has no brick at its axis at any
    /// height, and has its wall at every height.
    #[test]
    fn a_hollow_pillar_is_open_down_its_axis() {
        for points in [[[10, 0], [11, 9], [16, 29], [40, 48]], preset("vortex")] {
            let vortex = Revolve { hollow: 1, thickness: 4, ..Revolve::default() }.preset(points);
            let bricks = vortex.solid([0; 4]).bricks;
            // A place in sixteenths of a microbrick, on no brick's face.
            let held = |x: i64, z: i64| {
                let p = [16 * x + 5, 3, 16 * z + 7];
                bricks.iter().any(|b| {
                    let at: [i64; 3] = std::array::from_fn(|a| p[a] - 16 * b.min[a] as i64);
                    let ext: [i64; 3] = std::array::from_fn(|a| 16 * b.ext[a] as i64);
                    (0..3).all(|a| (0..=ext[a]).contains(&at[a]))
                        && crate::shape::shape(b.shape).unwrap().holds(ext, at)
                })
            };
            for z in points[0][1]..48 {
                assert!(!held(0, z), "{points:?}: the axis is filled at height {z}");
                assert!((0..40).any(|x| held(x, z)), "{points:?}: no wall at height {z}");
            }
        }
    }

    /// A hat's surface is where its outline is, all over: seen from above,
    /// the top of the bricks at every place is within a microbrick and a
    /// half of the outline's height at that distance from the axis, and at
    /// few places more than two thirds of one. Its crown is steep, and
    /// there a ring half a microbrick from where its corners are is more
    /// than a microbrick too high or too low.
    #[test]
    fn a_hats_surface_is_where_its_outline_is() {
        let hat = Revolve { hollow: 1, thickness: 3, ..Revolve::default() }.preset(OUTLINES[6].1);
        let (bricks, outline) = (hat.solid([0; 4]).bricks, hat.outline());
        let held = |p: [i64; 3]| {
            bricks.iter().any(|b| {
                let at: [i64; 3] = std::array::from_fn(|a| p[a] - 16 * b.min[a] as i64);
                let ext: [i64; 3] = std::array::from_fn(|a| 16 * b.ext[a] as i64);
                (0..3).all(|a| (0..=ext[a]).contains(&at[a]))
                    && crate::shape::shape(b.shape).unwrap().holds(ext, at)
            })
        };
        let (mut worst, mut off) = (0.0f64, 0);
        for (x, y) in (0..34i64).flat_map(|x| (0..34i64).map(move |y| (x, y))) {
            let far = (x as f64 + 0.5).hypot(y as f64 + 0.5);
            if far > 34.0 {
                continue;
            }
            // The outline's height at that distance, and the highest
            // place held there, in sixteenths.
            let step = outline.windows(2).find(|step| (step[0][0] <= far) != (step[1][0] <= far));
            let [a, b] = [step.unwrap()[0], step.unwrap()[1]];
            let wanted = a[1] + (far - a[0]) / (b[0] - a[0]) * (b[1] - a[1]);
            let top =
                (-16 * 8..16 * 32).rev().step_by(2).find(|z| held([16 * x + 7, 16 * y + 9, *z]));
            let away = (top.expect("the hat is over all of it") as f64 / 16.0 - wanted).abs();
            (worst, off) = (worst.max(away), off + (away > 0.67) as usize);
        }
        assert!(worst < 1.9 && off < 50, "{worst:.2} at the worst, {off} places off");
    }

    /// No dot is under the ground the revolve stands on: the vase's first
    /// point is at its foot, where its wall leans outward, and its dot is
    /// above the foot and clear of the wall.
    #[test]
    fn no_dot_is_under_the_foot() {
        for (name, points, thickness) in PRESETS {
            let made = Revolve { thickness, ..Revolve::default() }.preset(points);
            for dot in made.handles() {
                let Some((_, _, twice)) = dot.aside else { panic!("a dot has its height") };
                assert!(twice >= 0, "{name}: a dot {twice} half microbricks above the foot");
            }
        }
    }

    /// A thin wall that climbs steeply has a smooth outer face: seen from
    /// any side at any height, the wall reaches out to within a microbrick
    /// and a half of its outline. Built as thin as asked, where that is
    /// thinner than its bricks need, every other brick is sunk into it.
    #[test]
    fn a_thin_steep_wall_has_a_smooth_face() {
        let wall = Revolve {
            hollow: 1,
            thickness: 4,
            ..made([[100, 0], [108, 20], [112, 40], [100, 80]])
        };
        let (bricks, outline) = (wall.solid([0; 4]).bricks, wall.outline());
        let holds = |p: [f64; 3]| {
            bricks.iter().any(|b| {
                let ext = [0, 1, 2].map(|a| b.ext[a] as i64 * 4);
                let q = [0, 1, 2].map(|a| ((p[a] - b.min[a] as f64) * 4.0).floor() as i64);
                (0..3).all(|a| q[a] >= 0 && q[a] < ext[a])
                    && crate::shape::shape(b.shape).is_some_and(|shape| shape.holds(ext, q))
            })
        };
        for turn in 0..24 {
            let (out, up) = (turn as f64 * 0.065).sin_cos();
            for z in (10..70).step_by(7) {
                let high = z as f64 + 0.4;
                let truly = outline
                    .windows(2)
                    .find(|pair| (pair[0][1] <= high) != (pair[1][1] <= high))
                    .map_or(0.0, |pair| pair[0][0]);
                let reached = (0..480)
                    .rev()
                    .map(|far| far as f64 / 4.0)
                    .find(|far| holds([far * up + 0.01, far * out + 0.01, high]))
                    .unwrap_or(0.0);
                assert!(truly - reached < 1.5, "turn {turn}, {z} high: {reached} of {truly}");
            }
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
