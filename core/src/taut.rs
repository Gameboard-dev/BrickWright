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
//! 2. A corner that bends the other way from the corners either side of
//!    it, or a short run of such corners, is removed, and the corners
//!    either side joined by a straight edge, provided every corner the new
//!    edge passes over stays less than one cell from it. A right angle
//!    between two edges along the axes is a square corner of the region
//!    and is never removed. This repeats until no corner qualifies.
//! 3. A new edge that rises more than one cell over more than one cell is
//!    cut into ramps that each rise one cell, where the region's own edge
//!    bows as the ramps would. The longer ramps go at the end that keeps
//!    the outline bending one way, which follows a curve more nearly than
//!    the straight edge does. The true edge is measured for it. Where it
//!    bows less than half as far as the ramps would, as along a straight
//!    side and all round a large circle, the edge is left whole. Two
//!    edges left out of order of slope, as at the foot of a curve that
//!    meets the ground at a slant, then change places.
//! 4. Wedges are joined. Equal ramps that lie end to end on one line are
//!    one larger wedge with the same sloped side: three ramps 2 by 1 are
//!    one wedge 6 by 3. They are joined wherever the region is all of the
//!    larger wedge, so the outline does not move and a wedge never reaches
//!    through a thin band. An edge left whole in step 3 is laid the same
//!    way, as wedges of its own slope. Where the region is too thin to
//!    hold those, the edge is made of the two nearest gentler slopes, one
//!    after the other, bowed the way the outline bends there, and edges
//!    that leaves out of order of slope change places.
//! 5. The loops are filled again: the wedges, and the whole cells between
//!    them as rectangles, the largest first. Where the region is its own
//!    mirror image, the rectangles are laid out as their own mirror image.
//!
//! Every choice is made from the outline's own geometry, never from the
//! direction it is walked in, so a region that is its own mirror image
//! still comes out as one. Where the taut loops cannot be filled cleanly (a
//! band or a slot so thin that two ramps want one cell), they are filled
//! with less done to them. Where the loops cannot be traced (an outline
//! that touches itself), the pieces are returned as they came.

use crate::quantise::{Laid, Piece};
use std::collections::{BTreeMap, HashMap, HashSet};

type Point = [i32; 2];

/// The true region the pieces were laid from: whether a point is in it.
type Inside<'a> = &'a dyn Fn([f64; 2]) -> bool;

/// The pieces with their outlines pulled taut, or as they were where that
/// cannot be done cleanly. `inside` is the true region, which is asked
/// where a long edge might be a curve or might be straight.
pub(crate) fn taut(laid: impl Into<Laid>, inside: Inside) -> Vec<Piece> {
    let laid = laid.into();
    let Some(traced) = outlines_of(&laid.pieces, &laid.seams) else { return laid.all() };
    let smoothed: Vec<Vec<Point>> = traced.iter().map(|ring| smooth(ring, inside)).collect();
    // Where the taut outlines cannot be filled, as where two edges of a
    // narrow slot each want a long wedge through the same cells, the
    // outlines are filled with less done to them: first with their
    // wedges left unjoined, then as they were traced. Each still gives
    // large rectangles, where the pieces as they came are single cells.
    let tried = [joined(&smoothed), Some(smoothed), joined(&traced), Some(traced)];
    let filled = tried.into_iter().flatten().find_map(|loops| fill(&loops));
    filled.unwrap_or_else(|| laid.all())
}

