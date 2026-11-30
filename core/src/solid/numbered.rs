//! Solids with sloped faces both ways at once, built with no steps.
//!
//! Each axis is cut at chosen lattice places, and each cut is given a
//! number. The cuts divide space into boxes. A rule says, from the three
//! numbers of a box's corner, whether that corner is in the solid. Each box
//! is then filled with the one brick whose corners are its corners in the
//! solid. Neighbouring boxes share their corners, so their bricks meet face
//! to face along every edge: the surface has no steps and no gaps, whatever
//! the rule.
//!
//! The rule decides the solid. Two examples, with `i`, `j` and `k` the
//! numbers along x, y and z:
//!
//! - `k <= min(i, j)`, with numbers that count inward from the edges of a
//!   rectangle: a pyramid. Its boxes hold ramps, and hips along the ridges.
//!
//! - `i + j + k <= K`, with numbers that count outward from the middle and
//!   cuts evenly spaced: half an octahedron. Its boxes hold a corner of a
//!   box, or a box less a corner.
//!
//! A hollow solid is the same solid less a smaller one from the same cuts:
//! the corners the rule puts deeper than the wall's thickness. A box the
//! smaller solid cuts through holds what is left of the box.

use crate::brick::shape::{rest, shape, Mask, CUBE};
use crate::solid::merge::merge;
use crate::Brick;

/// A cut across an axis: where it is, and its number.
pub type Cut = (i32, i32);

/// The cuts of an axis whose two halves are alike. `outward` is the cuts
/// of one half as distances from the middle, the nearest first, which must
/// be at no distance. An odd `size` has its middle in the middle of a
/// cell, so its halves stand a microbrick apart, and the strip between
/// them has the middle's number on both sides.
pub fn mirrored(size: i64, outward: &[Cut]) -> Vec<Cut> {
    let odd = (size % 2) as i32;
    let low = outward.iter().rev().map(|&(far, number)| (-far, number));
    let high = outward.iter().map(|&(far, number)| (odd + far, number));
    let mut cuts: Vec<Cut> = low.chain(high).collect();
    // An even size has one cut through its middle, not two.
    cuts.dedup();
    cuts
}

/// The fewest numbers a hollow round solid's wall is thick: fewer, and a
/// box the hollow cuts through is not whole in the solid, and holds no one
/// brick. The space inside is as many numbers across at least, so that it
/// is round too.
pub const WALL: usize = 3;
/// The least radius a hollow round solid can have: room for a wall and a
/// space of that many numbers each, at two microbricks a number.
pub const HOLLOW_RADIUS: i64 = 4 * WALL as i64;

/// What decides how many numbers a round solid is cut into: its least
/// radius where it is widest, and the thickness of its wall if it is
/// hollow, both in microbricks.
#[derive(Clone, Copy)]
pub struct Round {
    pub least: f64,
    pub wall: Option<f64>,
}

impl Round {
    /// The share of the numbers that the wall is: the space inside is the
    /// same solid smaller, and a solid `1 - t / r` as large has that
    /// squared of the numbers.
    fn share(&self) -> Option<f64> {
        self.wall.map(|thick| 1.0 - (1.0 - thick / self.least).max(0.0).powi(2))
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
    pub fn wanted(&self) -> usize {
        let smooth = 2.0 * self.least.sqrt();
        let thin = self.share().map_or(0.0, |share| WALL as f64 / share);
        (smooth.max(thin).min(self.least / 2.0).round() as usize).max(1)
    }

    /// How many of `count` numbers a hollow one's wall is thick: the
    /// nearest whole number to its thickness, with at least [`WALL`] in
    /// the wall and in the space. `None` for a solid one, and for one cut
    /// into too few numbers to be hollow.
    pub fn wall(&self, count: usize) -> Option<usize> {
        let share = self.share().filter(|_| count >= 2 * WALL)?;
        Some(((count as f64 * share).round() as usize).clamp(WALL, count - WALL))
    }

    /// How thick a wall of `wall` numbers out of `count` is built, in
    /// microbricks, where the solid is narrowest.
    pub fn thickness(&self, count: usize, wall: usize) -> i64 {
        let inside = 1.0 - wall as f64 / count as f64;
        ((self.least * (1.0 - inside.sqrt())).round() as i64).max(1)
    }
}

/// How far from where it belongs a cut may be put, in microbricks: each
/// is tried in turn until the cuts can be laid.
pub const SLACKS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];

