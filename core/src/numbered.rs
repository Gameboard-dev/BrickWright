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
//! - `i + j + k <= K`, with numbers that count outward from the middle and
//!   cuts evenly spaced: half an octahedron. Its boxes hold a corner of a
//!   box, or a box less a corner.
//!
//! Where a box's corners in the solid make no brick's shape, the box gets
//! the brick with the most room that keeps to those corners, which is a
//! little less than the solid there and never more.
//!
//! A hollow solid is the same solid less a smaller one from the same cuts:
//! the corners the rule puts deeper than the wall's thickness. A box the
//! smaller solid cuts through holds what is left of the box.

use crate::merge::merge;
use crate::shape::{hull_of, rest, within, Mask, CUBE};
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
pub fn bricks(
    cuts: [&[Cut]; 3],
    over: impl Fn([i32; 3]) -> i32,
    wall: Option<i32>,
    colour: [u8; 4],
) -> Vec<Brick> {
    let [xs, ys, zs] = cuts;
    let mut out = Vec::new();
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            // How far over the surface a corner of the column is at a
            // height: bit 0 of `corner` is its side along x, bit 1 along y.
            let level = |corner: u8, z: i32| {
                over([x[(corner & 1) as usize].1, y[(corner >> 1 & 1) as usize].1, z])
            };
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
                }
            };
            let top = any.min(zs.len() - 1);
            // The corners that deep of the box from the cut `low` up to
            // the cut `span` above it.
            let mask = |low: usize, span: usize, deep: i32| {
                (0..8u8)
                    .filter(|c| level(c & 3, zs[low + span * (c >> 2) as usize].1) <= deep)
                    .fold(0, |mask, c| mask | 1 << c)
            };
            // How much of the solid such a box's brick holds.
            let room = |low: usize, span: usize| {
                let share = within(mask(low, span, 0)).and_then(hull_of).map_or(0, |s| s.volume6());
                share as i64 * (zs[low + span].0 - zs[low].0) as i64
            };
            let mut low = first;
            while low < top {
                // Two boxes are taken as one where one brick then holds
                // more: a slope twice as steep as the cuts is a ramp
                // through both, and would be a ramp and a step in each.
                let tall = low + 2 < zs.len() && room(low, 2) > room(low, 1) + room(low + 1, 1);
                let span = 1 + tall as usize;
                let (outer, hollow) =
                    (mask(low, span, 0), wall.map_or(0, |wall| mask(low, span, -wall)));
                let brick = match hull_of(hollow) {
                    // What is left of a box the hollow cuts through. A
                    // box it cuts through at the solid's surface has no
                    // one brick, and is left empty.
                    Some(_) if outer == CUBE => rest(hollow),
                    Some(_) => None,
                    // A hollow with no room in it takes nothing.
                    None => within(outer),
                };
                if let Some(mask) = brick {
                    push(low, low + span, mask);
                }
                low += span;
            }
        }
    }
    merge(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{shape, Kind};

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
