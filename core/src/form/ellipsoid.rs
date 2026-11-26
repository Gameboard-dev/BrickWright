//! The ellipsoid, the dome and the segment: a ball that can be longer one
//! way than another, its upper half standing on the ground, or the slice
//! of it between two level cuts. With sizes all alike it is a sphere.
//!
//! It is built by the numbered cuts of [`crate::numbered`], whole, with no
//! steps. A sphere is `x² + y² + z² <= r²`: a sum of one term for each
//! axis. Each axis is cut at distances from the middle numbered 0 to `K`,
//! with cut `i` where its term is `i / K` of `r²`, which is at
//! `r sqrt(i / K)`. A corner of the cuts' boxes is then in the sphere
//! where its three numbers add up to `K` or less, and one whose numbers
//! add up to `K` is on the sphere itself. So every corner of the surface
//! is on the true sphere, as nearly as the lattice has a place for it,
//! and the bricks between are flat facets: a corner of a box, or a box
//! less a corner.
//!
//! The lower half of a sphere is its upper half's mirror image. A dome and
//! a segment are cut off flat at cuts across z, which are put where the
//! flat faces are to be.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, mirrored, Cut};
use crate::solid::Solid;

const KINDS: &[&str] = &["whole", "dome", "segment"];
const DOME: i64 = 1;
const SEGMENT: i64 = 2;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// An ellipsoid, a dome (its upper half) or a segment (a slice of it).
    Ellipsoid, "ellipsoid" {
        /// Whether it is whole, its upper half, or a slice.
        kind: Kind::Choice(KINDS) => 0,
        /// Its size along x, in microbricks.
        width: SIZE => 32,
        /// Its size along y.
        depth: SIZE => 32,
        /// Its height: a dome's from the ground to its top, and a segment's
        /// before anything is cut off it.
        height: SIZE => 32,
        /// Whether it is only its surface. A dome is open underneath.
        hollow: Kind::Flag => 0,
        /// How thick a hollow one's wall is where it is narrowest.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// How much of a segment's height is cut off at the bottom.
        below: Kind::Whole { min: 0, max: LONGEST as i64 } => 20,
        /// How much of a segment's height is cut off at the top.
        above: Kind::Whole { min: 0, max: LONGEST as i64 } => 0,
    }
}

/// The fewest numbers a hollow one's wall is thick: fewer, and a box the
/// hollow cuts through is not whole in the solid, and holds no one brick.
/// The space inside is as many numbers across at least, so that it is
/// round too.
const WALL: usize = 3;
/// The least radius a hollow one can have: room for a wall and a space of
/// that many numbers each, at two microbricks a number.
const HOLLOW_RADIUS: i64 = 4 * WALL as i64;
/// How far from where it belongs a cut may be put, in microbricks: each
/// is tried in turn until the cuts can be laid.
const SLACKS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];

