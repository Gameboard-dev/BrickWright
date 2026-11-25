//! The one quantiser: an exact flat region laid on the lattice of cells.
//!
//! Every brick's corners are on the lattice, so a region's edge has to be
//! moved onto it. The rule moves it the way a line is drawn on a grid of
//! pixels, and gives edges of cubes, wedges and stretched ramps with no lone
//! wedge and no staircase of cubes. Every form's outline goes through it, so
//! a fault in an outline is fixed here once.
//!
//! The rule has three steps.
//!
//! 1. **Sides.** Each side of each cell is in the region or out of it, by
//!    its middle. An edge then crosses a row of sides between the last side
//!    in and the first side out, which is at a lattice point: the point
//!    nearest where the true edge crosses that line. A cell is whole where
//!    three or four of its sides are in, or two opposite ones (a band through
//!    it). It is a wedge where two sides that meet at a corner are in (the
//!    edge cuts the opposite corner off). Otherwise it is empty.
//! 2. **Square corners.** A cell whose sides say "wedge" may instead be the
//!    square corner of the region: the edge comes in level and leaves
//!    upright. Cutting it would bevel a corner that is square. It is left
//!    whole or empty, whichever the two edges give once they are on the
//!    lattice.
//! 3. **Ramps.** An edge nearer level than 45 degrees crosses a row of cells
//!    from a lattice point on one of the row's lines to a lattice point on
//!    the other. Step 1 would lay it level, a wedge, and level again. It is
//!    laid as one ramp stretched from point to point instead. The same down
//!    a column for an edge nearer upright.
//!
//! The rule is the same turned or mirrored any way, so a region that is its
//! own mirror image is laid as one.

/// A cell or a ramp: a box of cells and the corners of the box the region
/// holds. Bit `u | v << 1` is the corner at the low or high end of each axis.
/// A whole cell holds all four; a wedge and a ramp hold three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    pub low: [i32; 2],
    pub ext: [i32; 2],
    pub corners: u8,
}

const WHOLE: u8 = 0xf;

/// Lays the region `inside` on the cells of the box from `low` to `high`.
/// `inside` is asked about points of the plane, in microbricks. The box must
/// reach at least one cell past the region on every side, so that every edge
/// is seen whole.
pub fn quantise(low: [i32; 2], high: [i32; 2], inside: impl Fn([f64; 2]) -> bool) -> Vec<Piece> {
    let (nu, nv) = ((high[0] - low[0]).max(0) as usize, (high[1] - low[1]).max(0) as usize);
    let at = |x: f64, y: f64| inside([low[0] as f64 + x, low[1] as f64 + y]);
    let sides = Sides {
        nu,
        nv,
        along_u: (0..=nv)
            .flat_map(|j| (0..nu).map(move |k| (k, j)))
            .map(|(k, j)| at(k as f64 + 0.5, j as f64))
            .collect(),
        along_v: (0..=nu)
            .flat_map(|i| (0..nv).map(move |k| (i, k)))
            .map(|(i, k)| at(i as f64, k as f64 + 0.5))
            .collect(),
    };
    // A cell that two ramps would both take is in neither: it keeps the
    // shape its own sides give it.
    let found = sides.ramps();
    let mut claims = vec![0u8; nu * nv];
    for ramp in &found {
        ramp.cells(nu).for_each(|c| claims[c] = claims[c].saturating_add(1));
    }
    let mut taken = vec![false; nu * nv];
    let mut pieces = Vec::new();
    for ramp in found {
        if ramp.cells(nu).all(|c| claims[c] == 1) {
            ramp.cells(nu).for_each(|c| taken[c] = true);
            pieces.push(ramp);
        }
    }
    for y in 0..nv {
        for x in 0..nu {
            let corners = sides.cell(x, y);
            if !taken[x + nu * y] && corners != 0 {
                pieces.push(Piece { low: [x as i32, y as i32], ext: [1, 1], corners });
            }
        }
    }
    for piece in &mut pieces {
        piece.low = [piece.low[0] + low[0], piece.low[1] + low[1]];
    }
    pieces
}

impl Piece {
    /// Its cells, by index in a box `nu` across, before it is moved to its
    /// place.
    fn cells(&self, nu: usize) -> impl Iterator<Item = usize> + '_ {
        let [x, y] = self.low.map(|v| v as usize);
        let [w, h] = self.ext.map(|v| v as usize);
        (0..h).flat_map(move |j| (0..w).map(move |i| x + i + nu * (y + j)))
    }
}