/// The pieces of a region whose outline is already on the lattice: loops
/// of lattice points, the region on the left of each. Nothing is moved.
/// Each sloped edge is wedges of its own slope, and the rest rectangles.
/// `None` if the loops cannot be filled (see [`fill`]).
pub fn exact(loops: &[Vec<Point>]) -> Option<Vec<Piece>> {
    fill(&joined(loops)?)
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
#[cfg(test)]
pub(crate) fn outlines(pieces: &[Piece]) -> Option<Vec<Vec<Point>>> {
    outlines_of(pieces, &[])
}

/// The same, of pieces that are the rim of a larger region: `seams` are
/// the edges of what lies within the rim (see [`Laid`]), which cancel the
/// rim's inner edges and leave the region's own outline.
fn outlines_of(pieces: &[Piece], seams: &[(Point, Point)]) -> Option<Vec<Vec<Point>>> {
    let mut edges: HashSet<(Point, Point)> = seams.iter().copied().collect();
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

/// How far to either side of an edge the region's own edge is looked for,
/// in cells: further than laying moves anything, and how many times that
/// stretch is halved to find it, which is to a thousandth of a cell.
const REACH: f64 = 2.0;
const HALVINGS: usize = 12;

/// How many times steps 2 and 3 are repeated at most. Cutting an edge into
/// ramps can leave a dent where it meets the next edge, which another pass
/// removes; discs up to 60 microbricks in radius settle in four.
const PASSES: usize = 8;

/// Steps 2 and 3 for one loop, repeated until nothing changes. Every pass
/// measures against the original loop, so the outline never moves more than
/// a cell from it however many passes run.
fn smooth(ring: &[Point], inside: Inside) -> Vec<Point> {
    let mut corners: Vec<Corner> =
        ring.iter().enumerate().map(|(k, &at)| Corner { at, from: k, to: k }).collect();
    for _ in 0..PASSES {
        let before = corners.clone();
        corners = in_ramps(&without_dents(ring, corners), inside);
        if corners == before {
            break;
        }
    }
    let mut ring = corners.iter().map(|c| c.at).collect();
    in_order(&mut ring);
    ring
}

/// Which way a loop bends at each corner: 1 for a left turn, a corner that
/// sticks out of the region; -1 for a right turn, a notch into it.
fn bends(corners: &[Corner]) -> Vec<i64> {
    bends_of(&corners.iter().map(|c| c.at).collect::<Vec<_>>())
}

/// Step 2: dents are removed, until none qualifies. A dent is a run of
/// corners that bend one way between corners that bend the other, which
/// can all go: the edge that joins the corners either side of the run
/// keeps every corner it passes over less than one cell from it. Most
/// dents are one corner. Near the diagonal of a large circle they are two
/// or three, where laying moved one crossing out and the next in.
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
        let at = |i: usize| corners[i % m].at;
        // A corner that turns more than an eighth of a turn is a corner of
        // the region, as where a curve leaves the ground, and no part of
        // a dent: it ends a run as a corner that bends the other way does.
        let sharp = |i: usize| {
            let (u, v) = (sub(at(i), at(i + m - 1)), sub(at(i + 1), at(i)));
            cross(u, v).abs() > u[0] * v[0] + u[1] * v[1]
        };
        let breaks =
            |i: usize, next: usize| bend[next % m] != bend[i % m] || sharp(i) || sharp(next);
        // Each run of corners that bend one way: where it begins, and how
        // many corners long it is. A loop that bends one way all round
        // has none.
        let begins = |i: &usize| breaks(*i + m - 1, *i);
        let long = |i: usize| (1..m).find(|n| breaks(i + n - 1, i + n)).unwrap_or(m);
        let runs = (0..m).filter(begins).map(|i| (i, long(i)));
        let removable = |&(i, long): &(usize, usize)| {
            let (before, after) = ((i + m - 1) % m, (i + long) % m);
            // A right angle between two edges along the axes is a square
            // corner of the region, and stays.
            let along_axis = |d: [i64; 2]| d[0] == 0 || d[1] == 0;
            let square = long == 1
                && along_axis(sub(at(i), at(before)))
                && along_axis(sub(at(after), at(i)));
            // Every corner of a longer run must lie beside the edge that
            // replaces it, and less than a cell from it: a run that goes
            // round a corner of the region is no dent.
            let d = sub(at(after), at(before));
            let length2 = d[0] * d[0] + d[1] * d[1];
            let beside = |k: usize| {
                let to = sub(at(i + k), at(before));
                let (along, off) = (d[0] * to[0] + d[1] * to[1], cross(d, to));
                (0..=length2).contains(&along) && off * off < length2
            };
            // A dent has a corner that bends the other way at one end at
            // least: between two corners of the region is a chamfer.
            let dented = bend[before] != bend[i] || bend[after] != bend[i];
            m - long >= 3
                && dented
                && !sharp(i)
                && !square
                && (long == 1 || (0..long).all(beside))
                && within_a_cell(ring, corners[before], corners[after])
        };
        // The smallest dents go first: those whose removal changes the
        // region's area least. Taking them in order of size, and not all
        // the notches before all the corners that stick out, keeps a thin
        // band from growing thicker or thinner. Where a notch and a corner
        // beside it are the same size, the notch goes. Two dents of one
        // kind are never neighbours, so removing several at once is well
        // defined.
        let area = |&(i, long): &(usize, usize)| {
            // Twice the area between the run and the edge that replaces it.
            let around = (0..long + 2).map(|k| at(i + m - 1 + k));
            let next = (0..long + 2).map(|k| at(i + m - 1 + (k + 1) % (long + 2)));
            around
                .zip(next)
                .map(|(p, q)| cross(p.map(i64::from), q.map(i64::from)))
                .sum::<i64>()
                .abs()
        };
        let dents: Vec<(usize, usize)> = runs.filter(removable).collect();
        let least = dents.iter().map(area).min();
        let smallest: Vec<(usize, usize)> =
            dents.into_iter().filter(|dent| Some(area(dent)) == least).collect();
        let notches: Vec<(usize, usize)> =
            smallest.iter().copied().filter(|dent| bend[dent.0] < 0).collect();
        let drop = if notches.is_empty() { smallest } else { notches };
        if drop.is_empty() {
            return corners;
        }
        let dropped = |k: usize| drop.iter().any(|&(i, long)| (k + m - i) % m < long);
        corners = (0..m).filter(|&k| !dropped(k)).map(|k| corners[k]).collect();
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
fn in_ramps(corners: &[Corner], inside: Inside) -> Vec<Corner> {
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
        let ramps = if longer == 0 || left == inward { first } else { chain(false) };
        // Placed so, the ramps bow the edge, as a curve bows. They are
        // right only where the region's own edge bows as far: on a large
        // circle the curve between two corners is nearly straight, and
        // ramps that each rise one cell would run steep and shallow by
        // turns about it. So the true edge is measured, at the edge's two
        // ends and beside the ramps' furthest point, as its distance to
        // the left of the straight edge. What it bows by is how far the
        // middle is from where the two ends say a straight edge would be,
        // which leaves out however far laying moved the ends themselves.
        // If it bows less than half as far as the ramps would, or the
        // other way, this is a straight edge, or near enough: it is left
        // whole here, and laid as wedges of its own slope in step 4.
        let length2 = d[0] * d[0] + d[1] * d[1];
        let length = (length2 as f64).sqrt();
        let off = |c: &Corner| cross(d, sub(c.at, a.at));
        let furthest = ramps.iter().max_by_key(|c| off(c).abs()).expect("more than one ramp");
        let (start, along) = (a.at.map(f64::from), d.map(|c| c as f64));
        // The way to the edge's left is `d` turned a quarter turn.
        let left = [-along[1] / length, along[0] / length];
        let beside =
            |share: f64, by: f64| [0, 1].map(|k| start[k] + along[k] * share + left[k] * by);
        // Where the region's edge is, to the left of a point of the
        // straight edge: found by halving between a point that is in the
        // region and one that is out. `None` where the points [`REACH`]
        // to either side are not so, at a corner or in a thin band.
        let edge = |share: f64| {
            let (mut out, mut within) = (-REACH, REACH);
            if inside(beside(share, out)) || !inside(beside(share, within)) {
                return None;
            }
            for _ in 0..HALVINGS {
                let middle = (out + within) / 2.0;
                match inside(beside(share, middle)) {
                    true => within = middle,
                    false => out = middle,
                }
            }
            Some((out + within) / 2.0)
        };
        let share = (along[0] * (furthest.at[0] as f64 - start[0])
            + along[1] * (furthest.at[1] as f64 - start[1]))
            / length2 as f64;
        let ramped = off(furthest) as f64 / length;
        let bows = match (edge(0.0), edge(share), edge(1.0)) {
            (Some(from), Some(middle), Some(to)) => {
                let bowed = middle - (from + (to - from) * share);
                bowed * ramped > 0.0 && bowed.abs() >= ramped.abs() / 2.0
            }
            // Where the edge cannot be measured, the region is asked at one
            // point: halfway from the ramps' furthest point back to the
            // straight edge. Ramps to the left of the edge cut into the
            // region, which is on the left; ramps to the right add to it.
            _ => inside(beside(share, ramped / 2.0)) == (ramped < 0.0),
        };
        if bows {
            out.extend(ramps);
        }
    }
    out
}

/// Where the loops' edges cross the middle of each row of cells, in order
/// along the row. The region is between a row's first and second crossing,
/// its third and fourth, and so on.
struct Rows {
    bottom: i32,
    crossings: Vec<Vec<f64>>,
}

impl Rows {
    /// `None` if a row's crossings do not pair up.
    fn of(loops: &[Vec<Point>]) -> Option<Rows> {
        let edges = || {
            loops.iter().flat_map(|ring| {
                (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()]))
            })
        };
        let ends = edges().flat_map(|(a, b)| [a[1], b[1]]);
        let (bottom, top) = (ends.clone().min()?, ends.max()?);
        let mut crossings = vec![Vec::new(); (top - bottom) as usize];
        for (a, b) in edges() {
            for y in a[1].min(b[1])..a[1].max(b[1]) {
                let share = (y as f64 + 0.5 - a[1] as f64) / (b[1] - a[1]) as f64;
                crossings[(y - bottom) as usize].push(a[0] as f64 + share * (b[0] - a[0]) as f64);
            }
        }
        for row in &mut crossings {
            if row.len() % 2 != 0 {
                return None;
            }
            row.sort_by(f64::total_cmp);
        }
        Some(Rows { bottom, crossings })
    }

    /// Whether a cell's middle is in the region.
    fn holds(&self, cell: Point) -> bool {
        let row = usize::try_from(cell[1] - self.bottom).ok().and_then(|y| self.crossings.get(y));
        row.is_some_and(|row| row.partition_point(|x| *x < cell[0] as f64 + 0.5) % 2 == 1)
    }

    /// Whether a wedge with its sloped side from `a` along `d`, and the
    /// region on that side's left, is the region and nothing else within
    /// its box: every cell whose middle is on the left is in the region,
    /// and every one on the right is out of it. A wedge deeper than the
    /// region is thick there fails this, and so does one whose box another
    /// edge runs through.
    fn agrees(&self, a: Point, d: [i64; 2]) -> bool {
        let low = [a[0].min(a[0] + d[0] as i32), a[1].min(a[1] + d[1] as i32)];
        (0..d[0].abs() as i32).all(|x| {
            (0..d[1].abs() as i32).all(|y| {
                let cell = [low[0] + x, low[1] + y];
                // The middle of the cell from `a`, doubled to stay whole.
                let to = [(2 * (cell[0] - a[0]) + 1) as i64, (2 * (cell[1] - a[1]) + 1) as i64];
                let side = cross(d, to);
                side == 0 || self.holds(cell) == (side > 0)
            })
        })
    }
}

