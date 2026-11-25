//! The quantiser's last step: each outline pulled taut.
//!
//! The steps before this one move every crossing of a region's edge to its
//! nearest lattice point, each on its own. A curve then comes out with small
//! dents: a run of ramps 3, 2 and 3 cells long where the curve wants 3, 3
//! and 2, or a lone wedge beside a level cell at the top of a circle. Each
//! dent is a corner of the outline that bends against both of its
//! neighbours.
//!
//! This step removes those corners. It works on the outline as a polygon:
//!
//! 1. The outline of the pieces is traced as loops of lattice points, with
//!    the region on the left.
//! 2. A corner that bends the other way from both of its neighbours is
//!    removed, and its neighbours joined by a straight edge, provided every
//!    corner the new edge passes over stays less than one cell from it. A
//!    right angle between two edges along the axes is a square corner of
//!    the region and is never removed. This repeats until no corner
//!    qualifies.
//! 3. A new edge that no single brick can make (it rises more than one cell
//!    over more than one cell) is cut into ramps that each rise one cell.
//!    The longer ramps go at the end that keeps the outline bending one way.
//! 4. The loops are filled again with whole cells, wedges and ramps.
//!
//! Every choice is made from the outline's own geometry, never from the
//! direction it is walked in, so a region that is its own mirror image
//! still comes out as one. Where the loops cannot be traced or filled
//! cleanly (an outline that touches itself, or a band so thin that two ramps
//! want one cell), the pieces are returned as they came.

use crate::quantise::Piece;
use std::collections::{BTreeMap, HashSet};

type Point = [i32; 2];

/// The pieces with their outlines pulled taut, or as they were where that
/// cannot be done cleanly.
pub fn taut(pieces: Vec<Piece>) -> Vec<Piece> {
    let smoothed = outlines(&pieces).and_then(|loops| {
        let loops: Vec<Vec<Point>> = loops.iter().map(|ring| smooth(ring)).collect();
        fill(&loops)
    });
    smoothed.unwrap_or(pieces)
}

fn sub(a: Point, b: Point) -> [i64; 2] {
    [(a[0] - b[0]) as i64, (a[1] - b[1]) as i64]
}

fn cross(a: [i64; 2], b: [i64; 2]) -> i64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The outlines of the pieces as loops of corners, the region on the left
/// of each: the edges of every piece, less the edges two pieces share,
/// joined end to end, with the points along straight stretches left out.
/// `None` if an outline touches itself.
pub(crate) fn outlines(pieces: &[Piece]) -> Option<Vec<Vec<Point>>> {
    let mut edges: HashSet<(Point, Point)> = HashSet::new();
    for piece in pieces {
        // The box's corners anticlockwise, keeping those the piece holds.
        let ring: Vec<Point> = [0u8, 1, 3, 2]
            .into_iter()
            .filter(|c| piece.corners >> c & 1 == 1)
            .map(|c| {
                let (u, v) = ((c & 1) as i32, (c >> 1) as i32);
                [piece.low[0] + u * piece.ext[0], piece.low[1] + v * piece.ext[1]]
            })
            .collect();
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            // An edge along an axis is cut into cell-long steps, so that it
            // cancels against a neighbour's whatever their lengths.
            let steps = if dx == 0 || dy == 0 { dx.abs().max(dy.abs()) } else { 1 };
            for n in 0..steps {
                let at = |n: i32| [a[0] + dx * n / steps, a[1] + dy * n / steps];
                if !edges.remove(&(at(n + 1), at(n))) {
                    edges.insert((at(n), at(n + 1)));
                }
            }
        }
    }
    let mut next: BTreeMap<Point, Point> = BTreeMap::new();
    for (a, b) in edges {
        if next.insert(a, b).is_some() {
            return None;
        }
    }
    let mut loops = Vec::new();
    while let Some((start, mut at)) = next.pop_first() {
        let mut ring = vec![start];
        while at != start {
            ring.push(at);
            at = next.remove(&at)?;
        }
        // Leave out the points along straight stretches.
        let n = ring.len();
        let bends = |k: &usize| {
            let (a, b, c) = (ring[(k + n - 1) % n], ring[*k], ring[(k + 1) % n]);
            cross(sub(b, a), sub(c, b)) != 0
        };
        loops.push((0..n).filter(bends).map(|k| ring[k]).collect());
    }
    Some(loops)
}