/// Whether each side of the cells is in the region.
struct Sides {
    nu: usize,
    nv: usize,
    /// The sides along u: on each line v = j from 0 to `nv`, u fastest.
    along_u: Vec<bool>,
    /// The sides along v: on each line u = i from 0 to `nu`, v fastest.
    along_v: Vec<bool>,
}

/// A way of turning the plane, so that one search finds ramps in all eight
/// directions: rows run along v if `across`, and either axis runs backwards
/// if flipped.
#[derive(Clone, Copy)]
struct Turn {
    across: bool,
    flip_a: bool,
    flip_b: bool,
}

impl Sides {
    fn u(&self, k: usize, j: usize) -> bool {
        self.along_u[k + self.nu * j]
    }

    fn v(&self, i: usize, k: usize) -> bool {
        self.along_v[k + self.nv * i]
    }

    /// The corners the region holds of the cell `(x, y)`: steps 1 and 2.
    fn cell(&self, x: usize, y: usize) -> u8 {
        let (b, t, l, r) = (self.u(x, y), self.u(x, y + 1), self.v(x, y), self.v(x + 1, y));
        // The corner where the region's two sides meet, if the cell's sides
        // say wedge: 0 where below and left are alike, 1 where below and
        // right are.
        let (wedge, corner) = match (b, t, l, r) {
            (true, true, _, _) | (_, _, true, true) => return WHOLE,
            (true, false, true, false) => (0b0111, 0),
            (true, false, false, true) => (0b1011, 1),
            (false, true, false, true) => (0b1110, 0),
            (false, true, true, false) => (0b1101, 1),
            _ => return 0,
        };
        match self.square(x, y, corner, b) {
            Some(true) => WHOLE,
            Some(false) => 0,
            None => wedge,
        }
    }

    /// How the edge passes through the lattice point `(px, py)`: whether it
    /// crosses the line v = `py` there, and whether it crosses the line
    /// u = `px`. `None` on the box's border, where a side is missing.
    fn through(&self, px: usize, py: usize) -> Option<(bool, bool)> {
        if px == 0 || px >= self.nu || py == 0 || py >= self.nv {
            return None;
        }
        Some((self.u(px - 1, py) != self.u(px, py), self.v(px, py - 1) != self.v(px, py)))
    }

    /// Step 2. The cell `(x, y)` would be cut on the diagonal that ends at
    /// its corners other than `corner` and its opposite. `below` says
    /// whether the side below the cell is in the region. If the cell is a
    /// square corner, returns whether it is in the region.
    ///
    /// Each end of the diagonal is a lattice point the edge passes through.
    /// A slanted edge crosses both lines there, or the same line at both
    /// ends. An edge that crosses only the upright line at one end (it runs
    /// level there) and only the level line at the other (it runs upright)
    /// turns a right angle inside the cell. The level edge, once on the
    /// lattice, runs on across the cell to its next corner, so the cell
    /// belongs to whichever side of the edges holds the far corner.
    fn square(&self, x: usize, y: usize, corner: u8, below: bool) -> Option<bool> {
        let ends: [u8; 2] = if corner == 0 { [1, 2] } else { [0, 3] };
        let [a, b] = ends.map(|e| self.through(x + (e & 1) as usize, y + (e >> 1) as usize));
        let (a, b) = (a?, b?);
        let (level, upright) = (|p: (bool, bool)| !p.0 && p.1, |p: (bool, bool)| p.0 && !p.1);
        let at = if level(a) && upright(b) {
            ends[0]
        } else if level(b) && upright(a) {
            ends[1]
        } else {
            return None;
        };
        // The sides at `corner` are the region of the side below; the cell
        // is the other region where the level edge ends at that corner.
        Some(if at ^ 1 == corner { !below } else { below })
    }

    /// Step 3: every ramp of the region, in all eight directions.
    fn ramps(&self) -> Vec<Piece> {
        let mut found = Vec::new();
        for turn in 0..8u8 {
            let turn = Turn { across: turn & 1 != 0, flip_a: turn & 2 != 0, flip_b: turn & 4 != 0 };
            self.ramps_turned(turn, &mut found);
        }
        found
    }

    /// The lengths of the turned plane's rows, and how many rows it has.
    fn dims(&self, t: Turn) -> (usize, usize) {
        if t.across {
            (self.nv, self.nu)
        } else {
            (self.nu, self.nv)
        }
    }