/// A straight sloped stretch of a loop: where it starts, one step of its
/// slope, how many steps it is, and which way the loop bends at its ends:
/// -1 if to the right at both, as round a notch or a hole, and 1 if not.
struct Edge {
    a: Point,
    unit: [i64; 2],
    count: i64,
    turn: i64,
}

impl Edge {
    fn of(a: Point, b: Point, turn: i64) -> Edge {
        let d = sub(b, a);
        let count = crate::gcd(d[0], d[1]);
        Edge { a, unit: [d[0] / count, d[1] / count], count, turn }
    }

    /// The point `k` steps along.
    fn at(&self, k: i64) -> Point {
        [self.a[0] + (self.unit[0] * k) as i32, self.a[1] + (self.unit[1] * k) as i32]
    }

    /// Whether a step is one cell thick: a ramp, which fits wherever the
    /// region is.
    fn thin(&self) -> bool {
        self.unit[0].abs() == 1 || self.unit[1].abs() == 1
    }

    /// The cells of the steps from step `k`, each step's box on its own.
    fn cells(&self, k: i64, steps: i64) -> impl Iterator<Item = Point> + '_ {
        (k..k + steps).flat_map(|k| cells(self.at(k), self.at(k + 1)))
    }

    /// Whether `steps` steps from step `k` can be one wedge of edge `id`:
    /// no longer than the game's longest brick, in no cell another edge
    /// has, and all region (see [`Rows::agrees`]).
    fn fits(
        &self,
        id: usize,
        rows: &Rows,
        owner: &HashMap<Point, usize>,
        k: i64,
        steps: i64,
    ) -> bool {
        let (from, to) = (self.at(k), self.at(k + steps));
        let most = crate::merge::LONGEST as i64;
        sub(to, from).iter().all(|side| side.abs() <= most)
            && cells(from, to).all(|cell| owner.get(&cell).is_none_or(|other| *other == id))
            && rows.agrees(from, sub(to, from))
    }

    /// The edge as two gentler slopes: the points where they meet and
    /// part. Used where a step is thicker than a cell and the region is
    /// too thin to hold a wedge of it.
    ///
    /// The two slopes are the nearest either side of the edge's own that
    /// are made of smaller numbers: 3 along and 4 up is 2 and 3, then 1
    /// and 1. A step of each together is a step of the edge, so the ends
    /// do not move, and no other lattice point lies between them and the
    /// edge, so nothing nearer the edge can be laid.
    /// https://en.wikipedia.org/wiki/Stern%E2%80%93Brocot_tree
    ///
    /// The steeper or the shallower goes first: whichever bends the way
    /// the loop bends at the edge's ends, as a curve would. A short edge
    /// is all of one and then all of the other. That stands further from
    /// a longer edge, so from where it would be a cell out, each step is
    /// parted on its own.
    fn parted(&self) -> Vec<Point> {
        let [p, q] = self.unit.map(i64::abs);
        // The one `a` under `p` with `a q - b p = 1`.
        let a = (1..p).find(|a| a * q % p == 1).expect("the unit has no common factor");
        let signed =
            |along: i64, up: i64| [along * self.unit[0].signum(), up * self.unit[1].signum()];
        let (one, other) = (signed(a, a * q / p), signed(p - a, q - a * q / p));
        let first = if cross(one, other).signum() == self.turn { one } else { other };
        let together = if self.count * self.count < p * p + q * q { self.count } else { 1 };
        (0..self.count / together)
            .flat_map(|group| {
                let from = self.at(group * together);
                let meet = [0, 1].map(|k| from[k] + (first[k] * together) as i32);
                [from, meet]
            })
            .skip(1)
            .collect()
    }
}