/// The cuts along one axis as distances from the middle, numbered from 0,
/// or `None` if the lattice has no room for `count` of them.
///
/// `first` is the nearest a cut can be to the middle: nothing where the
/// middle is on a lattice plane, half a microbrick where it is in the
/// middle of a cell. Cut `i` belongs where its distance over `radius`,
/// squared, is `first_u + i * step_u`. The last cut is the solid's own
/// `side`, where its size puts it. `fixed` are distances between the
/// first cut and the last that some cut must be at, for a flat face
/// there: each takes the place of the cut that belongs nearest it, and is
/// where it must be whatever that does to the gaps. `None` too if two of
/// them want one cut.
///
/// The cuts are the lattice places nearest those, by least total squared
/// distance and none more than `slack` away, among those whose gaps never
/// grow going outward, which keeps the solid convex. A large solid needs
/// more slack: its gaps change by less than a microbrick over many cuts,
/// and whole gaps that never grow cannot follow that closely. Rounding each cut on its own gives gaps like 2, 1, 2,
/// 1: a surface that folds in and out along every ring. So they are chosen
/// together, by an exact search from the outside in over the few lattice
/// places near each ideal one. The state is a cut and the gap outside it.
/// https://en.wikipedia.org/wiki/Dynamic_programming
fn cuts(
    radius: f64,
    side: f64,
    first: f64,
    count: usize,
    first_u: f64,
    step_u: f64,
    slack: f64,
    fixed: &[f64],
) -> Option<Vec<f64>> {
    let ideal = |i: usize| radius * (first_u + i as f64 * step_u).max(0.0).sqrt();
    let mut pinned: Vec<Option<f64>> = vec![None; count + 1];
    for &at in fixed.iter().filter(|at| first < **at && **at < side) {
        let off = |i: &usize| (ideal(*i) - at).abs();
        let nearest = (1..count).min_by(|a, b| off(a).total_cmp(&off(b)))?;
        if pinned[nearest].is_some_and(|other| other != at) {
            return None;
        }
        pinned[nearest] = Some(at);
    }
    let choices = |i: usize| -> Vec<f64> {
        let near = first + (ideal(i) - first).round();
        match (i, pinned[i]) {
            (0, _) => vec![first],
            (_, Some(at)) => vec![at],
            _ if i == count => vec![side],
            _ => (-slack as i64..=slack as i64)
                .map(|by| near + by as f64)
                .filter(|t| *t > first && (t - ideal(i)).abs() <= slack)
                .collect(),
        }
    };
    // For each cut, its states: the cut, the gap outside it, the cost so
    // far, and which state of the cut outside it this came from.
    let mut states: Vec<Vec<(f64, f64, f64, usize)>> = vec![Vec::new(); count + 1];
    states[count] =
        choices(count).into_iter().map(|t| (t, 1.0, (t - ideal(count)).powi(2), 0)).collect();
    for i in (0..count).rev() {
        let mut found: Vec<(f64, f64, f64, usize)> = Vec::new();
        for t in choices(i) {
            for (from, &(outer, gap, cost, _)) in states[i + 1].iter().enumerate() {
                let free = pinned[i].is_none() && pinned[i + 1].is_none();
                if outer - t < if free { gap } else { 1.0 } {
                    continue;
                }
                let state = (t, outer - t, cost + (t - ideal(i)).powi(2), from);
                match found.iter_mut().find(|s| s.0 == state.0 && s.1 == state.1) {
                    Some(s) if s.2 > state.2 => *s = state,
                    Some(_) => {}
                    None => found.push(state),
                }
            }
        }
        states[i] = found;
    }
    let mut at = (0..states[0].len()).min_by(|a, b| states[0][*a].2.total_cmp(&states[0][*b].2))?;
    let mut cuts = Vec::with_capacity(count + 1);
    for level in &states {
        cuts.push(level[at].0);
        at = level[at].3;
    }
    Some(cuts)
}

/// How much further out than the true surface the corners may be aimed,
/// in microbricks. Corners on the surface itself make a solid that lies
/// inside it everywhere else. Aiming a little outside shares the
/// difference between the two sides. Each is tried and the closest kept.
const SWELLS: [f64; 3] = [0.0, 0.15, 0.3];

/// How many columns each way [`mismatch`] measures at.
const COLUMNS: usize = 40;

