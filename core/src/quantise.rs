//! The one quantiser: an exact flat region laid on the lattice of cells.
//!
//! Every brick's corners are on the lattice, so a region's edge has to be
//! moved onto it. The rule moves it the way a line is drawn on a grid of
//! pixels, and gives edges of cubes, wedges and stretched ramps with no lone
//! wedge and no staircase of cubes. Every form's outline goes through it, so
//! a fault in an outline is fixed here once.
//!
//! The rule has four steps.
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
//! 4. **Taut outlines.** The three steps above move each crossing of the
//!    edge on its own, which leaves small dents in a curve. The last step,
//!    in [`crate::taut`], removes them.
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
///
/// `far` says how far a point is from the region's edge, or less: every
/// point nearer than that is in the region or out of it as the point is.
/// It lets the cells far from every edge go unasked, which is nearly all
/// of them in a large form. Nothing may be answered where it is not known.
///
/// With the pieces comes whether the region fits the lattice: whether its
/// outline could be pulled taut (see [`crate::taut`]).
pub fn quantise(
    low: [i32; 2],
    high: [i32; 2],
    inside: impl Fn([f64; 2]) -> bool,
    far: impl Fn([f64; 2]) -> f64,
) -> (Vec<Piece>, bool) {
    crate::taut::taut(laid(low, high, &inside, far), &inside)
}

/// A region laid on the lattice (steps 1 to 3), kept in two parts so that
/// the work after this follows the region's edge and not its area.
#[derive(Default)]
pub(crate) struct Laid {
    /// The cells along the edge: whole cells, wedges and ramps.
    pub pieces: Vec<Piece>,
    /// Where `pieces` meet the cells within: each such side as the edge of
    /// the cell within, walked with that cell on the left. An outline made
    /// of `pieces` and these is the region's outline.
    pub seams: Vec<([i32; 2], [i32; 2])>,
    /// The cells within, whose neighbours are all whole: a piece for each
    /// run of them along a row.
    pub within: Vec<Piece>,
}

impl Laid {
    /// Every piece of the region.
    pub fn all(mut self) -> Vec<Piece> {
        self.pieces.append(&mut self.within);
        self.pieces
    }
}

impl From<Vec<Piece>> for Laid {
    fn from(pieces: Vec<Piece>) -> Laid {
        Laid { pieces, ..Laid::default() }
    }
}

/// Asks `inside` at `count` points a microbrick apart along a line, and
/// adds the answers to `out`. A point `far` from the edge answers for the
/// points after it that are nearer to it than that.
fn sample(
    count: usize,
    point: impl Fn(usize) -> [f64; 2],
    inside: &impl Fn([f64; 2]) -> bool,
    far: &impl Fn([f64; 2]) -> f64,
    out: &mut Vec<bool>,
) {
    let mut k = 0;
    while k < count {
        let p = point(k);
        // A hair less, so that rounding never answers for a point on the edge.
        let alike = ((far(p) - 1e-6).ceil().max(1.0) as usize).min(count - k);
        out.extend(std::iter::repeat_n(inside(p), alike));
        k += alike;
    }
}

/// Steps 1 to 3 with nothing skipped: every piece of the region.
#[cfg(test)]
pub(crate) fn lay(low: [i32; 2], high: [i32; 2], inside: impl Fn([f64; 2]) -> bool) -> Vec<Piece> {
    laid(low, high, &inside, |_| 0.0).all()
}