/// The cells of the box between two points.
fn cells(a: Point, b: Point) -> impl Iterator<Item = Point> {
    let (low, high) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
    (low[0]..high[0]).flat_map(move |x| (low[1]..high[1]).map(move |y| [x, y]))
}

/// Step 4: wedges joined. Returns the loops with a point wherever one
/// wedge ends and the next begins, or `None` if the loops enclose no region
/// that rows of cells can be read from.
///
/// An edge is first as many wedges as it has steps, and the cells of those
/// wedges are the edge's own. From there it is made of larger wedges
/// wherever it can be: the whole edge as one if it can be, and if not, as
/// many steps as can be one wedge at each of its ends, and then the same
/// for what is left between them. Steps can be one wedge where the region
/// is all of that wedge and no other edge has any of its cells. So nothing
/// moves, and a wedge never reaches through a thin band into the wedges of
/// its other side.
///
/// A step one cell thick is a ramp, which fits wherever the region is. A
/// thicker step may not fit: in a thin band, the wedges of the band's two
/// sides can want the same cells. Such an edge is made of two gentler
/// slopes instead (see [`Edge::parted`]), and those of gentler ones again
/// if they do not fit either, down to ramps. This is the one place the
/// step moves the outline, by less than a cell.
fn joined(loops: &[Vec<Point>]) -> Option<Vec<Vec<Point>>> {
    let mut loops = loops.to_vec();
    // The corners alone: the points between ramps on one line are what is
    // being decided here.
    loops.iter_mut().for_each(corners_alone);
    let (rows, edges, mut owner) = loop {
        let rows = Rows::of(&loops)?;
        // The sloped edges, each with its loop and the place in it of its
        // end.
        let mut edges: Vec<(Edge, usize, usize)> = Vec::new();
        for (ring, points) in loops.iter().enumerate() {
            let (n, bend) = (points.len(), bends_of(points));
            for (i, &a) in points.iter().enumerate() {
                let b = points[(i + 1) % n];
                if a[0] != b[0] && a[1] != b[1] {
                    let turn = if bend[i] < 0 && bend[(i + 1) % n] < 0 { -1 } else { 1 };
                    edges.push((Edge::of(a, b, turn), ring, i + 1));
                }
            }
        }
        // Which edge has each cell, with every step a wedge of its own.
        // A cell two edges want is neither's, so that both sides of a
        // band are treated alike.
        let mut owner: HashMap<Point, usize> = HashMap::new();
        for (id, (edge, ..)) in edges.iter().enumerate() {
            for cell in edge.cells(0, edge.count) {
                owner.entry(cell).and_modify(|other| *other = usize::MAX).or_insert(id);
            }
        }
        let too_thick = |(id, (edge, ..)): &(usize, &(Edge, usize, usize))| {
            !edge.thin() && !(0..edge.count).all(|k| edge.fits(*id, &rows, &owner, k, 1))
        };
        let thick: Vec<usize> =
            edges.iter().enumerate().filter(too_thick).map(|(id, _)| id).collect();
        if thick.is_empty() {
            break (rows, edges, owner);
        }
        // A wedge waits while a thicker one that does not fit either wants
        // one of its cells or meets it at a corner: with that one parted
        // and out of the way, it may fit, and which way it should bow may
        // have changed. So the thickest such wedge at each cell and at
        // each corner is kept. Parting only the thickest of all each time
        // round comes to the same, in many more rounds.
        let size = |id: &usize| (edges[*id].0.unit[0] * edges[*id].0.unit[1]).abs();
        let (mut in_cell, mut at_corner) = (HashMap::new(), HashMap::new());
        for id in &thick {
            let edge = &edges[*id].0;
            let keep = |most: &mut i64| *most = size(id).max(*most);
            edge.cells(0, edge.count).for_each(|cell| keep(in_cell.entry(cell).or_default()));
            [0, edge.count].iter().for_each(|k| keep(at_corner.entry(edge.at(*k)).or_default()));
        }
        let waits = |id: &usize| {
            let edge = &edges[*id].0;
            edge.cells(0, edge.count).any(|cell| in_cell[&cell] > size(id))
                || [0, edge.count].iter().any(|k| at_corner[&edge.at(*k)] > size(id))
        };
        // The last edges first, so that the places of the earlier ones
        // stay good as points go in.
        for id in thick.into_iter().rev().filter(|id| !waits(id)) {
            let (edge, ring, at) = &edges[id];
            loops[*ring].splice(at..at, edge.parted());
        }
        loops.iter_mut().for_each(in_order);
    };
    let mut cuts: Vec<Vec<Point>> = Vec::with_capacity(edges.len());
    for (id, (edge, ..)) in edges.iter().enumerate() {
        let fits = |owner: &HashMap<Point, usize>, k: i64, steps: i64| {
            edge.fits(id, &rows, owner, k, steps)
        };
        // From both ends at once, so that an edge is cut the same way
        // whichever way it is walked, and a shape that is its own mirror
        // image is cut as one. The steps from `low` to `high` are still
        // to be laid.
        let mut ends = Vec::new();
        let (mut low, mut high) = (0, edge.count);
        while low < high {
            let left = high - low;
            if left == 1 || fits(&owner, low, left) {
                owner.extend(cells(edge.at(low), edge.at(high)).map(|cell| (cell, id)));
                break;
            }
            // As many steps as can be one wedge at each end.
            let both = |n: &i64| fits(&owner, low, *n) && fits(&owner, high - n, *n);
            let steps = (2..=left / 2).rev().find(both).unwrap_or(1);
            for from in [low, high - steps] {
                owner.extend(cells(edge.at(from), edge.at(from + steps)).map(|cell| (cell, id)));
            }
            (low, high) = (low + steps, high - steps);
            ends.extend([low, high]);
        }
        ends.sort_unstable();
        ends.dedup();
        let between = ends.into_iter().map(|k| edge.at(k)).collect();
        cuts.push(between);
    }
    for ((_, ring, at), between) in edges.iter().zip(cuts).rev() {
        loops[*ring].splice(at..at, between);
    }
    Some(loops)
}