/// A corner of a loop being smoothed, with the stretch of the original loop
/// it stands for: the places in the original of the corners at or before
/// it and at or after it. For an original corner both are its own place.
/// For a corner made by cutting an edge into ramps they are the edge's ends.
#[derive(Clone, Copy, PartialEq)]
struct Corner {
    at: Point,
    from: usize,
    to: usize,
}

/// How many times steps 2 and 3 are repeated at most. Cutting an edge into
/// ramps can leave a dent where it meets the next edge, which another pass
/// removes; discs up to 60 microbricks in radius settle in four.
const PASSES: usize = 8;

/// Steps 2 and 3 for one loop, repeated until nothing changes. Every pass
/// measures against the original loop, so the outline never moves more than
/// a cell from it however many passes run.
fn smooth(ring: &[Point]) -> Vec<Point> {
    let mut corners: Vec<Corner> =
        ring.iter().enumerate().map(|(k, &at)| Corner { at, from: k, to: k }).collect();
    for _ in 0..PASSES {
        let before = corners.clone();
        corners = in_ramps(&without_dents(ring, corners));
        if corners == before {
            break;
        }
    }
    corners.iter().map(|c| c.at).collect()
}

/// Which way a loop bends at each corner: 1 for a left turn, a corner that
/// sticks out of the region; -1 for a right turn, a notch into it.
fn bends(corners: &[Corner]) -> Vec<i64> {
    let m = corners.len();
    (0..m)
        .map(|i| {
            let (a, b, c) = (corners[(i + m - 1) % m].at, corners[i].at, corners[(i + 1) % m].at);
            cross(sub(b, a), sub(c, b)).signum()
        })
        .collect()
}

/// Step 2: corners that bend against both neighbours are removed, until
/// none qualifies.
fn without_dents(ring: &[Point], mut corners: Vec<Corner>) -> Vec<Corner> {
    // Points along straight stretches, which cutting edges into ramps
    // leaves, are not corners: a dent's neighbours are the corners beyond.
    let bend = bends(&corners);
    corners = (0..corners.len()).filter(|&i| bend[i] != 0).map(|i| corners[i]).collect();
    loop {
        let m = corners.len();
        if m <= 3 {
            return corners;
        }
        let bend = bends(&corners);
        let removable = |i: usize| {
            let (before, after) = ((i + m - 1) % m, (i + 1) % m);
            let into = sub(corners[i].at, corners[before].at);
            let out = sub(corners[after].at, corners[i].at);
            let along_axis = |d: [i64; 2]| d[0] == 0 || d[1] == 0;
            bend[i] != 0
                && bend[before] == -bend[i]
                && bend[after] == -bend[i]
                && !(along_axis(into) && along_axis(out))
                && within_a_cell(ring, corners[before], corners[after])
        };
        // The smallest dents go first: those whose removal changes the
        // region's area least. Taking them in order of size, and not all
        // the notches before all the corners that stick out, keeps a thin
        // band from growing thicker or thinner. Where a notch and a corner
        // beside it are the same size, the notch goes. Two dents of one
        // kind are never neighbours, so removing several at once is well
        // defined.
        let area = |i: usize| {
            let (a, b, c) = (corners[(i + m - 1) % m].at, corners[i].at, corners[(i + 1) % m].at);
            cross(sub(b, a), sub(c, b)).abs()
        };
        let dents: Vec<usize> = (0..m).filter(|&i| removable(i)).collect();
        let least = dents.iter().map(|&i| area(i)).min();
        let smallest: Vec<usize> = dents.into_iter().filter(|&i| Some(area(i)) == least).collect();
        let notches: Vec<usize> = smallest.iter().copied().filter(|&i| bend[i] < 0).collect();
        let drop = if notches.is_empty() { smallest } else { notches };
        if drop.is_empty() {
            return corners;
        }
        corners = (0..m).filter(|i| !drop.contains(i)).map(|i| corners[i]).collect();
        // Removing a corner can leave its neighbours on one straight line.
        let bend = bends(&corners);
        corners = (0..corners.len()).filter(|&i| bend[i] != 0).map(|i| corners[i]).collect();
    }
}