/// Steps 1 to 3: the region as whole cells, wedges and ramps, each crossing
/// of its edge moved to the nearest lattice point.
fn laid(
    low: [i32; 2],
    high: [i32; 2],
    inside: &impl Fn([f64; 2]) -> bool,
    far: impl Fn([f64; 2]) -> f64,
) -> Laid {
    let (nu, nv) = ((high[0] - low[0]).max(0) as usize, (high[1] - low[1]).max(0) as usize);
    let at = |x: f64, y: f64| [low[0] as f64 + x, low[1] as f64 + y];
    let mut sides =
        Sides { nu, nv, along_u: Vec::with_capacity(nu * (nv + 1)), along_v: Vec::new() };
    sides.along_v.reserve(nv * (nu + 1));
    for j in 0..=nv {
        sample(nu, |k| at(k as f64 + 0.5, j as f64), inside, &far, &mut sides.along_u);
    }
    for i in 0..=nu {
        sample(nv, |k| at(i as f64, k as f64 + 0.5), inside, &far, &mut sides.along_v);
    }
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
    // Each cell's shape. Most cells of a large form are whole or empty, and
    // are known from two or four of their sides without the rules for
    // wedges.
    let mut shapes = vec![0u8; nu * nv];
    for y in 0..nv {
        for x in 0..nu {
            let (below, above) = (sides.u(x, y), sides.u(x, y + 1));
            shapes[x + nu * y] = match (below, above) {
                (true, true) => WHOLE,
                (false, false) if !(sides.v(x, y) && sides.v(x + 1, y)) => 0,
                _ => sides.cell(x, y),
            };
        }
    }
    let whole = |c: usize| !taken[c] && shapes[c] == WHOLE;
    // A cell is within if it and the four cells beside it are whole. The
    // box's outermost cells are outside the region, so never within.
    let mut within = vec![false; nu * nv];
    for y in 1..nv.saturating_sub(1) {
        for c in nu * y + 1..nu * (y + 1) - 1 {
            within[c] = whole(c) && whole(c - 1) && whole(c + 1) && whole(c - nu) && whole(c + nu);
        }
    }
    let (mut seams, mut runs) = (Vec::new(), Vec::<Piece>::new());
    for y in 0..nv {
        for x in 0..nu {
            let c = x + nu * y;
            let low = [x as i32, y as i32];
            if !within[c] {
                if !taken[c] && shapes[c] != 0 {
                    pieces.push(Piece { low, ext: [1, 1], corners: shapes[c] });
                }
                continue;
            }
            // One more cell of the run along this row, or a new run.
            match runs.last_mut().filter(|run| x > 0 && within[c - 1] && run.low[1] == low[1]) {
                Some(run) => run.ext[0] += 1,
                None => runs.push(Piece { low, ext: [1, 1], corners: WHOLE }),
            }
            // Its sides that face cells not within, anticlockwise from
            // the side below.
            let corner = |n: usize| [low[0] + [0, 1, 1, 0][n % 4], low[1] + [0, 0, 1, 1][n % 4]];
            for (side, beside) in [c - nu, c + 1, c + nu, c - 1].into_iter().enumerate() {
                if !within[beside] {
                    seams.push((corner(side), corner(side + 1)));
                }
            }
        }
    }
    let moved = |p: [i32; 2]| [p[0] + low[0], p[1] + low[1]];
    for piece in pieces.iter_mut().chain(&mut runs) {
        piece.low = moved(piece.low);
    }
    let seams = seams.into_iter().map(|(a, b)| (moved(a), moved(b))).collect();
    Laid { pieces, seams, within: runs }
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
        // A circle's edge at 45 degrees can also cross one line at each end
        // of a single cell. A square corner has straight edges: the edge is
        // still level one cell further along from its level end, and still
        // upright one cell further from its upright end. The cell further
        // along is the one away from the other end.
        let (level_end, upright_end) =
            if at == ends[0] { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        let point = |e: u8| (x as i32 + (e & 1) as i32, y as i32 + (e >> 1) as i32);
        let (lx, ly) = point(level_end);
        let (ux, uy) = point(upright_end);
        let further = |x: i32, y: i32| {
            (x >= 0 && y >= 0).then(|| self.through(x as usize, y as usize)).flatten()
        };
        let still_level = further(lx + (lx - ux).signum(), ly).is_some_and(level);
        let still_upright = further(ux, uy + (uy - ly).signum()).is_some_and(upright);
        if !(still_level && still_upright) {
            return None;
        }
        // The sides at `corner` are the region of the side below; the cell
        // is the other region where the level edge ends at that corner.
        Some(if at ^ 1 == corner { !below } else { below })
    }

    /// Step 3: every ramp of the region, in all eight directions.
    fn ramps(&self) -> Vec<Piece> {
        let mut found = Vec::new();
        if self.nu == 0 || self.nv == 0 {
            return found;
        }
        // Where the sides along each line change: a ramp begins only
        // there, so the search walks the region's edge and not its area.
        let changes = |sides: &[bool], length: usize| -> Vec<Vec<u32>> {
            let of = |line: &[bool]| -> Vec<u32> {
                (1..length).filter(|&k| line[k - 1] != line[k]).map(|k| k as u32).collect()
            };
            sides.chunks(length).map(of).collect()
        };
        let changes = [changes(&self.along_u, self.nu), changes(&self.along_v, self.nv)];
        for turn in 0..8u8 {
            let turn = Turn { across: turn & 1 != 0, flip_a: turn & 2 != 0, flip_b: turn & 4 != 0 };
            self.ramps_turned(turn, &changes[turn.across as usize], &mut found);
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
    ///
    /// `changes` is, for each line along the rows before turning, the
    /// places where its sides change.
    fn ramps_turned(&self, t: Turn, changes: &[Vec<u32>], found: &mut Vec<Piece>) {
        let (na, nb) = self.dims(t);
        for j in 0..nb {
            let line = &changes[if t.flip_b { nb - j } else { j }];
            // The first place a ramp may begin: after the last one found.
            let mut next = 1;
            for n in 0..line.len() {
                // The changes in the order the turned row is walked, each
                // as its place in the turned row.
                let a = match t.flip_a {
                    true => na - line[line.len() - 1 - n] as usize,
                    false => line[n] as usize,
                };
                let starts = a >= next
                    && a + 1 < na
                    && self.row_side(t, a, j)
                    && !self.row_side(t, a, j + 1);
                if !starts {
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
                next = b;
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

/// The region a list of pieces fills, whatever pieces it is cut into: for
/// each cell any piece fills some of, which of the cell's four corners are
/// in the region or on its edge. Two lists that fill the same region give
/// the same answer.
#[cfg(test)]
pub(crate) fn shape_of(pieces: &[Piece]) -> std::collections::BTreeMap<[i32; 2], u8> {
    let mut cells = std::collections::BTreeMap::new();
    for piece in pieces {
        let [wide, high] = piece.ext;
        // How far a point of the box is inside the piece, positive inside:
        // a wedge is the box less the half nearest its missing corner.
        let missing = (0..4u8).find(|c| piece.corners >> c & 1 == 0);
        let inside = |x: i32, y: i32| match missing {
            None => 1,
            Some(c) => {
                let (u, v) = ((c & 1) as i32 * wide, (c >> 1) as i32 * high);
                (x - u).abs() * high + (y - v).abs() * wide - wide * high
            }
        };
        for x in 0..wide {
            for y in 0..high {
                let corner = |c: u8| inside(x + (c & 1) as i32, y + (c >> 1) as i32);
                if (0..4).any(|c| corner(c) > 0) {
                    let bits = (0..4).filter(|&c| corner(c) >= 0).fold(0, |bits, c| bits | 1 << c);
                    let old = cells.insert([piece.low[0] + x, piece.low[1] + y], bits);
                    assert!(old.is_none(), "two pieces fill one cell");
                }
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Region;

    fn laid(region: &Region) -> Vec<Piece> {
        let (low, high) = region.bounds();
        quantise(
            [low[0] - 2, low[1] - 2],
            [high[0] + 2, high[1] + 2],
            |p| region.holds(p),
            |p| region.far(p),
        )
        .0
    }

    /// Skipping the cells far from the edge changes nothing: the same
    /// pieces come out as when every cell is asked about.
    #[test]
    fn skipping_far_cells_changes_no_piece() {
        let disc = |radius: f64| Region::Disc { centre: [0.5, 0.0], radius };
        let oval = Region::Oval { centre: [0.0, 0.5], radii: [41.5, 17.0] };
        let ring = Region::Less(Box::new(disc(60.0)), Box::new(disc(57.0)));
        let frame = Region::Less(
            Box::new(Region::Rect { low: [-30.0, -9.0], high: [31.0, 20.0] }),
            Box::new(oval.clone()),
        );
        let folded =
            Region::Across { region: Box::new(ring.clone()), axis: 0, twice: 7, both: true };
        for region in [disc(3.0), disc(90.5), oval, ring, frame, folded] {
            let (low, high) = region.bounds();
            let (low, high) = ([low[0] - 2, low[1] - 2], [high[0] + 2, high[1] + 2]);
            let slow = quantise(low, high, |p| region.holds(p), |_| 0.0);
            let fast = quantise(low, high, |p| region.holds(p), |p| region.far(p));
            assert_eq!(fast, slow, "{region:?}");
        }
    }

    #[test]
    #[ignore = "a measurement, not a check: run with --ignored --nocapture"]
    fn how_long_large_circles_take() {
        for (radius, thickness) in
            [(1000.0, 200.0), (2000.0, 4.0), (2000.0, 400.0), (2000.0, 2000.0)]
        {
            let disc = |radius: f64| Box::new(Region::Disc { centre: [0.0, 0.0], radius });
            let region = Region::Less(disc(radius), disc(radius - thickness));
            let begun = std::time::Instant::now();
            let pieces = laid(&region);
            eprintln!(
                "radius {radius} thickness {thickness}: {} pieces in {:?}",
                pieces.len(),
                begun.elapsed()
            );
        }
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
        // One piece: the rectangle itself.
        assert_eq!(laid(&rect), [Piece { low: [-3, 2], ext: [7, 3], corners: WHOLE }]);
    }

    /// A rectangle whose edges are half a cell off the lattice is laid as a
    /// rectangle, its corners square: no corner is cut to a wedge.
    #[test]
    fn a_rectangle_off_the_lattice_keeps_square_corners() {
        let rect = Region::Rect { low: [0.5, 0.5], high: [9.5, 6.5] };
        let pieces = laid(&rect);
        assert!(pieces.iter().all(|p| p.corners == WHOLE), "a corner was cut");
        let loops = outlines(&pieces);
        assert_eq!((loops.len(), loops[0].len()), (1, 4), "one loop of four corners");
    }

    #[test]
    fn a_frame_keeps_square_corners_inside_and_out() {
        let outer = Region::Rect { low: [0.0, 0.0], high: [9.0, 7.0] };
        let hole = Region::Rect { low: [2.0, 2.0], high: [7.0, 5.0] };
        let pieces = laid(&Region::Less(Box::new(outer), Box::new(hole)));
        assert!(pieces.iter().all(|p| p.corners == WHOLE), "no wedge at any corner");
        assert_eq!(shape_of(&pieces).len(), 9 * 7 - 5 * 3);
        assert_eq!(pieces.len(), 4, "its four sides, each one piece");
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

    fn outlines(pieces: &[Piece]) -> Vec<Vec<[i32; 2]>> {
        crate::taut::outlines(pieces).expect("the outline does not touch itself")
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

    /// A disc is convex, so its outline on the lattice must be convex too:
    /// no staircase of cubes, no lone wedge and no ramp standing out of the
    /// curve.
    #[test]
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
    /// right turn. So are a large ring's two loops, where the curve between
    /// two corners is nearly straight.
    #[test]
    fn a_ring_is_two_convex_loops() {
        let rings = [
            (10.0, 13.0),
            (22.0, 26.0),
            (40.5, 43.5),
            (7.0, 8.0),
            (57.0, 64.0),
            (80.0, 100.0),
            (150.0, 250.0),
            (300.0, 500.0),
            (700.0, 1000.0),
            (1500.0, 2000.0),
        ];
        for (inner, outer) in rings {
            let ring =
                Region::Less(Box::new(disc([0.0, 0.0], outer)), Box::new(disc([0.0, 0.0], inner)));
            let mut loops = outlines(&laid(&ring));
            assert_eq!(loops.len(), 2, "ring {inner} to {outer}");
            loops.sort_by_key(|ring| ring.len());
            let (rim, hole) = if signed_area(&loops[0]) > 0 { (0, 1) } else { (1, 0) };
            assert_eq!(right_turns(&loops[rim]), 0, "ring {inner} to {outer}: the rim");
            loops[hole].reverse();
            assert_eq!(right_turns(&loops[hole]), 0, "ring {inner} to {outer}: the hole");
        }
    }

    /// Twice the area a loop encloses: positive walked anticlockwise.
    fn signed_area(ring: &[[i32; 2]]) -> i64 {
        (0..ring.len())
            .map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                a[0] as i64 * b[1] as i64 - a[1] as i64 * b[0] as i64
            })
            .sum()
    }

    /// The rule is the same mirrored and turned, so a disc centred on a
    /// lattice point or a cell's middle comes out with all eight symmetries
    /// of a square.
    #[test]
    fn a_centred_disc_is_symmetric_eight_ways() {
        for (centre, radius) in [([0.0, 0.0], 17.0), ([0.5, 0.5], 23.5), ([0.0, 0.0], 9.3)] {
            let shape = shape_of(&laid(&disc(centre, radius)));
            let c2 = (2.0 * centre[0]) as i32;
            for (cell, bits) in &shape {
                // mirrored in u about the centre: the cell, and its corners
                let mirrored = (bits & 0b0101) << 1 | (bits & 0b1010) >> 1;
                let found = shape.get(&[c2 - cell[0] - 1, cell[1]]);
                assert_eq!(found, Some(&mirrored), "radius {radius}: no mirror of {cell:?}");
                // u and v swapped
                let swapped = bits & 0b1001 | (bits & 0b0010) << 1 | (bits & 0b0100) >> 1;
                let found = shape.get(&[cell[1], cell[0]]);
                assert_eq!(found, Some(&swapped), "radius {radius}: no transpose of {cell:?}");
            }
        }
    }

    #[test]
    fn gentle_edges_become_stretched_ramps() {
        // A large disc's edge near its top is nearly level: long ramps.
        let pieces = laid(&disc([0.0, 0.0], 60.0));
        let sloped = pieces.iter().filter(|p| p.corners != WHOLE);
        let longest = sloped.map(|p| p.ext[0].max(p.ext[1])).max().unwrap();
        assert!(longest >= 3, "the longest ramp is {longest} cells");
    }

    /// How far the outline of the pieces is from a true edge, at its
    /// corners and along its edges: the furthest, in cells. `off` gives a
    /// point's distance from the true edge.
    fn furthest(pieces: &[Piece], off: impl Fn(f64, f64) -> f64) -> f64 {
        let mut worst = 0.0f64;
        for ring in outlines(pieces) {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                for step in 0..8 {
                    let t = step as f64 / 8.0;
                    let x = a[0] as f64 + (b[0] - a[0]) as f64 * t;
                    let y = a[1] as f64 + (b[1] - a[1]) as f64 * t;
                    worst = worst.max(off(x, y));
                }
            }
        }
        worst
    }

    /// A straight edge is laid straight, whatever its slope, and in as few
    /// wedges as its slope allows.
    #[test]
    fn a_straight_edge_of_any_slope_is_laid_straight() {
        // A roof: up to `rise` at the middle, down to the ground `half`
        // either side.
        let roof = |half: f64, rise: f64| Region::Under {
            curve: vec![[-half, 0.0], [0.0, rise], [half, 0.0]],
        };
        let off = |rise: f64, slope: f64| {
            move |x: f64, y: f64| {
                if y > 0.0 {
                    (y - rise + slope * x.abs()).abs() / slope.hypot(1.0)
                } else {
                    0.0
                }
            }
        };
        // 30 up over 20 along is 3 over 2. The lattice has a point on the
        // edge every 2 cells, and the stretches between are one wedge.
        let pieces = laid(&roof(20.0, 30.0));
        assert!(furthest(&pieces, off(30.0, 1.5)) <= 0.5);
        let sloped: Vec<&Piece> = pieces.iter().filter(|p| p.corners != WHOLE).collect();
        let longest = sloped.iter().map(|p| p.ext[1]).max().unwrap();
        assert!(
            sloped.len() <= 8 && longest >= 24,
            "{} wedges, the longest {longest} high",
            sloped.len()
        );
        // 29 up over 20 along has no lattice point between its ends.
        assert!(furthest(&laid(&roof(20.0, 29.0)), off(29.0, 1.45)) <= 0.5);
        // The same edges on a band too thin to hold a deep wedge.
        let band = Region::Less(Box::new(roof(24.0, 34.8)), Box::new(roof(20.0, 29.0)));
        let pieces = laid(&band);
        let (inner, outer) = (off(29.0, 1.45), off(34.8, 1.45));
        let worst = furthest(&pieces, |x, y| inner(x, y).min(outer(x, y)));
        assert!(worst < 1.0, "{worst} from the edges");
    }

    /// Joining wedges and laying rectangles change which pieces a region
    /// is made of, never the region: a ring is its cells, as many as its
    /// area, in far fewer pieces than cells.
    #[test]
    fn fewer_pieces_fill_the_same_region() {
        for (inner, outer) in [(20.0, 24.0), (57.0, 64.0), (0.0, 30.0)] {
            let ring =
                Region::Less(Box::new(disc([0.0, 0.0], outer)), Box::new(disc([0.0, 0.0], inner)));
            let pieces = laid(&ring);
            let shape = shape_of(&pieces);
            // Every cell well inside the ring is whole, and every cell
            // well outside it is not there.
            for x in -70..70 {
                for y in -70..70 {
                    let far = (x as f64 + 0.5).hypot(y as f64 + 0.5);
                    let found = shape.get(&[x, y]);
                    if far > inner + 1.5 && far < outer - 1.5 {
                        assert_eq!(found, Some(&0xf), "ring {inner} to {outer}: {x}, {y}");
                    }
                    if far < inner - 1.5 || far > outer + 1.5 {
                        assert_eq!(found, None, "ring {inner} to {outer}: {x}, {y}");
                    }
                }
            }
            assert!(
                pieces.len() * 6 < shape.len(),
                "{} pieces for {} cells",
                pieces.len(),
                shape.len()
            );
            // The largest rectangle is a large one.
            let largest =
                pieces.iter().filter(|p| p.corners == WHOLE).map(|p| p.ext[0] * p.ext[1]).max();
            assert!(largest.unwrap() as f64 >= (outer - inner) * (outer - inner), "{largest:?}");
        }
    }
}