/// The cuts along one axis of a round solid as distances from the middle,
/// numbered from 0, or `None` if the lattice has no room for `count` of
/// them.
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
#[expect(
    clippy::too_many_arguments,
    reason = "the cuts are given as the numbers the solid is described by, each its own measure; a struct would only name them twice"
)]
pub fn cuts(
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
    states[count] = choices(count).into_iter().map(|t| (t, 1.0, (t - ideal(count)).powi(2), 0)).collect();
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
                    Some(_) => {},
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

/// The bricks of the solid that the cuts and a rule make.
///
/// `over` is the rule: how far above the surface a corner with those three
/// numbers is, in numbers. A corner is in the solid where that is nothing
/// or less. It must never fall going up the cuts across z, which lets each
/// upright column of boxes find its part of the surface by halving instead
/// of looking at every box.
///
/// With a `wall`, the solid is hollow: the corners that many numbers or
/// more under the surface are taken out. The wall must be thick enough
/// that a box the hollow cuts through is whole in the solid.
pub fn bricks(cuts: [&[Cut]; 3], over: impl Fn([i32; 3]) -> i32, wall: Option<i32>, colour: [u8; 4]) -> Vec<Brick> {
    let [xs, ys, zs] = cuts;
    let mut out = Vec::new();
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            // How far over the surface a corner of the column is at a
            // height: bit 0 of `corner` is its side along x, bit 1 along y.
            let level = |corner: u8, z: i32| over([x[(corner & 1) as usize].1, y[(corner >> 1 & 1) as usize].1, z]);
            // How many of the cuts across z, from the lowest, have all four
            // corners of the column that deep, and how many have any in
            // the solid.
            let all = |deep: i32| zs.partition_point(|z| (0..4).all(|c| level(c, z.1) <= deep));
            let any = zs.partition_point(|z| (0..4).any(|c| level(c, z.1) <= 0));
            let mut push = |from: usize, to: usize, shape: Mask| {
                let ext = [x[1].0 - x[0].0, y[1].0 - y[0].0, zs[to].0 - zs[from].0];
                let min = [x[0].0, y[0].0, zs[from].0];
                out.push(Brick { min, ext: ext.map(|e| e as u16), shape, material: 0, colour });
            };
            // The boxes below the surface are whole. In a solid they are
            // one brick; in a hollow one, those wholly in the hollow are
            // nothing. Only the boxes from there up are looked at.
            let first = match wall {
                Some(wall) => all(-wall).saturating_sub(1),
                None => {
                    let whole = all(0).saturating_sub(1);
                    if whole > 0 {
                        push(0, whole, CUBE);
                    }
                    whole
                },
            };
            for low in first..any.min(zs.len() - 1) {
                let mask = |deep: i32| {
                    (0..8u8)
                        .filter(|c| level(c & 3, zs[low + (c >> 2) as usize].1) <= deep)
                        .fold(0, |mask, c| mask | 1 << c)
                };
                let (outer, hollow) = (mask(0), wall.map_or(0, |wall| mask(-wall)));
                // A hollow with no brick's shape is flat: it takes nothing.
                let brick = match shape(hollow) {
                    Some(_) => {
                        debug_assert_eq!(outer, CUBE, "the wall is thinner than the cuts");
                        rest(hollow)
                    },
                    None => Some(outer),
                };
                if let Some(mask) = brick.filter(|&mask| shape(mask).is_some()) {
                    push(low, low + 1, mask);
                }
            }
        }
    }
    merge(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brick::shape::Kind;

    /// Numbers that count from 0 at the middle to `count` at `reach`, in
    /// even steps.
    fn even(reach: i32, count: i32) -> Vec<Cut> {
        (0..=count).map(|i| (i * reach / count, i)).collect()
    }

    fn kinds(bricks: &[Brick]) -> Vec<Kind> {
        let mut kinds: Vec<Kind> = bricks.iter().map(|b| shape(b.shape).unwrap().kind).collect();
        kinds.sort_by_key(|kind| *kind as u8);
        kinds.dedup();
        kinds
    }

    fn volume6(bricks: &[Brick]) -> i64 {
        bricks.iter().map(Brick::volume6).sum()
    }

    /// With even cuts, `i + j + k <= K` is the solid |x| + |y| + z <= reach:
    /// half an octahedron, whose volume is two thirds of reach cubed.
    #[test]
    fn a_sum_of_numbers_is_half_an_octahedron_of_corners() {
        let side = mirrored(24, &even(12, 4));
        assert_eq!(side.len(), 9);
        let up = even(12, 4);
        let made = bricks([&side, &side, &up], |n| n[0] + n[1] + n[2] - 4, None, [0; 4]);
        assert_eq!(volume6(&made), 6 * 2 * 12 * 12 * 12 / 3);
        assert_eq!(kinds(&made), [Kind::Cube, Kind::Tet, Kind::Cut]);
        // Hollow, with a wall of two numbers: the same less one half as far.
        let shell = bricks([&side, &side, &up], |n| n[0] + n[1] + n[2] - 4, Some(2), [0; 4]);
        assert_eq!(volume6(&shell), 6 * 2 * (12 * 12 * 12 - 6 * 6 * 6) / 3);
        assert!(shell.iter().all(|b| b.min[2] >= 0));
    }

    /// An odd size has a strip a microbrick wide through its middle.
    #[test]
    fn an_odd_size_stands_its_halves_a_microbrick_apart() {
        let cuts = mirrored(5, &[(0, 0), (2, 1)]);
        assert_eq!(cuts, [(-2, 1), (0, 0), (1, 0), (3, 1)]);
        assert_eq!(mirrored(4, &[(0, 0), (2, 1)]), [(-2, 1), (0, 0), (2, 1)]);
    }
}