/// Whether every corner of the original loop beside the edge from `a` to
/// `b` is less than one cell from it. The corners looked at are those the
/// two ends stand for; one that lies before the edge's start or past its
/// end, as an end made by cutting a longer edge can stand for, is beside a
/// neighbouring edge and is measured there.
fn within_a_cell(ring: &[Point], a: Corner, b: Corner) -> bool {
    let n = ring.len();
    let d = sub(b.at, a.at);
    let length2 = d[0] * d[0] + d[1] * d[1];
    let mut k = a.from;
    loop {
        let to = sub(ring[k], a.at);
        let along = d[0] * to[0] + d[1] * to[1];
        let off = cross(d, to);
        // The distance is `off` over the edge's length; compared squared,
        // in whole numbers.
        if (0..=length2).contains(&along) && off * off >= length2 {
            return false;
        }
        if k == b.to {
            return true;
        }
        k = (k + 1) % n;
    }
}

/// Step 3: every edge that rises more than one cell over more than one cell
/// is cut into ramps that each rise one cell.
fn in_ramps(corners: &[Corner]) -> Vec<Corner> {
    let m = corners.len();
    let bend = bends(corners);
    let mut out = Vec::with_capacity(m);
    for i in 0..m {
        let (a, b) = (corners[i], corners[(i + 1) % m]);
        out.push(a);
        let d = sub(b.at, a.at);
        let (major, minor) = if d[0].abs() >= d[1].abs() { (0, 1) } else { (1, 0) };
        let (steps, length) = (d[minor].abs(), d[major].abs());
        if steps <= 1 {
            continue;
        }
        // `longer` of the ramps are a cell longer than the rest. They go
        // first or last: whichever makes the ramps bend the way the outline
        // bends at this edge's ends. Between two notches that is into the
        // region (to the left); anywhere else it is outward.
        let (short, longer) = (length / steps, length % steps);
        let inward = bend[i] < 0 && bend[(i + 1) % m] < 0;
        let chain = |longer_first: bool| -> Vec<Corner> {
            let mut at = a.at;
            (0..steps - 1)
                .map(|k| {
                    let long = if longer_first { k < longer } else { k >= steps - longer };
                    at[major] += (d[major].signum() * (short + long as i64)) as i32;
                    at[minor] += d[minor].signum() as i32;
                    Corner { at, from: a.from, to: b.to }
                })
                .collect()
        };
        let first = chain(true);
        let left = cross(d, sub(first[0].at, a.at)) > 0;
        out.extend(if longer == 0 || left == inward { first } else { chain(false) });
    }
    out
}