/// Leaves out the points of a loop that are along straight stretches.
fn corners_alone(ring: &mut Vec<Point>) {
    let bend = bends_of(ring);
    *ring = (0..ring.len()).filter(|&i| bend[i] != 0).map(|i| ring[i]).collect();
}

/// Puts the edges of a loop in order of slope where two are out of order:
/// a gentle edge before a steeper one, on a side that grows gentler.
/// Parting leaves such pairs, one edge from each of two parted edges, and
/// so does laying at the foot of a curve that meets the ground at a slant.
/// It shows as one corner that bends against the corners either side of
/// it. Its two edges change places, which moves the corner across the
/// line between its neighbours and nothing else. Only edges that head the
/// same way are changed, and only where the corner moves less than a cell.
///
/// At a foot there is no corner on one side to go by: the corner where
/// the curve leaves the ground is a corner of the region, and bends as it
/// must. So the corners just above a foot are looked at once each, before
/// the rest, the second above it and then the first (see [`FEET`]): one
/// is out of order if it bends against the two corners after it, which
/// bend alike.
///
/// Each pass after those moves an edge one place, so as many passes as
/// the loop has corners put any loop in order.
fn in_order(ring: &mut Vec<Point>) {
    for pass in 0..FEET.len() + ring.len() {
        corners_alone(ring);
        let (n, bend) = (ring.len(), bends_of(ring));
        // Whether a corner's two edges can change places: they head the
        // same way, and the corner would move less than a cell.
        let near = |i: usize| {
            let (u, v) = (sub(ring[i], ring[(i + n - 1) % n]), sub(ring[(i + 1) % n], ring[i]));
            let whole = [u[0] + v[0], u[1] + v[1]];
            let same_way = (0..2).all(|k| u[k].signum() == v[k].signum() && u[k] != 0);
            let across = 2 * cross(u, v);
            n > 3 && same_way && across * across < whole[0] * whole[0] + whole[1] * whole[1]
        };
        // Whether a corner bends against the two corners one way round the
        // loop from it, and the other way is the `above`th corner from an
        // edge along an axis, past only corners that bend as it does:
        // `step` is 1 for onward and `n - 1` for back.
        let at_a_foot = |i: usize, step: usize, above: usize| {
            let at = |k: usize| (i + k * step) % n;
            let d = sub(ring[at(n - above)], ring[at(n - above - 1)]);
            (d[0] == 0 || d[1] == 0)
                && (1..above).all(|k| bend[at(n - k)] == bend[i])
                && [1, 2].iter().all(|k| bend[at(*k)] == -bend[i])
        };
        let between = |i: usize| bend[(i + n - 1) % n] == -bend[i] && bend[(i + 1) % n] == -bend[i];
        let out_of_order = |i: &usize| match FEET.get(pass) {
            Some(&above) => {
                n > above + 3
                    && near(*i)
                    && [1, n - 1].iter().any(|step| at_a_foot(*i, *step, above))
            }
            None => near(*i) && between(*i),
        };
        let swaps: Vec<usize> = (0..n).filter(out_of_order).collect();
        if swaps.is_empty() && pass >= FEET.len() {
            return;
        }
        // No two such corners are neighbours, so each has its neighbours
        // as they were.
        for i in swaps {
            let (before, after) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
            ring[i] = [0, 1].map(|k| before[k] + after[k] - ring[i][k]);
        }
    }
}