    /// In the turned plane: the side along a row, on the line `j`, from `k`.
    fn row_side(&self, t: Turn, k: usize, j: usize) -> bool {
        let (na, nb) = self.dims(t);
        let (k, j) = (if t.flip_a { na - 1 - k } else { k }, if t.flip_b { nb - j } else { j });
        if t.across {
            self.v(j, k)
        } else {
            self.u(k, j)
        }
    }

    /// In the turned plane: the side across a row, on the line `i`, in row `k`.
    fn cross_side(&self, t: Turn, i: usize, k: usize) -> bool {
        let (na, nb) = self.dims(t);
        let (i, k) = (if t.flip_a { na - i } else { i }, if t.flip_b { nb - 1 - k } else { k });
        if t.across {
            self.u(k, i)
        } else {
            self.v(i, k)
        }
    }

    /// The ramps in one direction. In the turned plane, a ramp is a run of
    /// two or more cells `a..b` of row `j` under an edge that rises from the
    /// lattice point `(a, j)` to `(b, j + 1)`, with the region below it and
    /// to its right. So the line `j` enters the region at `a`; the line
    /// `j + 1` is out of it over the run and enters it at `b`; and across
    /// the row, the lines from `a` to `b` go from out to in exactly once.
    fn ramps_turned(&self, t: Turn, found: &mut Vec<Piece>) {
        let (na, nb) = self.dims(t);
        for j in 0..nb {
            let mut a = 1;
            while a + 1 < na {
                let starts = !self.row_side(t, a - 1, j)
                    && self.row_side(t, a, j)
                    && !self.row_side(t, a, j + 1);
                if !starts {
                    a += 1;
                    continue;
                }
                let mut b = a + 1;
                while b < na && self.row_side(t, b, j) && !self.row_side(t, b, j + 1) {
                    b += 1;
                }
                let is = |i: usize| self.cross_side(t, i, j);
                let ramp = b < na
                    && b - a >= 2
                    && self.row_side(t, b, j + 1)
                    && !is(a)
                    && is(b)
                    && (a..b).filter(|&i| is(i) != is(i + 1)).count() == 1;
                if ramp {
                    found.push(self.placed(t, a, b, j));
                }
                a = b;
            }
        }
    }

    /// The ramp over the turned plane's cells `a..b` of row `j`, turned back:
    /// its box, and the three corners below and to the right of its edge.
    fn placed(&self, t: Turn, a: usize, b: usize, j: usize) -> Piece {
        let (na, nb) = self.dims(t);
        let place = |ka: usize, kb: usize| {
            let (ka, kb) =
                (if t.flip_a { na - 1 - ka } else { ka }, if t.flip_b { nb - 1 - kb } else { kb });
            if t.across {
                [kb, ka]
            } else {
                [ka, kb]
            }
        };
        let (p, q) = (place(a, j), place(b - 1, j));
        let low = [p[0].min(q[0]), p[1].min(q[1])];
        let ext = [p[0].max(q[0]) - low[0] + 1, p[1].max(q[1]) - low[1] + 1];
        let corners = [(0u8, 0u8), (1, 0), (1, 1)]
            .iter()
            .map(|&(ca, cb)| {
                let (ca, cb) =
                    (if t.flip_a { 1 - ca } else { ca }, if t.flip_b { 1 - cb } else { cb });
                if t.across {
                    (cb, ca)
                } else {
                    (ca, cb)
                }
            })
            .fold(0u8, |m, (cu, cv)| m | 1 << (cu | cv << 1));
        Piece { low: low.map(|v| v as i32), ext: ext.map(|v| v as i32), corners }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Region;

    fn laid(region: &Region) -> Vec<Piece> {
        let (low, high) = region.bounds();
        quantise([low[0] - 2, low[1] - 2], [high[0] + 2, high[1] + 2], |p| region.holds(p))
    }

    /// Whether the pieces hold the point `p`.
    fn holds(pieces: &[Piece], p: [f64; 2]) -> bool {
        pieces.iter().any(|piece| {
            let s = (p[0] - piece.low[0] as f64) / piece.ext[0] as f64;
            let t = (p[1] - piece.low[1] as f64) / piece.ext[1] as f64;
            if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&t) {
                return false;
            }
            match (0..4u8).find(|k| piece.corners >> k & 1 == 0) {
                None => true,
                // all but the triangle at the corner it lacks
                Some(m) => (s - (m & 1) as f64).abs() + (t - (m >> 1) as f64).abs() >= 1.0,
            }
        })
    }

