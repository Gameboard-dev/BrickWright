//! The round tube: a band whose section is rounded, built as outlines
//! stacked one on another and joined by sloped bricks. A torus is a
//! circle's band built so.
//!
//! Across the band the section is an octagon: an upright wall each side,
//! a level top and foot, and a chamfer between that goes one microbrick
//! in for each one up. Seen from above, the band is its outlines: the
//! widest at the wall, and one for each microbrick of the chamfer, each a
//! microbrick further in than the last. So the tube is as round from
//! above as a flat band is, at any size.
//!
//! **The outlines.** An outline is on the lattice and its edges turn one
//! way all along, so it has no bumps: of all such outlines it is the one
//! nearest the oval (see [`Chains`]). Most edges cross one row or one
//! column. Where the oval's slope lies between two such, an edge crosses
//! more: 5 along and 2 down, where 3 and 2 by turns would be a kink at
//! every corner. The next outline in is the same edges moved one
//! microbrick: an edge that runs along x moves along y, and one that runs
//! along y moves along x. Each edge then stays on the lattice and keeps
//! its slope, so every outline is as smooth as the widest.
//!
//! **The bricks.** Between an outline and the next one in, each edge has
//! a flat sloped face from where it is to where it moves to. That face
//! passes through corners of two boxes: the box the edge crosses, where
//! the brick under the face is a corner of the box, and the box the moved
//! edge crosses, where it is the box less a corner. Neighbouring edges'
//! faces meet along the lattice lines between their boxes, so the chamfer
//! is one surface with no steps. All within the top's outline is whole
//! from foot to top, laid as a flat band's bricks are (see
//! [`crate::taut::exact`]).
//!
//! Edges that lie in one line are built together where they can be: so
//! many edges over as many outlines are one sloped face through the
//! corners of a box that many times as large each way, and one brick
//! under it where each alone would need that many squared (see
//! [`Side::runs`]).
//!
//! **Where the two ways of moving meet.** Round a bend, edges that move
//! along y give way to edges that move along x where the outline is at
//! 45 degrees. An edge at 45 degrees moves either way alike, so it can
//! stand between the two. On the outside of a bend the two kinds move
//! towards each other, and the 45 degree stretch between them gets one
//! edge shorter with each outline: so the widest outline is given a
//! stretch as long as the chamfer is deep. On the inside of a bend they
//! move apart, and the stretch gets one edge longer.

use crate::merge::merge;
use crate::quantise::Piece;
use crate::shape::shape;
use crate::solid::{Hole, Solid};
use crate::Brick;

type Point = [i32; 2];

/// How much of a section's lesser size each chamfer takes: what makes an
/// octagon's eight sides alike, `1 - 1 / sqrt(2)`.
/// https://en.wikipedia.org/wiki/Octagon#Regular_octagon
const CHAMFER: f64 = 0.293;

/// A quarter of an oval's outline, on the lattice: from its top, on the y
/// axis, round to its side, on the x axis, as the steps from each corner
/// to the next. First the edges that go further along x than down, then
/// those at 45 degrees, then those that go further down than along. The
/// edges turn one way all along.
#[derive(Clone, Debug, PartialEq)]
struct Quarter {
    /// How high its top is.
    top: i32,
    /// How far along x and how far down each of the first edges goes:
    /// further along than down.
    shallow: Vec<[i32; 2]>,
    /// How many edges at 45 degrees follow them.
    diagonal: i32,
    /// The same for each of the last edges: further down than along.
    steep: Vec<[i32; 2]>,
}

/// How far outside an oval a place is, and less than nothing inside it,
/// in microbricks where the oval is narrowest.
fn off(radii: [i32; 2], x: f64, y: f64) -> f64 {
    let [a, b] = radii.map(f64::from);
    ((x / a).hypot(y / b) - 1.0) * a.min(b)
}

/// The most rows an edge crosses. More would fit a large oval no nearer,
/// and there would be more edges to try.
const RISES: i32 = 16;

/// The outlines from the top of an oval that turn one way: for each
/// lattice point near the oval, the one that reaches it and keeps nearest
/// the oval on the way.
///
/// An outline's edges each go some microbricks along x and cross as many
/// rows or fewer, and each goes less far for its rows than the one before
/// or as far: so the outline has no bump. Rounding the oval row by row
/// cannot do that. Where the oval goes two and a half microbricks a row,
/// it gives 3 then 2 then 3, a kink at every corner, and an edge that
/// goes 5 over two rows is not always allowed. So the best outline is
/// searched for among all that turn one way: by how far its corners and
/// the middles of its edges are from the oval, squared and added up.
///
/// The search takes the edges in turn from the one that goes furthest for
/// its rows, and adds each to the best outlines found so far wherever it
/// betters one. An outline is then built only of edges in that order.
/// https://en.wikipedia.org/wiki/Knapsack_problem#Unbounded_knapsack_problem
struct Chains {
    /// For each row down from the top: the first x near the oval there,
    /// and for each x from it the cost of the best outline to that place
    /// and its last edge, if one reaches it.
    rows: Vec<(i32, Vec<Option<(f64, u32)>>)>,
    /// Every edge of those outlines: how far it goes and how many rows it
    /// crosses, and the edge before it.
    edges: Vec<([i32; 2], u32)>,
}