/// Which corner above a foot each of [`in_order`]'s first passes looks at.
const FEET: [usize; 2] = [2, 1];

/// Which way a loop of points bends at each: 1 left, -1 right, 0 for a
/// point along a straight stretch.
fn bends_of(points: &[Point]) -> Vec<i64> {
    let m = points.len();
    (0..m)
        .map(|i| {
            let (a, b, c) = (points[(i + m - 1) % m], points[i], points[(i + 1) % m]);
            cross(sub(b, a), sub(c, b)).signum()
        })
        .collect()
}

/// Step 5: the loops as pieces again. `None` if two wedges want one cell or
/// a row's crossings do not pair up.
fn fill(loops: &[Vec<Point>]) -> Option<Vec<Piece>> {
    let edges = loops
        .iter()
        .flat_map(|ring| (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()])));
    let mut pieces = Vec::new();
    let mut taken: HashSet<Point> = HashSet::new();
    for (a, b) in edges {
        let d = sub(b, a);
        if d[0] == 0 || d[1] == 0 {
            continue;
        }
        // A sloped edge is a wedge: its box, and the box's corners on the
        // region's side of it, the left.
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
    Rows::of(loops)?.rectangles(&taken, &mut pieces);
    Some(pieces)
}

/// A box of cells: from its low corner to before its high one.
type Cells = ([i32; 2], [i32; 2]);

/// Cells that are whole cells of the region still to be covered, as a
/// grid `size[0]` wide and `size[1]` high.
struct Whole {
    size: [i32; 2],
    free: Vec<bool>,
}

impl Whole {
    fn at(&self, x: i32, y: i32) -> bool {
        self.free[(y * self.size[0] + x) as usize]
    }

    fn clear(&mut self, (low, high): Cells) {
        for y in low[1]..high[1] {
            self.free[(y * self.size[0] + low[0]) as usize..(y * self.size[0] + high[0]) as usize]
                .fill(false);
        }
    }

    /// Whether the grid is the same with every cell moved by `to`.
    fn same(&self, to: impl Fn(i32, i32) -> (i32, i32)) -> bool {
        (0..self.size[1]).all(|y| {
            (0..self.size[0]).all(|x| {
                let (u, v) = to(x, y);
                self.at(x, y) == self.at(u, v)
            })
        })
    }