/// How far the solid that cuts make is from the true one: the mean
/// distance between their surfaces measured up z, over an eighth of the
/// solid seen from above.
///
/// The faceted solid is where the numbers of a point's three distances add
/// up to `count` or less, a distance between two cuts having a number
/// between theirs. So its height over a point is found directly: nothing
/// has to be built to score a choice of cuts, and many can be tried.
fn mismatch(cuts: &[Vec<f64>; 3], count: usize, radii: [f64; 3]) -> f64 {
    // The number of a distance along an axis: nothing across the flat
    // middle, and past the last cut, outside whatever the other axes say.
    let number = |k: usize, far: f64| {
        let line = &cuts[k];
        match line.partition_point(|cut| *cut <= far) {
            0 => 0.0,
            i if i <= count => (i - 1) as f64 + (far - line[i - 1]) / (line[i] - line[i - 1]),
            _ if far <= line[count] => count as f64,
            _ => 4.0 * count as f64,
        }
    };
    // How far up z a number reaches: the cuts read back from number to
    // distance.
    let reach = |level: f64| {
        let i = (level.floor() as usize).min(count);
        match cuts[2].get(i + 1) {
            Some(next) => cuts[2][i] + (level - i as f64) * (next - cuts[2][i]),
            None => cuts[2][count],
        }
    };
    let (mut off, mut columns) = (0.0, 0.0);
    for i in 0..COLUMNS * COLUMNS {
        let at = |k: usize, column: usize| (column as f64 + 0.5) / COLUMNS as f64 * radii[k];
        let (x, y) = (at(0, i % COLUMNS), at(1, i / COLUMNS));
        let flat = number(0, x) + number(1, y);
        let round = (x / radii[0]).powi(2) + (y / radii[1]).powi(2);
        let truly = radii[2] * (1.0 - round).max(0.0).sqrt();
        let built = if flat > count as f64 { 0.0 } else { reach(count as f64 - flat) };
        if truly > 0.0 || built > 0.0 {
            columns += 1.0;
            off += (truly - built).abs();
        }
    }
    off / f64::max(columns, 1.0)
}