impl Chains {
    /// The outlines of the oval with these radii down to this row, whose
    /// edges each cross one of `rises` rows.
    fn of(radii: [i32; 2], rises: &[i32], last: i32) -> Chains {
        let [a, b] = radii.map(f64::from);
        // How near the oval a corner is kept. The fewer rows an edge may
        // cross, the fewer slopes there are, and the further a large oval
        // is from the nearest outline that turns one way.
        let near = 1.0 + a.min(b) / 64.0;
        let row = |row: i32| {
            let y = (radii[1] - row) as f64;
            let middle = (a * (1.0 - (y / b).powi(2)).max(0.0).sqrt()).round() as i32;
            let fits = |x: &i32| off(radii, *x as f64, y).abs() <= near;
            let low = (0..=middle).rev().take_while(fits).last().unwrap_or(middle);
            let high = (middle..).take_while(fits).last().unwrap_or(middle);
            match row {
                // An outline starts at the top, on the axis.
                0 => (0, vec![Some((0.0, u32::MAX))]),
                _ => (low, vec![None; (high - low + 1) as usize]),
            }
        };
        let mut rows: Vec<_> = (0..=last).map(row).collect();
        let mut tried: Vec<[i32; 2]> = rises
            .iter()
            .filter(|rise| **rise <= last)
            .flat_map(|&rise| {
                let (low, row) = &rows[rise as usize];
                let most = low + row.len() as i32 - 1;
                let whole = move |far: &i32| crate::gcd(*far as i64, rise as i64) == 1;
                (rise..=most).filter(whole).map(move |far| [far, rise])
            })
            .collect();
        tried.sort_by(|one, other| (other[0] * one[1]).cmp(&(one[0] * other[1])));
        let mut edges = Vec::new();
        for [far, rise] in tried {
            // From the top down, so that an edge is added again to the
            // outlines it has just bettered.
            for done in 0..=last - rise {
                let (above, below) = rows.split_at_mut((done + rise) as usize);
                let ((low, here), (first, there)) = (&above[done as usize], &mut below[0]);
                let y = (radii[1] - done) as f64;
                for (x, state) in (*low..).zip(here) {
                    let Some((cost, before)) = *state else { continue };
                    let at = usize::try_from(x + far - *first).ok();
                    let Some(next) = at.and_then(|at| there.get_mut(at)) else { continue };
                    let (x, far, down) = (x as f64, far as f64, rise as f64);
                    let end = off(radii, x + far, y - down);
                    let middle = off(radii, x + far / 2.0, y - down / 2.0);
                    let cost = cost + down * (end * end + middle * middle);
                    if next.is_none_or(|(best, _)| cost < best) {
                        *next = Some((cost, edges.len() as u32));
                        edges.push(([far as i32, rise], before));
                    }
                }
            }
        }
        Chains { rows, edges }
    }

    /// The cost and the last edge of the best outline to a place.
    fn at(&self, row: i32, x: i32) -> Option<(f64, u32)> {
        let (low, row) = self.rows.get(usize::try_from(row).ok()?)?;
        *row.get(usize::try_from(x - low).ok()?)?
    }

    /// An outline's edges, from its last back to the top.
    fn back(&self, mut last: u32) -> Vec<[i32; 2]> {
        let mut edges = Vec::new();
        while let Some((edge, before)) = self.edges.get(last as usize) {
            edges.push(*edge);
            last = *before;
        }
        edges
    }
}