    /// The grid as rectangles: the largest that fits first, then the
    /// largest that fits in what is left, and so on.
    ///
    /// After a rectangle is taken, what is left of the box it was found in
    /// is four boxes: above it, below it, and to its left and right. Each
    /// is searched on its own. Searching all that is left as one, each
    /// time, would find the same rectangles nearly always, and take as many
    /// times longer as there are rectangles.
    fn rectangles(&self) -> Vec<Cells> {
        // Each row's cells as runs, from a cell to before another. The
        // search walks these and never the empty cells between, so a thin
        // ring costs its own cells and not its box's.
        let runs: Vec<Vec<(i32, i32)>> = (0..self.size[1])
            .map(|y| {
                let mut found = Vec::new();
                let mut start = None;
                for x in 0..=self.size[0] {
                    match (start, x < self.size[0] && self.at(x, y)) {
                        (None, true) => start = Some(x),
                        (Some(from), false) => {
                            found.push((from, x));
                            start = None;
                        }
                        _ => {}
                    }
                }
                found
            })
            .collect();
        let columns = self.size[0] as usize;
        let mut search =
            Search { runs: &runs, heights: vec![0; columns], fresh: vec![0; columns], round: 0 };
        // No brick is longer than the game's longest, so the search starts
        // in boxes no larger than that.
        let most = crate::merge::LONGEST as usize;
        let size = self.size;
        let mut boxes: Vec<Cells> = (0..size[0])
            .step_by(most)
            .flat_map(|x| (0..size[1]).step_by(most).map(move |y| (x, y)))
            .map(|(x, y)| {
                ([x, y], [(x + most as i32).min(size[0]), (y + most as i32).min(size[1])])
            })
            .collect();
        let mut found = Vec::new();
        while let Some((low, high)) = boxes.pop() {
            let Some((from, to)) = search.largest((low, high)) else { continue };
            found.push((from, to));
            boxes.extend([
                ([low[0], to[1]], high),
                (low, [high[0], from[1]]),
                ([low[0], from[1]], [from[0], to[1]]),
                ([to[0], from[1]], [high[0], to[1]]),
            ]);
        }
        // Two rectangles found in different boxes may stand side by side
        // and match, and are then one: first those one above another, then
        // those one beside another.
        for axis in [1, 0] {
            let across = 1 - axis;
            found.sort_unstable_by_key(|(low, top)| (low[across], top[across], low[axis]));
            let mut fused: Vec<Cells> = Vec::with_capacity(found.len());
            for (low, top) in found {
                match fused.last_mut() {
                    Some(last)
                        if (last.0[across], last.1[across], last.1[axis])
                            == (low[across], top[across], low[axis])
                            && top[axis] - last.0[axis] <= most as i32 =>
                    {
                        last.1[axis] = top[axis]
                    }
                    _ => fused.push((low, top)),
                }
            }
            found = fused;
        }
        found
    }

    /// The grid as rectangles, laid out with the grid's own symmetry: a
    /// grid that is its own mirror image left to right, top to bottom, or
    /// across its diagonal has rectangles that are too.
    ///
    /// The rectangles are found on the part of the grid that the rest is
    /// mirror images of: a half, a quarter, or an eighth. They are then
    /// mirrored, and a rectangle that touches the line it is mirrored in
    /// is one with its image.
    fn laid(mut self) -> Vec<Cells> {
        let [wide, high] = self.size;
        // A rectangle and its image may be one brick only if that brick is
        // no longer than the game's longest.
        let fits = wide.max(high) <= crate::merge::LONGEST as i32;
        let across = fits && self.same(|x, y| (wide - 1 - x, y));
        let upright = fits && self.same(|x, y| (x, high - 1 - y));
        let diagonal = across && upright && wide == high && self.same(|x, y| (y, x));
        // The part worked on: from the middle rightward and upward. With
        // an odd number of cells the middle column or row is in it.
        let from = [if across { wide / 2 } else { 0 }, if upright { high / 2 } else { 0 }];
        self.clear(([0, 0], [from[0], high]));
        self.clear(([0, 0], [wide, from[1]]));
        let mut found = Vec::new();
        if diagonal {
            // Along the diagonal, squares: the only rectangles that are
            // their own image across it. From the middle outward, each the
            // largest that fits where the last one ended.
            let mut t = from[0];
            while t < wide {
                let grows = |s: i32| {
                    t + s < wide && (t..=t + s).all(|k| self.at(t + s, k) && self.at(k, t + s))
                };
                if self.at(t, t) {
                    let side = (1..).find(|&s| !grows(s)).expect("the grid ends");
                    found.push(([t, t], [t + side, t + side]));
                    self.clear(([t, t], [t + side, t + side]));
                    t += side;
                } else {
                    t += 1;
                }
            }
            // The rest is found below the diagonal and mirrored above it.
            for y in from[1]..high {
                self.clear(([from[0], y], [y.min(wide), y + 1]));
            }
            let below = self.rectangles();
            found.extend(below.iter().map(|&(low, top)| ([low[1], low[0]], [top[1], top[0]])));
            found.extend(below);
        } else {
            found = self.rectangles();
        }
        // Mirrored: a rectangle that starts on the middle line is one with
        // its image; any other has an image of its own.
        for (axis, mirrored) in [(0, across), (1, upright)] {
            if !mirrored {
                continue;
            }
            let size = [wide, high][axis];
            for i in 0..found.len() {
                let (mut low, mut top) = found[i];
                (low[axis], top[axis]) = (size - top[axis], size - low[axis]);
                if found[i].0[axis] == from[axis] {
                    found[i].0[axis] = low[axis];
                } else {
                    found.push((low, top));
                }
            }
        }
        found
    }
}