impl Ellipsoid {
    /// Holds the settings to what can be built. A hollow one too small
    /// for a wall and a space inside is made large enough. Its wall is a
    /// whole number of the solid's numbers thick (see
    /// [`Ellipsoid::numbers`]), so a thickness between two of those is built
    /// as the nearer.
    ///
    /// A segment's flat faces are at cuts across z (see
    /// [`Ellipsoid::levels`]): what is cut off below and above is what the
    /// nearest cuts leave, and something is always left.
    pub fn settle(&mut self) {
        if self.hollow != 0 {
            let across = 2 * HOLLOW_RADIUS;
            let high = if self.kind == DOME { HOLLOW_RADIUS } else { across };
            self.width = self.width.max(across);
            self.depth = self.depth.max(across);
            self.height = self.height.max(high);
        }
        if self.kind == SEGMENT {
            self.below = self.below.min(self.height - 1);
            self.above = self.above.min(self.height - 1 - self.below);
            let (half, [low, high]) = (self.height as f64 / 2.0, self.faces());
            (self.below, self.above) = ((half + low) as i64, (half - high) as i64);
        }
        if self.hollow != 0 {
            // What is built is shown only if asking for that builds the
            // same: the numbers a solid is cut into depend on the
            // thickness too.
            let built = Ellipsoid { thickness: self.built_thickness(), ..*self };
            if built.numbers() == self.numbers() {
                *self = built;
            }
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Ellipsoid> {
        None
    }

    /// A dot on each side and one on the top. Each moves its own side and
    /// leaves the opposite side where it is. With Shift, all three sizes
    /// are made the dot's own, and it grows about its middle.
    pub fn handles(&self) -> Vec<Handle> {
        const EVEN: &[(usize, i64)] = &[(1, 2), (2, 2), (3, 2)];
        const OTHERS: [&[usize]; 3] = [&[2, 3], &[1, 3], &[1, 2]];
        let side = |axis: usize, high| Handle {
            even: EVEN,
            alike: OTHERS[axis],
            ..Handle::new(axis + 1, axis, high)
        };
        vec![side(0, false), side(0, true), side(1, false), side(1, true), side(2, true)]
    }

    /// How high the whole solid is that it is the whole or a slice of,
    /// and how much of that is cut off flat below and above. A dome is
    /// the upper half of a solid twice its height.
    fn slice(&self) -> (i64, i64, i64) {
        match self.kind {
            DOME => (2 * self.height, self.height, 0),
            SEGMENT => (self.height, self.below, self.above),
            _ => (self.height, 0, 0),
        }
    }

    /// Where it is cut off flat below and above, as asked: heights from
    /// the whole solid's middle, so the lower is under nothing where that
    /// is below the middle.
    fn asked(&self) -> [f64; 2] {
        let (whole, below, above) = self.slice();
        [below as f64 - whole as f64 / 2.0, whole as f64 / 2.0 - above as f64]
    }

    /// Its radii, and how far its middle is from a lattice plane along
    /// each axis: half a microbrick where its size is odd.
    fn radii(&self) -> ([f64; 3], [f64; 3]) {
        let sizes = [self.width, self.depth, self.slice().0];
        (sizes.map(|size| size as f64 / 2.0), sizes.map(|size| (size % 2) as f64 / 2.0))
    }

    /// Every height a flat face can be at, from the whole solid's middle
    /// and from the lowest up: the cuts across z, below the middle and
    /// above it.
    fn levels(&self) -> Vec<f64> {
        let first = self.radii().1[2];
        let above: Vec<f64> = self.outward().1[2].iter().map(|cut| first + cut.0 as f64).collect();
        let mut levels: Vec<f64> =
            above.iter().rev().map(|far| -far).chain(above.iter().copied()).collect();
        levels.dedup();
        levels
    }

    /// Where its flat faces are built, as heights from the whole solid's
    /// middle: the levels nearest those asked for, and never the same
    /// one, so that something is between them.
    fn faces(&self) -> [f64; 2] {
        let levels = self.levels();
        let nearest = |asked: f64| {
            let off = |i: &usize| (levels[*i] - asked).abs();
            (0..levels.len()).min_by(|a, b| off(a).total_cmp(&off(b))).expect("it has cuts")
        };
        let [low, high] = self.asked().map(nearest);
        match low < high {
            true => [levels[low], levels[high]],
            false if high + 1 < levels.len() => [levels[high], levels[high + 1]],
            false => [levels[high - 1], levels[high]],
        }
    }

    /// Its least radius: where a hollow one's wall is narrowest.
    fn least(&self) -> f64 {
        self.radii().0.into_iter().fold(f64::INFINITY, f64::min)
    }

    /// The share of the numbers that a wall of this thickness is: the
    /// space inside is the same solid smaller, and a solid `1 - t / r` as
    /// large has that squared of the numbers.
    fn wall_share(&self) -> f64 {
        1.0 - (1.0 - self.thickness as f64 / self.least()).max(0.0).powi(2)
    }

    /// How many numbers the solid is best cut into.
    ///
    /// More numbers are finer facets and more bricks. A facet stands off
    /// the true surface by about the radius over eight times the numbers,
    /// so a larger solid needs more of them, but not in proportion: twice
    /// the square root of the least radius, which grows evenly as a side
    /// is dragged. A hollow one needs enough that its wall is [`WALL`] of
    /// them, which for a thin wall is many more. A small one has no room
    /// for so many, since cuts cannot be nearer than a microbrick: there
    /// it is half the least radius.
    fn wanted(&self) -> usize {
        let least = self.least();
        let smooth = 2.0 * least.sqrt();
        let thin = if self.hollow != 0 { WALL as f64 / self.wall_share() } else { 0.0 };
        (smooth.max(thin).min(least / 2.0).round() as usize).max(1)
    }

    /// How many numbers the solid is cut into, and how many of them a
    /// hollow one's wall is thick: the nearest whole number to its
    /// thickness, with at least [`WALL`] in the wall and in the space.
    fn numbers(&self) -> (usize, Option<usize>) {
        let count = self.outward().0;
        let hollow = self.hollow != 0 && count >= 2 * WALL;
        let wall =
            || ((count as f64 * self.wall_share()).round() as usize).clamp(WALL, count - WALL);
        (count, hollow.then(wall))
    }

    /// How thick the wall is built, in microbricks, where it is
    /// narrowest.
    fn built_thickness(&self) -> i64 {
        let (count, wall) = self.numbers();
        let inside = 1.0 - wall.unwrap_or(count) as f64 / count as f64;
        ((self.least() * (1.0 - inside.sqrt())).round() as i64).max(1)
    }

    /// The cuts of each axis outward from its middle, with how many
    /// numbers they have.
    ///
    /// The lattice suits some numbers better than others at each size, so
    /// one fewer and one more than are wanted (see [`Ellipsoid::wanted`]) are
    /// tried too. The cuts are the closest to the true solid (see
    /// [`mismatch`]) of those aimed at each of [`SWELLS`], improved a cut
    /// at a time: each cut is tried a microbrick in and a microbrick out,
    /// wherever that leaves the gaps in order, and the best such move
    /// made until none helps. The search in [`cuts`] places cuts by their
    /// distance from where they belong; this places them by what that
    /// does to the solid, which is the thing wanted.
    /// https://en.wikipedia.org/wiki/Hill_climbing
    ///
    /// The last answer is kept, since a form is asked for its cuts more
    /// than once as it is settled and built.
    fn outward(&self) -> (usize, [Vec<Cut>; 3]) {
        thread_local! {
            static LAST: std::cell::RefCell<Option<(Ellipsoid, (usize, [Vec<Cut>; 3]))>> =
                const { std::cell::RefCell::new(None) };
        }
        // The thickness only matters through the numbers wanted, and the
        // colour of nothing: the key is what the cuts depend on.
        let key = Ellipsoid { thickness: self.wanted() as i64, ..*self };
        let kept = |last: &Option<(Ellipsoid, (usize, [Vec<Cut>; 3]))>| {
            last.as_ref().filter(|(known, _)| *known == key).map(|(_, cuts)| cuts.clone())
        };
        LAST.with_borrow(kept).unwrap_or_else(|| {
            let found = self.search();
            LAST.set(Some((key, found.clone())));
            found
        })
    }

    /// The search [`Ellipsoid::outward`] keeps the answer of.
    fn search(&self) -> (usize, [Vec<Cut>; 3]) {
        let (radii, first) = self.radii();
        // A flat face wants a cut across z at its distance from the
        // middle. Where the lattice has no room for cuts so placed, the
        // solid is cut as if it were whole, and its faces are at the cuts
        // nearest (see [`Ellipsoid::faces`]).
        let faces = self.asked().map(f64::abs);
        let made = |count: usize, swell: f64, fixed: &[f64]| -> Option<[Vec<f64>; 3]> {
            let aimed = radii.map(|radius| radius + swell);
            let first_u: [f64; 3] = std::array::from_fn(|k| (first[k] / aimed[k]).powi(2));
            let step_u = (1.0 - first_u.iter().sum::<f64>()) / count as f64;
            let axis = |k: usize| {
                let fixed = if k == 2 { fixed } else { &[] };
                SLACKS.into_iter().find_map(|slack| {
                    cuts(aimed[k], radii[k], first[k], count, first_u[k], step_u, slack, fixed)
                })
            };
            Some([axis(0)?, axis(1)?, axis(2)?])
        };
        let scored = |count: usize, cuts: [Vec<f64>; 3]| (mismatch(&cuts, count, radii), cuts);
        let closest = |count: usize, fixed: &[f64]| {
            let aimed = SWELLS
                .into_iter()
                .filter_map(|swell| Some(scored(count, made(count, swell, fixed)?)));
            Some((count, aimed.min_by(|a, b| a.0.total_cmp(&b.0))?))
        };
        let wanted = self.wanted();
        let fewest = if self.hollow != 0 { 2 * WALL } else { 1 };
        let best = |fixed: &[f64]| {
            (wanted.saturating_sub(1)..=wanted + 1)
                .filter(|count| *count >= fewest)
                .filter_map(|count| closest(count, fixed))
                .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
        };
        let (count, (mut score, mut cuts)) = best(&faces)
            .or_else(|| best(&[]))
            .or_else(|| closest(1, &[]))
            .expect("one number always has room");
        // Axes that are alike keep the same cuts, so that a sphere stays
        // the same seen along each of them. A cut at a flat face stays
        // where it is, and the axis it is on is like no other.
        let held = |axis: usize, at: f64| axis == 2 && at > first[2] && faces.contains(&at);
        let flat = cuts[2].iter().any(|at| held(2, *at));
        let alike =
            |a: usize, b: usize| a == b || (radii[a] == radii[b] && !(flat && (a == 2 || b == 2)));
        loop {
            let mut better: Option<(f64, [Vec<f64>; 3])> = None;
            for axis in (0..3).filter(|a| (0..*a).all(|b| !alike(*a, b))) {
                let free = (1..count).filter(|i| !held(axis, cuts[axis][*i]));
                for (i, step) in free.flat_map(|i| [(i, -1.0), (i, 1.0)]) {
                    let mut moved = cuts.clone();
                    (0..3).filter(|k| alike(axis, *k)).for_each(|k| moved[k][i] += step);
                    let gaps: Vec<f64> = moved[axis].windows(2).map(|w| w[1] - w[0]).collect();
                    if gaps.iter().any(|gap| *gap < 1.0) || gaps.windows(2).any(|g| g[1] > g[0]) {
                        continue;
                    }
                    let now = mismatch(&moved, count, radii);
                    if now < better.as_ref().map_or(score, |b| b.0) - 1e-9 {
                        better = Some((now, moved));
                    }
                }
            }
            match better {
                Some(found) => (score, cuts) = found,
                None => break,
            }
        }
        let outward = |k: usize| -> Vec<Cut> {
            cuts[k].iter().enumerate().map(|(i, t)| ((t - first[k]) as i32, i as i32)).collect()
        };
        (count, [outward(0), outward(1), outward(2)])
    }

    /// Its solid: bricks, as the numbered cuts give them.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let (count, [x, y, z]) = self.outward();
        let (xs, ys) = (mirrored(self.width, &x), mirrored(self.depth, &y));
        let wall = self.numbers().1.map(|wall| wall as i32);
        let over = |n: [i32; 3]| n[0] + n[1] + n[2] - count as i32;
        let half = |zs: &[Cut]| numbered::bricks([&xs, &ys, zs], over, wall, colour);
        // The upper half stands on the whole solid's middle, or a
        // microbrick above it where its height is odd, with a strip a
        // microbrick high between the halves.
        let whole = self.slice().0;
        let (middle, odd) = ((whole / 2) as i32, (whole % 2) as i32);
        let first = odd as f64 / 2.0;
        // The part of the upper half between two distances from the
        // middle, which are at cuts.
        let between = |from: f64, to: f64| {
            let at = |far: f64| z.iter().position(|cut| first + cut.0 as f64 >= far);
            let (Some(from), Some(to)) = (at(from), at(to)) else { return Vec::new() };
            let raised: Vec<Cut> =
                z[from..=to].iter().map(|&(far, n)| (middle + odd + far, n)).collect();
            half(&raised)
        };
        let [low, high] = self.faces();
        let mut bricks = Vec::new();
        if high > first {
            bricks.extend(between(low.max(first), high));
        }
        if low < -first {
            // The lower half is the upper half's mirror image.
            let lower = between((-high).max(first), -low);
            bricks.extend(lower.iter().map(|brick| brick.across(2, whole as i32)));
        }
        if odd == 1 && low < 0.0 && high > 0.0 {
            bricks.extend(half(&[(middle, 0), (middle + 1, 0)]));
        }
        // It stands on the ground, whatever was cut off below.
        let foot = (whole as f64 / 2.0 + low) as i32;
        bricks.iter_mut().for_each(|brick| brick.min[2] -= foot);
        Solid { bricks: merge(bricks), ..Solid::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Form;
    use super::*;
    use crate::Brick;

    fn whole(width: i64, depth: i64, height: i64) -> Ellipsoid {
        Ellipsoid { width, depth, height, ..Ellipsoid::default() }
    }

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// It fills its box, and has the volume of the true solid to within a
    /// few parts in a hundred.
    #[test]
    fn it_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for (width, depth, height) in
            [(32, 32, 32), (33, 33, 33), (64, 64, 64), (48, 32, 24), (21, 40, 17)]
        {
            let made = whole(width, depth, height);
            let (low, high) = Form::Ellipsoid(made).bounds();
            let (half, deep) = ((width / 2) as i32, (depth / 2) as i32);
            assert_eq!(low, [-half, -deep, 0], "{width} by {depth} by {height}");
            assert_eq!(high, [width as i32 - half, depth as i32 - deep, height as i32]);
            let truly = std::f64::consts::PI / 6.0 * (width * depth * height) as f64;
            let share = volume(&made.solid([0; 4]).bricks) / truly;
            assert!((0.92..=1.06).contains(&share), "{width} by {depth} by {height}: {share}");
        }
        // The largest the game's bricks allow is cut too.
        let (count, _) = whole(4000, 4000, 4000).outward();
        assert!(count > 80, "{count}");
    }

    /// Every brick's mirror image in each of the three planes through the
    /// middle is in it too, and a dome is the upper half of the sphere
    /// twice as high.
    #[test]
    fn it_is_its_own_mirror_image_and_a_dome_is_its_upper_half() {
        for (width, depth, height) in [(32, 32, 32), (33, 31, 27), (48, 32, 24)] {
            let made = whole(width, depth, height);
            let bricks = made.solid([0; 4]).bricks;
            // Along x and y the middle is half a microbrick over where the
            // size is odd.
            for (axis, twice) in [(0, width % 2), (1, depth % 2), (2, height)] {
                let mirrored = crate::merge::merge(
                    bricks.iter().map(|b| b.across(axis, twice as i32)).collect(),
                );
                let key = |b: &Brick| (b.min, b.ext, b.shape);
                let (mut a, mut b): (Vec<_>, Vec<_>) =
                    (bricks.iter().map(key).collect(), mirrored.iter().map(key).collect());
                a.sort();
                b.sort();
                assert_eq!(a, b, "{width} by {depth} by {height}, axis {axis}");
            }
        }
        let dome = Ellipsoid { kind: DOME, height: 16, ..Ellipsoid::default() };
        let whole = volume(&whole(32, 32, 32).solid([0; 4]).bricks);
        assert_eq!(volume(&dome.solid([0; 4]).bricks) * 2.0, whole);
    }

    /// Hollow, it is a wall round a space: under two thirds of the solid,
    /// with nothing at its middle, and a dome is open underneath. One too
    /// small for a wall is made large enough.
    #[test]
    fn a_hollow_one_is_a_wall_round_a_space() {
        let holds = |bricks: &[Brick], p: [i32; 3]| {
            bricks.iter().any(|b| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]))
        };
        let mut hollow = Ellipsoid { hollow: 1, ..whole(40, 40, 40) };
        hollow.settle();
        assert_eq!(hollow.width, 40, "large enough as it is");
        let (shell, solid) = (hollow.solid([0; 4]).bricks, whole(40, 40, 40).solid([0; 4]).bricks);
        assert!(volume(&shell) < 0.67 * volume(&solid));
        assert!(holds(&shell, [0, 0, 39]) && !holds(&shell, [0, 0, 20]));
        let mut dome = Ellipsoid { kind: DOME, hollow: 1, ..whole(40, 40, 20) };
        dome.settle();
        let shell = dome.solid([0; 4]).bricks;
        assert!(holds(&shell, [0, 0, 19]) && !holds(&shell, [0, 0, 0]), "open underneath");
        let mut small = Ellipsoid { hollow: 1, ..whole(6, 6, 6) };
        small.settle();
        assert_eq!((small.width, small.depth, small.height), (24, 24, 24));
        // A thicker wall is more of the solid, and the thickness shown is
        // one that builds what is shown.
        let shell = |thickness: i64| {
            let mut made = Ellipsoid { hollow: 1, thickness, ..whole(120, 120, 120) };
            made.settle();
            let mut again = made;
            again.settle();
            assert_eq!(again, made, "thickness {thickness}");
            (made.thickness, volume(&made.solid([0; 4]).bricks))
        };
        let (thin, thick) = (shell(4), shell(20));
        assert!((3..=6).contains(&thin.0) && (18..=22).contains(&thick.0), "{thin:?} {thick:?}");
        let truly =
            |t: f64| std::f64::consts::PI * 4.0 / 3.0 * (60f64.powi(3) - (60.0 - t).powi(3));
        for (thickness, volume) in [thin, thick] {
            let share = volume / truly(thickness as f64);
            // The thickness shown is a whole number, and what is built is
            // within half a microbrick of it.
            assert!((0.85..=1.15).contains(&share), "thickness {thickness}: {share}");
        }
        let (shell, solid) = (small.solid([0; 4]).bricks, whole(24, 24, 24).solid([0; 4]).bricks);
        assert!(volume(&shell) < 0.85 * volume(&solid));
    }