impl Quarter {
    /// The quarter of the oval with these radii along x and y, with at
    /// least `least` edges at 45 degrees, or `None` if the lattice has no
    /// room for it.
    ///
    /// Of all the outlines whose edges turn one way all along, it is the
    /// one nearest the oval (see [`Chains`]): its first edges are found
    /// from the y axis inward, its last from the x axis inward, and the
    /// 45 degree stretch joins the two. An edge may cross as many rows as
    /// divide `chamfer`, the depth of the chamfer it is to carry, since an
    /// edge is built between as many outlines at once as it crosses rows.
    ///
    /// A circle is the same across its diagonal, so its last edges are
    /// its first, turned over.
    fn of(radii: [i32; 2], least: i32, chamfer: i32) -> Option<Quarter> {
        let [a, b] = radii;
        if a < 1 || b < 1 {
            return None;
        }
        let chamfer = chamfer.max(1);
        let rises: Vec<i32> = (1..=chamfer.min(RISES)).filter(|rise| chamfer % rise == 0).collect();
        // Each run of edges ends about where the oval is at 45 degrees.
        let chains = |[a, b]: [i32; 2]| {
            let turn = (b as f64).powi(2) / (a as f64).hypot(b as f64);
            Chains::of([a, b], &rises, (b - turn as i32 + RISES + 2).min(b))
        };
        let first = chains(radii);
        let turned = (a != b).then(|| chains([b, a]));
        let last = turned.as_ref().unwrap_or(&first);
        // The cost of the best quarter yet, how long its 45 degree
        // stretch is, and the last edge of each of its runs.
        let mut best: Option<(f64, i32, u32, u32)> = None;
        for (rows, (low, row)) in (0..).zip(&first.rows) {
            for (x, state) in (*low..).zip(row) {
                let Some((cost, shallow)) = *state else { continue };
                let from = b - rows;
                let lengths = if a == b { from - x..=from - x } else { 0..=from.min(a - x) };
                for diagonal in lengths.filter(|diagonal| *diagonal >= least) {
                    let (far, y) = (x + diagonal, from - diagonal);
                    let Some((more, steep)) = last.at(a - far, y) else { continue };
                    let middle = off(radii, (x + far) as f64 / 2.0, (from + y) as f64 / 2.0);
                    let cost = cost + more + diagonal as f64 * middle * middle;
                    if best.is_none_or(|(least, ..)| cost < least) {
                        best = Some((cost, diagonal, shallow, steep));
                    }
                }
            }
        }
        let (_, diagonal, shallow, steep) = best?;
        let mut shallow = first.back(shallow);
        shallow.reverse();
        let steep = last.back(steep).into_iter().map(|[far, rise]| [rise, far]).collect();
        Some(Quarter { top: b, shallow, diagonal, steep })
    }

    /// The outline `by` microbricks further out, or further in if that is
    /// less than nothing, as a hole's outline is for the band round it:
    /// its first edges moved along y, its last along x, and as many more
    /// at 45 degrees between. `None` if it has not that many to lose.
    fn grown(&self, by: i32) -> Option<Quarter> {
        let (top, diagonal) = (self.top + by, self.diagonal + by);
        (top > 0 && diagonal >= 0).then(|| Quarter { top, diagonal, ..self.clone() })
    }

    /// Its corners, from the top round to the side.
    fn corners(&self) -> Vec<Point> {
        let diagonal = (0..self.diagonal).map(|_| [1, 1]);
        let (shallow, steep) = (self.shallow.iter().copied(), self.steep.iter().copied());
        let mut at = [0, self.top];
        let mut corners = vec![at];
        for [along, down] in shallow.chain(diagonal).chain(steep) {
            at = [at[0] + along, at[1] - down];
            corners.push(at);
        }
        corners
    }

    /// The whole outline, anticlockwise from its side on the x axis: the
    /// quarter and its three images.
    fn ring(&self) -> Vec<Point> {
        let quarter = self.corners();
        let back = quarter.iter().rev();
        let first = back.clone().copied();
        let second = quarter[1..].iter().map(|[x, y]| [-x, *y]);
        let third = back.skip(1).map(|[x, y]| [-x, -y]);
        let fourth = quarter[1..quarter.len() - 1].iter().map(|[x, y]| [*x, -y]);
        first.chain(second).chain(third).chain(fourth).collect()
    }
}

/// One outline of the band: its outer edge, and its hole's if it has one.
struct Outline {
    outer: Quarter,
    hole: Option<Quarter>,
}

impl Outline {
    /// The outline `by` microbricks into the band from both its edges.
    fn within(&self, by: i32) -> Option<Outline> {
        let hole = match &self.hole {
            Some(hole) => Some(hole.grown(by)?),
            None => None,
        };
        Some(Outline { outer: self.outer.grown(-by)?, hole })
    }

    /// What is within it, as whole pieces of the plane.
    fn pieces(&self) -> Option<Vec<Piece>> {
        let hole = self.hole.iter().map(|hole| hole.ring().into_iter().rev().collect());
        let loops: Vec<Vec<Point>> = std::iter::once(self.outer.ring()).chain(hole).collect();
        crate::taut::exact(&loops)
    }
}