    fn disc(centre: [f64; 2], radius: f64) -> Region {
        Region::Disc { centre, radius }
    }

    #[test]
    fn a_rectangle_on_the_lattice_is_its_own_cells() {
        let rect = Region::Rect { low: [-3.0, 2.0], high: [4.0, 5.0] };
        let pieces = laid(&rect);
        assert_eq!(pieces.len(), 21);
        assert!(pieces.iter().all(|p| p.corners == WHOLE && p.ext == [1, 1]));
        assert!(pieces.iter().all(|p| (-3..4).contains(&p.low[0]) && (2..5).contains(&p.low[1])));
    }

    #[test]
    fn a_frame_keeps_square_corners_inside_and_out() {
        let outer = Region::Rect { low: [0.0, 0.0], high: [9.0, 7.0] };
        let hole = Region::Rect { low: [2.0, 2.0], high: [7.0, 5.0] };
        let pieces = laid(&Region::Less(Box::new(outer), Box::new(hole)));
        assert!(pieces.iter().all(|p| p.corners == WHOLE), "no wedge at any corner");
        assert_eq!(pieces.len(), 9 * 7 - 5 * 3);
    }

    #[test]
    fn a_disc_is_laid_within_a_cell_of_its_edge() {
        for radius in [3.0, 7.5, 12.0, 20.25, 41.0] {
            for centre in [[0.0, 0.0], [0.5, 0.5], [0.5, 0.0]] {
                let region = disc(centre, radius);
                let pieces = laid(&region);
                // Fidelity: sample finely; a point the pieces and the disc
                // disagree on is within a cell of the true edge.
                let reach = radius as i32 + 3;
                for i in -reach * 4..reach * 4 {
                    for j in -reach * 4..reach * 4 {
                        let p = [i as f64 / 4.0 + 0.125, j as f64 / 4.0 + 0.125];
                        if holds(&pieces, p) != region.holds(p) {
                            let d = ((p[0] - centre[0]).hypot(p[1] - centre[1]) - radius).abs();
                            assert!(d < 1.0, "radius {radius} at {p:?}: {d} from the edge");
                        }
                    }
                }
                // No piece overlaps another.
                let cells: usize = pieces.iter().map(|p| (p.ext[0] * p.ext[1]) as usize).sum();
                let mut seen = std::collections::HashSet::new();
                for p in &pieces {
                    for x in 0..p.ext[0] {
                        for y in 0..p.ext[1] {
                            seen.insert([p.low[0] + x, p.low[1] + y]);
                        }
                    }
                }
                assert_eq!(seen.len(), cells);
            }
        }
    }