/// Step 4: the loops as pieces again. `None` if two ramps want one cell or
/// a row's crossings do not pair up.
fn fill(loops: &[Vec<Point>]) -> Option<Vec<Piece>> {
    let edges: Vec<(Point, Point)> = loops
        .iter()
        .flat_map(|ring| (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()])))
        .collect();
    let mut pieces = Vec::new();
    let mut taken: HashSet<Point> = HashSet::new();
    for &(a, b) in &edges {
        let d = sub(b, a);
        if d[0] == 0 || d[1] == 0 {
            continue;
        }
        // A sloped edge is a wedge or a ramp: its box, and the box's
        // corners on the region's side of it, the left.
        let low = [a[0].min(b[0]), a[1].min(b[1])];
        let ext = [(d[0].abs()) as i32, (d[1].abs()) as i32];
        let corners = (0..4u8)
            .filter(|c| {
                let p = [low[0] + (c & 1) as i32 * ext[0], low[1] + (c >> 1) as i32 * ext[1]];
                cross(d, sub(p, a)) >= 0
            })
            .fold(0, |bits, c| bits | 1 << c);
        for x in 0..ext[0] {
            for y in 0..ext[1] {
                if !taken.insert([low[0] + x, low[1] + y]) {
                    return None;
                }
            }
        }
        pieces.push(Piece { low, ext, corners });
    }
    // Whole cells: along the middle of each row of cells, the region is
    // between its first and second crossing of the outline, its third and
    // fourth, and so on.
    let rows = edges.iter().flat_map(|(a, b)| [a[1], b[1]]);
    let (bottom, top) = (rows.clone().min()?, rows.max()?);
    for y in bottom..top {
        let mut crossings: Vec<f64> = edges
            .iter()
            .filter(|(a, b)| a[1].min(b[1]) <= y && y < a[1].max(b[1]))
            .map(|(a, b)| {
                let share = (y as f64 + 0.5 - a[1] as f64) / (b[1] - a[1]) as f64;
                a[0] as f64 + share * (b[0] - a[0]) as f64
            })
            .collect();
        if crossings.len() % 2 != 0 {
            return None;
        }
        crossings.sort_by(f64::total_cmp);
        for pair in crossings.chunks(2) {
            let (from, to) = ((pair[0] - 0.5).ceil() as i32, (pair[1] - 0.5).floor() as i32);
            for x in from..=to {
                if !taken.contains(&[x, y]) {
                    pieces.push(Piece { low: [x, y], ext: [1, 1], corners: 0xf });
                }
            }
        }
    }
    Some(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(x: i32, y: i32) -> Piece {
        Piece { low: [x, y], ext: [1, 1], corners: 0xf }
    }

    fn sorted(mut pieces: Vec<Piece>) -> Vec<Piece> {
        pieces.sort_by_key(|p| (p.low, p.ext, p.corners));
        pieces
    }

    /// Square corners are the region's own and are left alone, however
    /// small: a staircase of whole cells stays a staircase.
    #[test]
    fn steps_of_whole_cells_are_not_smoothed() {
        let mut stairs = Vec::new();
        for x in 0..12 {
            for y in 0..=x / 3 {
                stairs.push(cell(x, y));
            }
        }
        assert_eq!(sorted(taut(stairs.clone())), sorted(stairs));
    }

    /// A lone wedge with level cells either side is a dent: one corner bends
    /// against its neighbours. It becomes part of a ramp.
    #[test]
    fn a_wedge_between_level_runs_becomes_a_ramp() {
        // A slab two cells thick and 12 long. On top of it, cells 0 to 3
        // are whole, cell 4 is a wedge falling to the right, and the rest
        // is bare.
        let mut pieces: Vec<Piece> = (0..12).flat_map(|x| [cell(x, 0), cell(x, 1)]).collect();
        pieces.extend((0..4).map(|x| cell(x, 2)));
        pieces.push(Piece { low: [4, 2], ext: [1, 1], corners: 0b0111 });
        let made = taut(pieces.clone());
        let slope: Vec<&Piece> = made.iter().filter(|p| p.corners != 0xf).collect();
        assert_eq!(slope.len(), 1, "{slope:?}");
        assert!(slope[0].ext[0] > 1 && slope[0].ext[1] == 1, "one ramp, a cell high: {slope:?}");
        // The top is level, then one slope, then level: no corner bends
        // back.
        let ring = &outlines(&made).unwrap()[0];
        let n = ring.len();
        let rights = (0..n)
            .filter(|&k| {
                cross(sub(ring[k], ring[(k + n - 1) % n]), sub(ring[(k + 1) % n], ring[k])) < 0
            })
            .count();
        assert_eq!(rights, 0);
    }

    /// An outline that touches itself at a point cannot be walked as loops,
    /// and comes back as it was.
    #[test]
    fn pieces_that_meet_at_a_corner_come_back_unchanged() {
        let pinched = vec![cell(0, 0), cell(1, 1)];
        assert_eq!(taut(pinched.clone()), pinched);
    }
}