/// One edge of the band, its outer edge or its hole's, in the quarter
/// where x and y are both more than nothing: its outline at the wall and
/// at each microbrick of the chamfer in from there.
///
/// Its edges are in three parts: those that go some way along x and one
/// down, those at 45 degrees, and those that go one along x and some way
/// down. An edge is the same edge in every outline, a microbrick further
/// in each time, but that the 45 degree part loses an edge with each
/// outline of the outer edge, and gains one with each of the hole's.
struct Side {
    /// The corners of each outline, the wall's first.
    corners: Vec<Vec<Point>>,
    /// How far along x and how far down each edge of the first part
    /// goes, and each of the last part.
    steps: [Vec<[i32; 2]>; 2],
    /// How many edges are at 45 degrees at the wall, and how many more
    /// with each outline in: one fewer, or one more.
    diagonal: i32,
    grows: i32,
    /// The corner of an edge's box that is in the band: the low one
    /// under the outer edge, and the high one over the hole's.
    corner: u8,
}

/// Edges of one part of a side that lie in one line, and the outlines
/// they are built between as one: from the outline `from` in from the
/// wall to the one `size` further in, and as many microbricks up. Under
/// the one sloped face between the two are a brick in the box the edges
/// cross at the first outline, and one in the box they cross at the
/// second.
struct Run {
    part: usize,
    edges: std::ops::Range<usize>,
    from: i32,
    size: i32,
    /// Whether the edges are there at the first outline, and at the
    /// second: a 45 degree edge the outer side loses is at the first
    /// alone, and one the hole gains at the second alone.
    under: bool,
    over: bool,
}

impl Side {
    fn of(wall: &Quarter, grows: i32, corner: u8, chamfer: i32) -> Option<Side> {
        let outline = |inset: i32| Some(wall.grown(grows * inset)?.corners());
        Some(Side {
            corners: (0..=chamfer).map(outline).collect::<Option<_>>()?,
            steps: [wall.shallow.clone(), wall.steep.clone()],
            diagonal: wall.diagonal,
            grows,
            corner,
        })
    }

    /// The box one edge crosses in the outline `inset` in from the wall,
    /// as its low corner and its size, if the edge is in that outline.
    fn edge(&self, part: usize, at: usize, inset: i32) -> Option<(Point, Point)> {
        let diagonal = (self.diagonal + self.grows * inset) as usize;
        let first = match part {
            0 if at < self.steps[0].len() => at,
            1 if at < diagonal => self.steps[0].len() + at,
            2 if at < self.steps[1].len() => self.steps[0].len() + diagonal + at,
            _ => return None,
        };
        let corners = self.corners.get(inset as usize)?;
        let (from, to) = (corners[first], corners[first + 1]);
        Some(([from[0], to[1]], [to[0] - from[0], from[1] - to[1]]))
    }

    /// How many outlines an edge is built between at the least: as many
    /// as the rows it crosses, or the columns if it is one of the last
    /// part. Its box at one outline lies clear of its box that many
    /// outlines on.
    fn rise(&self, part: usize, at: usize) -> i32 {
        match part {
            0 => self.steps[0][at][1],
            2 => self.steps[1][at][0],
            _ => 1,
        }
    }

    /// The one box that edges in a line cross together in an outline.
    fn span(&self, run: &Run, inset: i32) -> Option<(Point, Point)> {
        let (first, last) = (run.edges.start, run.edges.end - 1);
        let (a, b) = (self.edge(run.part, first, inset)?, self.edge(run.part, last, inset)?);
        let low = [a.0[0].min(b.0[0]), a.0[1].min(b.0[1])];
        let high = [(a.0[0] + a.1[0]).max(b.0[0] + b.1[0]), (a.0[1] + a.1[1]).max(b.0[1] + b.1[1])];
        Some((low, [high[0] - low[0], high[1] - low[1]]))
    }

    /// How the side's edges are built: as few runs as cover every edge
    /// at every outline of the chamfer.
    ///
    /// Edges in one line can be built together, as many at once as
    /// outlines at once: `n` edges over `n` outlines are one sloped face
    /// through the corners of a box `n` times as large each way, where
    /// each alone would be `n` times `n` small ones. So a line of `n`
    /// edges over a chamfer `c` deep is cut into squares: runs the lesser
    /// of the two each way, as many as fit, ending at the top; then what
    /// is left over of the edges, and of the outlines nearest the wall,
    /// the same way with smaller squares. A run ends at the top or stops
    /// short of it by its own size at least, so that the box its edges
    /// move to is clear of what lies within the top's outline.
    ///
    /// The 45 degree edges are one line. Those the outer side loses on
    /// the way in, the last as many as the chamfer is deep, are one run
    /// with nothing over it, and those the hole gains are one with
    /// nothing under it.
    fn runs(&self, chamfer: i32) -> Vec<Run> {
        let mut runs = Vec::new();
        for (part, steps) in [(0, &self.steps[0]), (2, &self.steps[1])] {
            let mut from = 0;
            for line in steps.chunk_by(|a, b| a == b) {
                let rise = line[0][if part == 0 { 1 } else { 0 }];
                squares(part, from..from + line.len(), rise, 0..chamfer, &mut runs);
                from += line.len();
            }
        }
        let (count, deep) = (self.diagonal as usize, chamfer as usize);
        let whole =
            |edges, under, over| Run { part: 1, edges, from: 0, size: chamfer, under, over };
        if self.grows < 0 {
            let lines = count / deep;
            runs.push(whole(count - deep..count, true, false));
            runs.extend(
                (1..lines)
                    .map(|line| whole(count - (line + 1) * deep..count - line * deep, true, true)),
            );
            squares(1, 0..count - lines * deep, 1, 0..chamfer, &mut runs);
        } else {
            squares(1, 0..count, 1, 0..chamfer, &mut runs);
            runs.push(whole(count..count + deep, false, true));
        }
        runs
    }
}