impl Rows {
    /// The whole cells of the region that no wedge took, as rectangles,
    /// the largest first (see [`Whole`]).
    fn rectangles(&self, taken: &HashSet<Point>, pieces: &mut Vec<Piece>) {
        let across = self.crossings.iter().flatten();
        let left = across.clone().fold(f64::INFINITY, |a, b| a.min(*b)).floor() as i32;
        let right = across.fold(f64::NEG_INFINITY, |a, b| a.max(*b)).ceil() as i32;
        let size = [(right - left).max(0), self.crossings.len() as i32];
        let mut whole = Whole { size, free: vec![false; (size[0] * size[1]) as usize] };
        for (y, row) in self.crossings.iter().enumerate() {
            for pair in row.chunks(2) {
                let (from, to) = ((pair[0] - 0.5).ceil() as i32, (pair[1] - 0.5).floor() as i32);
                for x in from..=to {
                    whole.free[y * size[0] as usize + (x - left) as usize] = true;
                }
            }
        }
        for cell in taken {
            let (x, y) = (cell[0] - left, cell[1] - self.bottom);
            if (0..size[0]).contains(&x) && (0..size[1]).contains(&y) {
                whole.free[(y * size[0] + x) as usize] = false;
            }
        }
        pieces.extend(whole.laid().into_iter().map(|(low, top)| Piece {
            low: [left + low[0], self.bottom + low[1]],
            ext: [top[0] - low[0], top[1] - low[1]],
            corners: 0xf,
        }));
    }
}

/// The search for the largest rectangle of cells in a box.
///
/// Row by row, each column's height is how many cells it has in a row up
/// to this one, and the largest rectangle that ends on this row is found
/// from the heights in one pass along the row's runs.
/// https://en.wikipedia.org/wiki/Largest_empty_rectangle
struct Search<'a> {
    runs: &'a [Vec<(i32, i32)>],
    /// Each column's height, good only if `fresh` says it was set on the
    /// row before: so no column is ever cleared.
    heights: Vec<i32>,
    fresh: Vec<u64>,
    /// A number no earlier search has used for a row.
    round: u64,
}

impl Search<'_> {
    fn largest(&mut self, (low, high): Cells) -> Option<Cells> {
        let mut best: Option<(i64, Cells)> = None;
        // Columns whose rectangles are still open, with heights that rise.
        let mut open: Vec<i32> = Vec::new();
        for y in low[1]..high[1] {
            // This row's number, one more than the row's before.
            let stamp = self.round + (y - low[1]) as u64 + 1;
            for &(from, to) in &self.runs[y as usize] {
                let (from, to) = (from.max(low[0]), to.min(high[0]));
                open.clear();
                for x in from..=to {
                    // Past the run's last cell every open rectangle closes.
                    let height = if x < to {
                        let column = x as usize;
                        let below =
                            if self.fresh[column] == stamp - 1 { self.heights[column] } else { 0 };
                        (self.heights[column], self.fresh[column]) = (below + 1, stamp);
                        below + 1
                    } else {
                        0
                    };
                    let tall = |column: i32| self.heights[column as usize];
                    while let Some(&last) = open.last().filter(|&&last| tall(last) >= height) {
                        open.pop();
                        let start = open.last().map_or(from, |&before| before + 1);
                        let area = tall(last) as i64 * (x - start) as i64;
                        if area > best.map_or(0, |(most, _)| most) {
                            best = Some((area, ([start, y + 1 - tall(last)], [x, y + 1])));
                        }
                    }
                    open.push(x);
                }
            }
        }
        // The next search's rows must not look fresh from this one's.
        self.round += (high[1] - low[1]).max(0) as u64 + 2;
        best.map(|(_, cells)| cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(x: i32, y: i32) -> Piece {
        Piece { low: [x, y], ext: [1, 1], corners: 0xf }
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
        assert_eq!(
            crate::quantise::shape_of(&taut(stairs.clone(), &|_| false)),
            crate::quantise::shape_of(&stairs)
        );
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
        let made = taut(pieces.clone(), &|_| false);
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
        assert_eq!(taut(pinched.clone(), &|_| false), pinched);
    }

    /// Joining wedges moves no edge: a disc and a ring fill the same cells
    /// in the same way joined as they do with every ramp its own piece,
    /// in fewer pieces.
    #[test]
    fn joined_wedges_fill_what_the_ramps_filled() {
        for (inner, outer) in
            [(0.0, 30.0), (26.0, 30.0), (40.5, 43.5), (0.0, 7.3), (117.0, 120.0), (99.0, 101.0)]
        {
            let holds = |p: [f64; 2]| {
                let far = p[0].hypot(p[1]);
                far <= outer && far > inner
            };
            let edge = outer as i32 + 3;
            let pieces = crate::quantise::lay([-edge, -edge], [edge, edge], holds);
            let loops: Vec<Vec<Point>> =
                outlines(&pieces).unwrap().iter().map(|ring| smooth(ring, &holds)).collect();
            let together = fill(&joined(&loops).unwrap());
            let together = together
                .unwrap_or_else(|| panic!("ring {inner} to {outer}: two wedges want one cell"));
            let shape = crate::quantise::shape_of;
            let sloped = |pieces: &[Piece]| pieces.iter().filter(|p| p.corners != 0xf).count();
            // With every ramp its own piece. Where an edge was left whole
            // and is too deep for its band, it cannot be laid so at all.
            if let Some(apart) = fill(&loops) {
                assert!(
                    shape(&apart) == shape(&together),
                    "ring {inner} to {outer}: an edge moved"
                );
                // Never more pieces: an outline whose edges were all left
                // whole has no equal ramps end to end to join.
                assert!(sloped(&together) <= sloped(&apart), "ring {inner} to {outer}");
            }
        }
    }
}
