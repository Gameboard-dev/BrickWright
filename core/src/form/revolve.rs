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
//! then on the circle through cut `m`, which is ring `m`. So wherever the
//! surface passes a ring, it passes through corners of the cuts' boxes.
//!
//! Each corner is then in the solid or out of it, going by its ring and
//! its height. An upright column of boxes is cut across at every height
//! where one of its four corners goes into the solid or comes out, so a
//! brick's sloped face runs straight from one ring's height to the next
//! ring's. Each box is filled with the bricks that have its corners in the solid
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
        /// How thick a hollow one's wall is, in microbricks, and how
        /// thick any revolve is under the lowest part of a dip.
        thickness: Kind::Whole { min: 2, max: LONGEST as i64 } => 8,
    }
}

/// How far clear of the surface a control point's dot stands, in
/// microbricks.
const CLEAR: f64 = 2.0;

/// How many points of the curve are taken between two control points. The
/// curve between two of those is taken as straight.
const FINE: usize = 48;

/// A point of the outline: how far from the axis, and how high.
type Point = [f64; 2];

/// The heights at which each kind of corner goes into the solid and comes
/// out of it again, in turn from the lowest: it is in the solid from each
/// height at an even place to the next, both ends too.
type Runs = BTreeMap<usize, Vec<i32>>;