/// Cuts a line of edges over a stretch of outlines into runs that are
/// square: see [`Side::runs`]. Each edge is built between `rise` outlines
/// at the least, so a run of so many edges is between that many times as
/// many outlines.
fn squares(
    part: usize,
    edges: std::ops::Range<usize>,
    rise: i32,
    outlines: std::ops::Range<i32>,
    runs: &mut Vec<Run>,
) {
    let count = (edges.len() as i32).min(outlines.len() as i32 / rise);
    if count == 0 {
        return;
    }
    let size = count * rise;
    // The outlines left over are those nearest the wall.
    let first = outlines.start + outlines.len() as i32 % size;
    let lines = edges.len() / count as usize;
    for from in (first..outlines.end).step_by(size as usize) {
        for line in 0..lines {
            let begins = edges.start + line * count as usize;
            let edges = begins..begins + count as usize;
            runs.push(Run { part, edges, from, size, under: true, over: true });
        }
    }
    let rest = edges.start + lines * count as usize..edges.end;
    squares(part, rest, rise, first..outlines.end, runs);
    squares(part, edges, rise, outlines.start..first, runs);
}

/// A brick over a box of the plane/// A brick over a box of the plane, from one height to another, with
/// these corners of the box at its foot and these at its top.
pub(super) fn brick(
    low: Point,
    ext: Point,
    heights: [i32; 2],
    foot: u8,
    top: u8,
    colour: [u8; 4],
) -> Brick {
    let mask = foot | top << 4;
    debug_assert!(shape(mask).is_some(), "{mask:#x} is no brick's shape");
    Brick {
        min: [low[0], low[1], heights[0]],
        ext: [ext[0] as u16, ext[1] as u16, (heights[1] - heights[0]) as u16],
        shape: mask,
        material: 0,
        colour,
    }
}

/// Which of a tube's outlines is the oval's own, as a share of the way
/// from the widest, at the wall, to the narrowest, at the top: the others
/// are that one moved, a microbrick an outline.
///
/// An edge moves a whole microbrick where the oval crosses an axis, and
/// where the oval is at 45 degrees the same move is only `1 / sqrt(2)` of
/// one across the edge. So the chamfer reaches less far in at the
/// diagonals than at the axes, by 0.29 of its depth, and only one outline
/// can be fitted to the oval. It is the widest, at the wall, so that a
/// torus fits a circle of its size, and the flat top is wider at the
/// diagonals than at the axes by 0.59 of the chamfer's depth.
const ROUND_AT: f64 = 0.0;

/// How deep the chamfer of a band this thick and this deep is:
/// [`CHAMFER`] of the lesser of the two, and no more than leaves a
/// microbrick of the top and half the depth.
pub(crate) fn chamfer(thick: i32, deep: i32) -> i32 {
    let chamfer = (CHAMFER * thick.min(deep) as f64).round() as i32;
    chamfer.min((thick - 1) / 2).min(deep / 2)
}