    /// A segment is the slice between two level cuts, standing on the
    /// ground: as high as what is left, with the volume of that slice of
    /// the true sphere. Cut through the middle and not above, it is the
    /// dome.
    #[test]
    fn a_segment_is_the_slice_between_two_level_cuts() {
        let segment = |below: i64, above: i64, hollow: i64| {
            let mut made = Ellipsoid { kind: SEGMENT, below, above, hollow, ..whole(80, 80, 80) };
            made.settle();
            let mut again = made;
            again.settle();
            assert_eq!(again, made, "cut {below} below and {above} above");
            made
        };
        // The volume of a sphere of radius 40 between two heights from
        // its middle: the integral of pi (r^2 - z^2).
        let truly = |low: f64, high: f64| {
            let part = |z: f64| std::f64::consts::PI * (1600.0 * z - z * z * z / 3.0);
            part(high) - part(low)
        };
        for (below, above) in [(50, 0), (10, 10), (0, 55), (40, 0), (33, 21), (70, 1)] {
            let made = segment(below, above, 0);
            let off = (made.below - below).abs().max((made.above - above).abs());
            assert!(off <= 2, "cut {below} and {above}: built {} and {}", made.below, made.above);
            let bricks = made.solid([0; 4]).bricks;
            let (low, high) = Form::Ellipsoid(made).bounds();
            let left = (80 - made.below - made.above) as i32;
            assert_eq!((low[2], high[2]), (0, left), "cut {below} and {above}");
            let share = volume(&bricks) / truly(made.below as f64 - 40.0, 40.0 - made.above as f64);
            assert!((0.9..=1.1).contains(&share), "cut {below} and {above}: {share}");
        }
        let dome = Ellipsoid { kind: DOME, ..whole(80, 80, 40) };
        assert_eq!(segment(40, 0, 0).solid([0; 4]).bricks, dome.solid([0; 4]).bricks);
        // Everything cut off still leaves something.
        let least = segment(500, 500, 0);
        assert!(least.below + least.above < 80 && !least.solid([0; 4]).bricks.is_empty());
        // Hollow, it is open at both cuts: nothing on its axis.
        let ring = segment(20, 20, 1).solid([0; 4]).bricks;
        let on_axis =
            |b: &Brick| b.min[0] <= 0 && 0 < b.max()[0] && b.min[1] <= 0 && 0 < b.max()[1];
        assert!(!ring.is_empty() && !ring.iter().any(on_axis));
    }
}