/// The heights a column of boxes is cut across at, lowest first, and at
/// each which of its four `corners` are in the solid: bit 0 of a corner's
/// place is its side along x, and bit 1 its side along y. It is cut where
/// any of its corners goes in or comes out, and at the heights in `also`.
///
/// A corner that comes out of the solid and goes in again higher up is
/// out of it between. If the column is cut nowhere between those two
/// heights, the box from the one to the other would have the corner in
/// the solid at its foot and at its top, and so all the way up. So it is
/// cut a microbrick inside each end of such a gap as well.
fn slabs(runs: &Runs, corners: [usize; 4], also: &[i32]) -> Vec<(i32, u8)> {
    let of = |corner: usize| runs.get(&corners[corner]).map_or(&[][..], Vec::as_slice);
    let mut levels: Vec<i32> = (0..4).flat_map(of).chain(also).copied().collect();
    levels.sort_unstable();
    let gaps = (0..4).flat_map(|corner| of(corner).get(1..).unwrap_or_default().chunks_exact(2));
    let open = gaps.filter(|gap| !levels.iter().any(|level| gap[0] < *level && *level < gap[1]));
    let inside: Vec<i32> = open.flat_map(|gap| [gap[0] + 1, gap[1] - 1]).collect();
    levels.extend(inside);
    levels.sort_unstable();
    levels.dedup();
    let held = |corner: &usize, level: i32| {
        of(*corner).chunks(2).any(|pair| pair[0] <= level && level <= pair[pair.len() - 1])
    };
    let mask = |level: i32| (0..4).filter(|c| held(c, level)).fold(0, |mask, c| mask | 1 << c);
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

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Revolve> {
        None
    }

    /// A dot for each control point. It moves out and in for the point's
    /// distance from the axis, and up and down for its height. With Shift,
    /// every point that is off the axis moves out or in with it, so the
    /// whole revolve is made wider or narrower.
    ///
    /// The dot stands off its point, square to the outline there, by
    /// [`CLEAR`]: outward from the axis, or upward where the outline is
    /// level. On the point itself it would be half in the surface.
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
            let stands = [outline[at][0] + square[0] * CLEAR, outline[at][1] + square[1] * CLEAR];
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
    /// end off the axis it carries straight on from the way it came. At an
    /// end on the axis it sets off half way between level and straight for
    /// the middle point. Level, the surface would be round there, as the
    /// top of a ball is; straight, it would be as sharp as a cone's tip.
    /// Between the two it is a blunt point, as the crown of a sombrero is.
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
        // An end's direction: half way between the chord and level if it is
        // on the axis; or the chord's own turned back by as much as the
        // middle's direction is turned from it.
        let end = |at: Point, chord: Point| match at[0] == 0.0 {
            true => unit([chord[0] + chord[0].signum(), chord[1]]),
            false => unit([0, 1].map(|part| 2.0 * chord[part] - middle[part])),
        };
        let ways = [end(points[0], chords[0].0), middle, end(points[2], chords[1].0)];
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
        let widest = self.outline().iter().map(|point| point[0]).fold(0.0, f64::max);
        (widest.round() as i64).max(1)
    }

    /// The lowest lattice plane it reaches down to.
    fn foot(&self) -> i64 {
        let lowest = self.closed().iter().map(|point| point[1]).fold(f64::INFINITY, f64::min);
        lowest.round() as i64
    }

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
    /// have: the largest such square, each time. So everywhere the cuts
    /// are about as fine as they would be for a revolve that reached only
    /// that far, and the finest square is a few microbricks across.
    fn grid(&self, held: &[f64]) -> Vec<Vec<f64>> {
        let reach = self.reach() as f64;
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
        while let Some(last) = levels.last() {
            let share = 1.0 / ((levels[0].len() - 1) << levels.len()) as f64;
            // The square out to cut `to` of the last, cut twice as fine.
            let finer = |to: usize| {
                let cuts = plan(last[to], 2 * to, share, &last[1..to])
                    .filter(|_| 2 * to <= wanted(last[to]))?;
                (0..=to).all(|cut| cuts[2 * cut] == last[cut]).then_some(cuts)
            };
            match (1..last.len() - 1).rev().find_map(finer) {
                Some(cuts) => levels.push(cuts),
                None => break,
            }
        }
        levels
    }

    /// The heights at which a ring this `far` from the axis goes into a
    /// hollow one's wall and comes out of it again, in turn from the
    /// lowest, on the lattice. `solid` is the same for the solid one.
    ///
    /// The wall is the part of the solid that is within `thick` of the
    /// outline. So the outline is the wall's outer face, a crown comes to
    /// the point its outline does, and the wall is as thick as asked
    /// inward from there.
    fn walled(outline: &[Point], solid: &[i32], far: f64, thick: f64) -> Vec<i32> {
        let (Some(&low), Some(&high)) = (solid.first(), solid.last()) else { return Vec::new() };
        // Whether each height from the lowest in the solid to the highest
        // is by the outline. Only the heights by a step of the outline can
        // be within the thickness of it, and only if the ring passes by
        // that step.
        let mut near = vec![false; (high - low + 1) as usize];
        for pair in outline.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a[0].min(b[0]) - thick > far || far > a[0].max(b[0]) + thick {
                continue;
            }
            let step = [b[0] - a[0], b[1] - a[1]];
            let long = step[0] * step[0] + step[1] * step[1];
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
        let reach = self.reach();
        let (outline, closed) = (self.outline(), self.closed());
        let heights = closed.iter().map(|point| point[1]);
        let (low, high) = heights.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let (low, high) = (low.round() as i32, high.round() as i32);
        let far = reach as i32;
        let holes = crate::solid::holes([-far, -far, low], [far, far, high], &self.blocks());
        // The blocks' sides along x and y, as distances from the axis, and
        // across z.
        let sides = holes.iter().flat_map(|hole| hole[..2].iter().flatten());
        let mut held: Vec<f64> = sides.map(|side| side.abs() as f64).collect();
        held.sort_by(f64::total_cmp);
        held.dedup();
        let also: Vec<i32> = holes.iter().flat_map(|hole| hole[2]).collect();
        let levels = self.grid(&held);
        let Some(last) = levels.len().checked_sub(1) else { return Solid::default() };
        // Everything from here is counted in the numbers of the finest
        // level: how many of them a level's cuts are apart, how many the
        // side of its square is from the axis, and how many the rim is.
        let step = |level: usize| 1usize << (last - level);
        let side = |level: usize| (levels[level].len() - 1) * step(level);
        let (rim, kinds) = (side(0), last + 1);
        // The kind of the corner with these two numbers, as a key to its
        // runs. Corners of a kind are alike: on one ring, among boxes of
        // one level, which is the coarsest that is not wholly nearer the
        // axis than the corner.
        let corner = |a: usize, b: usize| {
            let level = (0..=last).rev().find(|level| a.max(b) < side(*level)).unwrap_or(0);
            (a + b) * kinds + level
        };
        // The boxes of one quarter: each level's, but for those within the
        // next level's square. A box is where it begins and ends along x
        // and y, and its corners' kinds.
        let mut boxes = Vec::new();
        for (level, cuts) in levels.iter().enumerate() {
            let finer = levels.get(level + 1).map_or(0, |finer| (finer.len() - 1) / 2);
            let at = |cut: usize| (cuts[cut] as i32, cut * step(level));
            for i in 0..cuts.len() - 1 {
                for j in (0..cuts.len() - 1).filter(|j| i >= finer || *j >= finer) {
                    let (x, y) = ([at(i), at(i + 1)], [at(j), at(j + 1)]);
                    let corners: [usize; 4] =
                        std::array::from_fn(|c| corner(x[c & 1].1, y[c >> 1 & 1].1));
                    boxes.push((x.map(|cut| cut.0), y.map(|cut| cut.0), corners));
                }
            }
        }
        // Ring 0 is the axis itself, which the outline is closed along,
        // and the last ring is as far out as the outline reaches: each is
        // taken a hair inside, where it is plainly in or out.
        let widest = closed.iter().map(|point| point[0]).fold(0.0, f64::max);
        let radius = |ring: f64| reach as f64 * (ring / rim as f64).sqrt();
        // The runs of a ring, numbered in the finest numbers, where the
        // next ring is `apart` from it. No ring past the rim is in the
        // solid. A wall is no thinner than its rings are apart: one that
        // passed between two rings would be no wall.
        let trace = |ring: f64, apart: f64| -> Vec<i32> {
            if ring > rim as f64 {
                return Vec::new();
            }
            let far = radius(ring).clamp(1e-6, (widest - 1e-6).max(1e-6));
            let solid = Self::crossings(&closed, far);
            match self.hollow {
                0 => solid,
                _ => Self::walled(&outline, &solid, far, apart.max(self.thickness as f64)),
            }
        };
        let mut runs = Runs::new();
        for kind in boxes.iter().flat_map(|(_, _, corners)| *corners) {
            let (ring, level) = ((kind / kinds) as f64, kind % kinds);
            let apart = radius(ring + step(level) as f64) - radius(ring);
            runs.entry(kind).or_insert_with(|| trace(ring, apart));
        }
        // The heights a column is cut across at for the sake of one of its
        // edges, between corners of these two kinds, besides those at
        // which its corners go in and come out. Between two such heights,
        // one of each corner, a brick's face is a straight slope from the
        // one corner to the other. That is right where the surface slopes
        // between the two rings, which it is taken to do if the ring half
        // way between them goes in and comes out about half way between
        // their heights: within a quarter of the way, and a microbrick
        // for each height's rounding. Where it does not, the surface is a cliff between
        // the rings, or ends there: the column is then cut a microbrick
        // either side of each height, so that the slope is that short, and
        // what is past it is upright.
        let steep = |one: usize, other: usize| -> Vec<i32> {
            let of = |kind: usize| runs.get(&kind).map_or(&[][..], Vec::as_slice);
            let rings = [one, other].map(|kind| (kind / kinds) as f64);
            let apart = (radius(rings[1]) - radius(rings[0])).abs();
            let between = trace((rings[0] + rings[1]) / 2.0, apart);
            // A ring that is nowhere in the solid has no height to slope
            // to. Where the rings go in and come out a different number of
            // times, the solid begins or ends between them: every height
            // of theirs is then a cliff's.
            if of(one).is_empty() || of(other).is_empty() {
                return Vec::new();
            }
            if of(one).len() != of(other).len() || between.len() != of(one).len() {
                return of(one).iter().chain(of(other)).flat_map(|at| [at - 1, at + 1]).collect();
            }
            let pairs = of(one).iter().zip(of(other)).zip(&between);
            let steep = pairs.filter(|((a, b), half)| {
                (2 * **half - **a - **b).abs() > (**a - **b).abs() / 2 + 2
            });
            steep.flat_map(|((a, b), _)| [a.min(b) + 1, a.max(b) - 1]).collect()
        };
        // Many columns share an edge's two kinds, so each is worked out once.
        let cliffs = std::cell::RefCell::new(BTreeMap::new());
        let cliff = |one: usize, other: usize| -> Vec<i32> {
            cliffs.borrow_mut().entry((one, other)).or_insert_with(|| steep(one, other)).clone()
        };
        // The bricks of an upright column of boxes, by the kinds of its
        // four corners: each from one height to another, with its shape.
        // Whole boxes one on another are one brick. Every column whose
        // corners are of the same kinds is the same, and there are far
        // fewer kinds of column than columns, so each is worked out once.
        let column = |corners: [usize; 4]| -> Vec<(i32, i32, u8)> {
            let edges = [(0, 1), (0, 2), (1, 3), (2, 3)];
            let cliffs = edges.into_iter().flat_map(|(a, b)| cliff(corners[a], corners[b]));
            let across: Vec<i32> = cliffs.chain(also.iter().copied()).collect();
            let mut stack: Vec<(i32, i32, u8)> = Vec::new();
            for pair in slabs(&runs, corners, &across).windows(2) {
                let ((low, under), (high, over)) = (pair[0], pair[1]);
                for &shape in pieces(under | over << 4) {
                    match stack.last_mut() {
                        Some(last) if shape == CUBE && *last == (last.0, low, CUBE) => {
                            last.1 = high
                        }
                        _ => stack.push((low, high, shape)),
                    }
                }
            }
            stack
        };
        let mut columns = BTreeMap::new();
        let mut bricks = Vec::new();
        for (x, y, corners) in boxes {
            let stack: &Vec<(i32, i32, u8)> =
                columns.entry(corners).or_insert_with(|| column(corners));
            for &(from, to, shape) in stack {
                let ext = [x[1] - x[0], y[1] - y[0], to - from].map(|e| e as u16);
                let brick = Brick { min: [x[0], y[0], from], ext, shape, material: 0, colour };
                // The other three quarters are this one's mirror images.
                let across = brick.across(0, 0);
                bricks.extend([brick, across, brick.across(1, 0), across.across(1, 0)]);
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
        let tube = wall([[20, 0], [20, 20], [20, 40]]);
        // Radii 12 to 20, and 40 high.
        let truly = std::f64::consts::PI * (20.0f64.powi(2) - 12.0f64.powi(2)) * 40.0;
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
            // It stands clear of the wall, whose outer face the outline is.
            let Some((_, _, halves)) = dot.aside else { panic!("a dot has its height") };
            let stands = [(dome.reach() - dot.inset) as f64, (halves / 2 + dome.foot()) as f64];
            let from = dome.points()[point];
            let far = (stands[0] - from[0]).hypot(stands[1] - from[1]);
            assert!(far > 1.0 && far < 4.0, "point {point}: {far}");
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