/// The solid of an oval band as a round tube: `outer` is how far its
/// outer edge is from the centre along x and along y, and it is `thick`
/// across and `deep`. It lies on the ground about the origin. `None` if
/// the lattice has no room for it, as for a band too thin.
///
/// The hole is as far in from the outer edge along x as along y, so a
/// stretched band is as thick where it crosses each axis. The chamfer is
/// [`CHAMFER`] of the lesser of the band's two sizes, and leaves a
/// microbrick of the top at least.
///
/// The bricks are as few as the faces allow. All within the top's outline
/// is whole from the foot to the top, and is laid once, as a flat band is
/// (see [`crate::taut::exact`]). Outside that, each outline's edges each
/// cross a box of the lattice, and the tube is whole in that box between
/// two heights: one brick. Above that is the brick the sloped face of
/// the next outline out cuts a corner off, and above that the corner
/// brick under this outline's own face; and the same below.
pub(crate) fn ring(
    outer: [i32; 2],
    thick: i32,
    deep: i32,
    holes: &[Hole],
    colour: [u8; 4],
) -> Option<Solid> {
    let chamfer = chamfer(thick, deep);
    if chamfer < 1 {
        return None;
    }
    // The outline that is the oval's own, and the widest from it. The
    // outer edge has a 45 degree stretch to lose going in, and the hole's
    // one to lose coming back out to the wall.
    let own = (ROUND_AT * chamfer as f64).round() as i32;
    let inner = outer.map(|side| side - thick);
    // A band that reaches the centre has no hole.
    let hole = match inner[0] > 0 && inner[1] > 0 {
        true => Some(Quarter::of(inner.map(|side| side + own), own, chamfer)?.grown(-own)?),
        false => None,
    };
    let rim = Quarter::of(outer.map(|side| side - own), chamfer - own, chamfer)?.grown(own)?;
    let wall = Outline { outer: rim, hole };
    let top = wall.within(chamfer)?;
    let mut bricks: Vec<Brick> = top
        .pieces()?
        .into_iter()
        .map(|piece| brick(piece.low, piece.ext, [0, deep], piece.corners, piece.corners, colour))
        .collect();
    // The corners of a box that an edge crosses: both ends of the edge.
    const ALONG: u8 = 0b0110;
    const BOX: u8 = 0b1111;
    // The bricks of one quarter: those with a sloped face, which are
    // also turned over for the foot, and those that are whole from the
    // foot's chamfer to the top's.
    let (mut sloped, mut whole) = (Vec::new(), Vec::new());
    let hole = wall.hole.as_ref().map(|hole| Side::of(hole, 1, 3, chamfer));
    let sides = [Side::of(&wall.outer, -1, 0, chamfer)].into_iter().chain(hole);
    for side in sides {
        let side = side?;
        // The half of a box that is within the outline, and the half
        // that is outside it.
        let (within, outside) = (ALONG | 1 << side.corner, ALONG | 1 << (3 - side.corner));
        let runs = side.runs(chamfer);
        for run in &runs {
            let heights = [deep - chamfer + run.from, deep - chamfer + run.from + run.size];
            // Under the sloped face: where the edges are, the half within
            // them, coming to a point over its square corner; and where
            // they move to, the box less the corner the face cuts off.
            // At the top that is the half outside the edges alone, since
            // what is within the top's outline is laid already.
            if run.under {
                let (low, ext) = side.span(run, run.from)?;
                sloped.push(brick(low, ext, heights, within, 1 << side.corner, colour));
            }
            if run.over {
                let to = run.from + run.size;
                let (low, ext) = side.span(run, to)?;
                let (foot, top) = if to == chamfer { (outside, ALONG) } else { (BOX, within) };
                sloped.push(brick(low, ext, heights, foot, top, colour));
            }
        }
        // What is whole in the box of each edge at each outline: from
        // the wall's own height up through every run whose two boxes it
        // is clear of, being further in than both.
        let most = [side.steps[0].len(), (side.diagonal + chamfer) as usize, side.steps[1].len()];
        let edges = (0..3).flat_map(|part| (0..most[part]).map(move |at| (part, at)));
        for (part, at) in edges {
            let mut over: Vec<&Run> =
                runs.iter().filter(|run| run.part == part && run.edges.contains(&at)).collect();
            over.sort_by_key(|run| run.from);
            // An edge's boxes lie one clear of the next at every so many
            // outlines as it is built between.
            for inset in (0..=chamfer).step_by(side.rise(part, at) as usize) {
                let Some((low, ext)) = side.edge(part, at, inset) else { continue };
                let inside = |(from, size): (Point, Point)| {
                    (0..2).all(|k| from[k] <= low[k] && low[k] + ext[k] <= from[k] + size[k])
                };
                let mut clear = 0;
                // The wall's own boxes are whole only as high as the wall.
                for run in over.iter().filter(|_| inset > 0) {
                    let boxes = [(run.under, run.from), (run.over, run.from + run.size)];
                    let touched = boxes.into_iter().any(|(there, outline)| {
                        there && side.span(run, outline).is_some_and(inside)
                    });
                    if inset < run.from || touched {
                        break;
                    }
                    clear = run.from + run.size;
                }
                let heights = [chamfer - clear, deep - chamfer + clear];
                let part = match inset {
                    0 => within,
                    inset if inset == chamfer => outside,
                    _ => BOX,
                };
                if heights[1] > heights[0] {
                    whole.push(brick(low, ext, heights, part, part, colour));
                }
            }
        }
    }
    // The other three quarters, and the foot, which is the top turned
    // over.
    let turned = sloped.iter().map(|brick| brick.across(2, deep)).collect::<Vec<_>>();
    for brick in sloped.into_iter().chain(turned).chain(whole) {
        let across = brick.across(0, 0);
        bricks.extend([brick, across, brick.across(1, 0), across.across(1, 0)]);
    }
    Some(Solid { bricks: merge(crate::solid::trimmed(bricks, holes)), ..Solid::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter's outline goes from its top to its side and its edges
    /// turn one way all along, at every size: each goes less far for the
    /// rows it crosses than the one before, or as far, and never further.
    /// Its corners are near the oval: the nearer, the more rows an edge
    /// may cross. A circle's is the same across its diagonal.
    #[test]
    fn a_quarter_turns_one_way_at_every_size() {
        let ovals = [([42, 28], 2, 2), ([9, 30], 1, 1), ([5, 5], 0, 1), ([300, 120], 6, 6)];
        let circles = [1, 2, 3, 4, 5, 6, 8, 12, 13].into_iter().flat_map(|chamfer| {
            let radii = (6 * chamfer..=140).chain([215, 420, 1000]);
            radii.flat_map(move |radius| [chamfer, 0].map(|least| ([radius; 2], least, chamfer)))
        });
        for (radii, least, chamfer) in ovals.into_iter().chain(circles) {
            let quarter = Quarter::of(radii, least, chamfer).expect("it has room");
            let corners = quarter.corners();
            assert_eq!((corners[0], corners[corners.len() - 1]), ([0, radii[1]], [radii[0], 0]));
            assert!(quarter.diagonal >= least, "{radii:?}: {}", quarter.diagonal);
            let most = 1.25 + 0.011 * radii[0].min(radii[1]) as f64 / chamfer as f64;
            for [x, y] in &corners {
                let far = off(radii, *x as f64, *y as f64).abs();
                assert!(far < most, "{radii:?} {chamfer}: ({x}, {y}) is {far:.2} off the oval");
            }
            // Which way the outline turns at each corner: never outward.
            let back = corners.windows(3).filter(|at| {
                let step = |k: usize| [at[k + 1][0] - at[k][0], at[k + 1][1] - at[k][1]];
                step(0)[0] * step(1)[1] - step(0)[1] * step(1)[0] > 0
            });
            assert_eq!(back.count(), 0, "{radii:?} {chamfer}: a corner turns back");
            if radii[0] == radii[1] {
                let turned: Vec<Point> = corners.iter().rev().map(|[x, y]| [*y, *x]).collect();
                assert_eq!(corners, turned, "{radii:?}");
            }
        }
    }

    /// The tube's outer edge and its hole's are true to their circles to
    /// within half a microbrick, and a little more inside along the 45
    /// degree stretch of the outer edge, at any size.
    #[test]
    fn the_wall_is_true_to_its_circles_at_any_size() {
        for (radius, thick) in
            [(12, 6), (24, 8), (37, 16), (60, 20), (100, 12), (200, 30), (400, 40)]
        {
            let outer = radius - thick / 2 + thick;
            let chamfer = ((CHAMFER * thick as f64).round() as i32).min((thick - 1) / 2);
            let rim = Quarter::of([outer; 2], chamfer, chamfer).unwrap();
            let hole = Quarter::of([outer - thick; 2], 0, chamfer).unwrap();
            let worst = |quarter: &Quarter, radius: f64| {
                let corners = quarter.corners();
                let mut far: (f64, f64) = (0.0, 0.0);
                for pair in corners.windows(2) {
                    for step in 0..=8 {
                        let t = step as f64 / 8.0;
                        let x = pair[0][0] as f64 + t * (pair[1][0] - pair[0][0]) as f64;
                        let y = pair[0][1] as f64 + t * (pair[1][1] - pair[0][1]) as f64;
                        let off = x.hypot(y) - radius;
                        far = (far.0.min(off), far.1.max(off));
                    }
                }
                far
            };
            let (out, inner) = (worst(&rim, outer as f64), worst(&hole, (outer - thick) as f64));
            assert!(out.0 > -0.9 && out.1 < 0.6, "radius {radius}: outer {out:?}");
            assert!(inner.0 > -0.6 && inner.1 < 0.6, "radius {radius}: hole {inner:?}");
        }
    }

    /// No two bricks of a tube hold one place, and the tube holds what it
    /// should: every place within its top's outline at every height, all
    /// within its widest outline at half its depth, and nothing outside
    /// that anywhere. It is the same turned over, and as large as asked.
    #[test]
    fn a_tube_is_whole_with_no_brick_in_another() {
        for (outer, thick, deep) in [
            ([28, 28], 8, 8),
            ([30, 30], 12, 12),
            ([42, 28], 8, 6),
            ([20, 20], 3, 3),
            ([14, 14], 14, 8),
            ([45, 45], 16, 19),
            ([62, 62], 20, 14),
        ] {
            let solid = ring(outer, thick, deep, &[], [0; 4]).expect("it has room");
            let bricks = &solid.bricks;
            // A place in each cell, in sixty-fourths of a microbrick, at
            // odd distances in from its corner: on no brick's face.
            let held = |p: [i64; 3]| {
                let holds = |b: &&Brick| {
                    let at: [i64; 3] = std::array::from_fn(|a| p[a] - 64 * b.min[a] as i64);
                    let ext: [i64; 3] = std::array::from_fn(|a| 64 * b.ext[a] as i64);
                    (0..3).all(|a| (0..=ext[a]).contains(&at[a]))
                        && shape(b.shape).unwrap().holds(ext, at)
                };
                bricks.iter().filter(holds).count()
            };
            let chamfer = ((CHAMFER * thick.min(deep) as f64).round() as i32).min((thick - 1) / 2);
            let chamfer = chamfer.min(deep / 2);
            // Whether a place is within an oval made this much smaller.
            let within = |radii: [i32; 2], less: f64, x: f64, y: f64| {
                radii[0] as f64 > less
                    && radii[1] as f64 > less
                    && (x / (radii[0] as f64 - less)).hypot(y / (radii[1] as f64 - less)) <= 1.0
            };
            let inner = outer.map(|side| side - thick);
            for z in 0..deep {
                for y in 0..=outer[1] {
                    for x in 0..=outer[0] {
                        let count =
                            held([64 * x as i64 + 13, 64 * y as i64 + 29, 64 * z as i64 + 37]);
                        let (fx, fy) = (x as f64 + 13.0 / 64.0, y as f64 + 29.0 / 64.0);
                        let name = format!("{outer:?} {thick} {deep} at {x} {y} {z}");
                        assert!(count <= 1, "{name}: in {count} bricks");
                        // Well within the top's outline, or well outside
                        // the widest: a microbrick and a half clear.
                        let clear = chamfer as f64 + 1.5;
                        let core = within(outer, clear, fx, fy) && !within(inner, -clear, fx, fy);
                        let out = !within(outer, -1.5, fx, fy) || within(inner, 1.5, fx, fy);
                        assert!(!core || count == 1, "{name}: a gap in the tube");
                        assert!(!out || count == 0, "{name}: a brick outside the tube");
                    }
                }
            }
            let set: std::collections::HashSet<Brick> = bricks.iter().copied().collect();
            assert!(
                bricks.iter().all(|b| set.contains(&b.across(2, deep))),
                "{outer:?} turned over"
            );
            let bounds = ([-outer[0], -outer[1], 0], [outer[0], outer[1], deep]);
            assert_eq!(solid.bounds(), bounds);
        }
    }

    /// The chamfer is one surface: along a line from the middle of the
    /// band outward at any height in it, the tube ends once and does not
    /// begin again, and the higher the line, the sooner it ends.
    #[test]
    fn the_chamfer_has_no_step_or_gap() {
        let (outer, thick, deep) = ([30, 30], 12, 12);
        let solid = ring(outer, thick, deep, &[], [0; 4]).unwrap();
        let held = |p: [i64; 3]| {
            solid.bricks.iter().any(|b| {
                let at: [i64; 3] = std::array::from_fn(|a| p[a] - 16 * b.min[a] as i64);
                let ext: [i64; 3] = std::array::from_fn(|a| 16 * b.ext[a] as i64);
                (0..3).all(|a| (0..=ext[a]).contains(&at[a]))
                    && shape(b.shape).unwrap().holds(ext, at)
            })
        };
        // Outward along rays at many headings, in sixteenths.
        for heading in 0..40 {
            let turn = heading as f64 / 40.0 * std::f64::consts::FRAC_PI_2;
            let mut last = i64::MAX;
            for z in (16 * 6 + 3..16 * 12).step_by(8) {
                let at = |far: i64| {
                    let (x, y) = (far as f64 * turn.cos(), far as f64 * turn.sin());
                    [x.round() as i64 | 1, y.round() as i64 | 1, z]
                };
                let run: Vec<bool> =
                    (16 * 24..16 * 31).step_by(3).map(|far| held(at(far))).collect();
                let ends = run.iter().filter(|pair| **pair).count() as i64;
                let changes = run.windows(2).filter(|pair| pair[0] != pair[1]).count();
                assert!(changes <= 1 && run[0], "heading {heading} at {z}: {run:?}");
                assert!(ends <= last, "heading {heading} at {z}: wider above than below");
                last = ends;
            }
        }
    }
}