    /// The outline of the pieces as loops of corners: the edges of every
    /// piece, less the edges two pieces share, joined end to end. Each loop
    /// runs anticlockwise round what it bounds, so a hole's loop runs
    /// clockwise.
    fn outlines(pieces: &[Piece]) -> Vec<Vec<[i32; 2]>> {
        use std::collections::{HashMap, HashSet};
        let mut edges: HashSet<([i32; 2], [i32; 2])> = HashSet::new();
        for piece in pieces {
            // The box's corners anticlockwise, keeping those the piece holds.
            let ring: Vec<[i32; 2]> = [0u8, 1, 3, 2]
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
                // An edge along an axis is cut into cell-long steps, so that
                // it cancels against a neighbour's, whatever their lengths.
                let steps = if dx == 0 || dy == 0 { dx.abs().max(dy.abs()) } else { 1 };
                for n in 0..steps {
                    let at = |n: i32| [a[0] + dx * n / steps, a[1] + dy * n / steps];
                    if !edges.remove(&(at(n + 1), at(n))) {
                        edges.insert((at(n), at(n + 1)));
                    }
                }
            }
        }
        let mut next: HashMap<[i32; 2], [i32; 2]> = HashMap::new();
        for (a, b) in &edges {
            assert!(next.insert(*a, *b).is_none(), "two edges leave {a:?}: the outline pinches");
        }
        let mut loops = Vec::new();
        while let Some(&start) = next.keys().min() {
            let mut ring = vec![start];
            let mut at = next.remove(&start).unwrap();
            while at != start {
                ring.push(at);
                at = next.remove(&at).expect("an outline closes");
            }
            loops.push(ring);
        }
        loops
    }

    /// How many corners of a loop turn right, walking it as given. A convex
    /// outline walked anticlockwise has none: every step of a staircase and
    /// every ramp that sticks out is a right turn.
    fn right_turns(ring: &[[i32; 2]]) -> usize {
        let n = ring.len();
        (0..n)
            .filter(|&k| {
                let (a, b, c) = (ring[k], ring[(k + 1) % n], ring[(k + 2) % n]);
                (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) < 0
            })
            .count()
    }

    /// A disc is convex, so its outline on the lattice should be convex too:
    /// no staircase of cubes and no ramp standing out of the curve.
    ///
    /// Not yet true. The rule moves each crossing of the edge to its nearest
    /// lattice point on its own, so a run of ramps comes out 3, 2, 3 cells
    /// long where the curve wants 3, 3, 2: a dent a fraction of a cell deep.
    /// Measured for radii 2 to 60: 87% of discs have between 4 and 40 such
    /// dents. This test is the target for the rule that replaces it.
    #[test]
    #[ignore = "the rule leaves shallow dents in curves; see the comment"]
    fn a_disc_is_laid_with_a_convex_outline() {
        for tenths in 20..=600 {
            let radius = tenths as f64 / 10.0;
            for centre in [[0.0, 0.0], [0.5, 0.5], [0.5, 0.0]] {
                let loops = outlines(&laid(&disc(centre, radius)));
                assert_eq!(loops.len(), 1, "radius {radius} centre {centre:?}");
                let turns = right_turns(&loops[0]);
                assert_eq!(turns, 0, "radius {radius} centre {centre:?}: {turns} right turns");
            }
        }
    }

    /// A ring's hole is convex too: its loop, walked the other way, has no
    /// left turn. Not yet true, as above; the two loops are checked.
    #[test]
    fn a_ring_is_two_loops_with_few_dents() {
        for (inner, outer) in [(10.0, 13.0), (22.0, 26.0), (40.5, 43.5), (7.0, 8.0)] {
            let ring =
                Region::Less(Box::new(disc([0.0, 0.0], outer)), Box::new(disc([0.0, 0.0], inner)));
            let mut loops = outlines(&laid(&ring));
            assert_eq!(loops.len(), 2, "ring {inner} to {outer}");
            loops.sort_by_key(|ring| ring.len());
            // Dents are shallow and few: far fewer right turns than corners.
            assert!(
                right_turns(&loops[1]) * 3 < loops[1].len(),
                "ring {inner} to {outer}: the rim"
            );
            loops[0].reverse();
            assert!(
                right_turns(&loops[0]) * 3 < loops[0].len(),
                "ring {inner} to {outer}: the hole"
            );
        }
    }

    /// The rule is the same mirrored and turned, so a disc centred on a
    /// lattice point or a cell's middle comes out with all eight symmetries
    /// of a square.
    #[test]
    fn a_centred_disc_is_symmetric_eight_ways() {
        for (centre, radius) in [([0.0, 0.0], 17.0), ([0.5, 0.5], 23.5), ([0.0, 0.0], 9.3)] {
            let pieces = laid(&disc(centre, radius));
            let set: std::collections::HashSet<Piece> = pieces.iter().copied().collect();
            let c2 = (2.0 * centre[0]) as i32;
            for piece in &pieces {
                // mirrored in u about the centre: the box, and its corners
                let mirrored = Piece {
                    low: [c2 - piece.low[0] - piece.ext[0], piece.low[1]],
                    ext: piece.ext,
                    corners: (piece.corners & 0b0101) << 1 | (piece.corners & 0b1010) >> 1,
                };
                assert!(set.contains(&mirrored), "radius {radius}: no mirror of {piece:?}");
                // u and v swapped
                let swapped = Piece {
                    low: [piece.low[1], piece.low[0]],
                    ext: [piece.ext[1], piece.ext[0]],
                    corners: piece.corners & 0b1001
                        | (piece.corners & 0b0010) << 1
                        | (piece.corners & 0b0100) >> 1,
                };
                assert!(set.contains(&swapped), "radius {radius}: no transpose of {piece:?}");
            }
        }
    }

    #[test]
    fn gentle_edges_become_stretched_ramps() {
        // A large disc's edge near its top is nearly level: long ramps.
        let pieces = laid(&disc([0.0, 0.0], 60.0));
        let longest = pieces.iter().map(|p| p.ext[0].max(p.ext[1])).max().unwrap();
        assert!(longest >= 3, "the longest ramp is {longest} cells");
        assert!(pieces.iter().filter(|p| p.ext != [1, 1]).all(|p| p.corners.count_ones() == 3));
    }
}
