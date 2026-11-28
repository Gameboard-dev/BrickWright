//! A band of any outline as a round tube: an arch's, a spline's, a path's.
//!
//! It is built as a torus is (see [`super::tube`]): the band's section is
//! an octagon, and seen from above the band is its outlines, the widest at
//! the wall and one for each microbrick of the chamfer, each a microbrick
//! further in than the last, joined by sloped bricks. A torus's outline is
//! an oval, which is fitted to the lattice for the purpose. Here the
//! outline is whatever the band's is when it is laid flat, already smooth
//! (see [`crate::taut`]), and it is taken as it is.
//!
//! **Moving an edge.** The next outline in is the same edges moved one
//! microbrick: an edge that goes further along x than along y moves along
//! y, and one that goes further along y moves along x, each towards the
//! inside. Such an edge stays on the lattice and keeps its slope. So the
//! outline is cut into runs of edges that move alike, by turns along y
//! and along x.
//!
//! **Where two runs meet.** One run's end moves one way and the next
//! run's start another, so they part or cross. Edges at 45 degrees move
//! either way alike, and stand between the two: where the outline bends
//! outward the stretch of them gets one edge shorter with each outline,
//! and where it bends inward one longer. A stretch that is to get shorter
//! has to be as long as the chamfer is deep. Where the outline has fewer,
//! as at a square corner, the corner is cut off by that many: the least
//! that lets the chamfer go round it.
//!
//! **The bricks.** Between an edge and where it moves to is one flat
//! sloped face, through corners of two boxes: the box the edge crosses,
//! where the brick under the face is a corner of the box, and the box the
//! moved edge crosses, where it is the box less a corner. An edge along
//! an axis crosses no box, and the face from it to where it moves to is a
//! ramp. All within the top's outline is whole from foot to top, and what
//! lies between that and a face is whole boxes.

use super::tube::brick;
use crate::quantise::Piece;
use crate::shape::shape;
use crate::Brick;

type Point = [i32; 2];

fn moved(point: Point, by: Point, times: i32) -> Point {
    [point[0] + times * by[0], point[1] + times * by[1]]
}

fn between(from: Point, to: Point) -> Point {
    [to[0] - from[0], to[1] - from[1]]
}

fn cross(a: Point, b: Point) -> i32 {
    a[0] * b[1] - a[1] * b[0]
}

/// A stretch of an outline whose edges move alike: its corners in turn,
/// walked with the band on the left, and how far each moves from one
/// outline to the next.
#[derive(Clone, Debug)]
struct Run {
    /// Whether its edges go further along x than along y, and so move
    /// along y.
    level: bool,
    points: Vec<Point>,
    by: Point,
}

impl Run {
    /// Whether every edge of it moves the one way, and is of its kind.
    fn moves_alike(&self) -> bool {
        self.points.windows(2).all(|pair| {
            let step = between(pair[0], pair[1]);
            let (along, across) = if self.level { (step[0], step[1]) } else { (step[1], step[0]) };
            let by = if self.level { [0, step[0].signum()] } else { [-step[1].signum(), 0] };
            by == self.by && along.abs() >= across.abs()
        })
    }
}

/// A run cut short at one of its ends: how many of its corners are gone
/// from that end, and the corner it has there now.
struct Trim {
    run: usize,
    back: bool,
    gone: usize,
    point: Point,
}

/// The 45 degree stretch between a run and the next: the step of one of
/// its edges, from the end of the run that moves along y towards the run
/// that moves along x, and how many edges longer it is with each outline:
/// one more, or one fewer.
#[derive(Clone, Copy, Debug)]
struct Joint {
    step: Point,
    grows: i32,
}

/// One outline of a band at its wall, as runs with a joint after each.
struct Outline {
    runs: Vec<Run>,
    joints: Vec<Joint>,
}

/// An outline's corners with every sloped edge cut into edges that cross
/// one row or one column each, which are what a chamfer can carry.
///
/// An edge that goes 5 along and 3 across is cut into three that go 2, 2
/// and 1 along. The longer ones are put at the end where the outline is
/// less steep, by the edge next to it there, which keeps the outline
/// bending one way. That is the same end whichever way the outline is
/// walked, so an outline that is its own mirror image stays one.
fn stepped(ring: &[Point]) -> Vec<Point> {
    let count = ring.len();
    let edge = |at: usize| between(ring[at % count], ring[(at + 1) % count]);
    let mut points = Vec::new();
    for at in 0..count {
        let (from, step) = (ring[at], edge(at));
        let major = (step[0].abs() < step[1].abs()) as usize;
        let (along, across) = (step[major].abs(), step[1 - major].abs().max(1));
        // How steep a neighbour is, as this edge counts it: twice the
        // way across over the way along, compared without dividing.
        let steeper = |one: Point, other: Point| {
            one[1 - major].abs() * other[major].abs() > other[1 - major].abs() * one[major].abs()
        };
        let longer_last = steeper(edge(at + count - 1), edge(at + 1));
        let (short, more) = (along / across, (along % across) as usize);
        let mut gone = 0;
        for part in 0..across as usize {
            let mut point = from;
            point[major] += step[major].signum() * gone;
            point[1 - major] += step[1 - major].signum() * part as i32;
            points.push(point);
            let long = if longer_last { part >= across as usize - more } else { part < more };
            gone += short + long as i32;
        }
    }
    points
}

impl Outline {
    /// The runs and joints of an outline given as its corners, with the
    /// band on its left, for a chamfer this deep. `None` if the outline
    /// is one this cannot carry a chamfer round: one that doubles back
    /// at a corner, or is too small for its corners to be cut.
    fn of(ring: &[Point], chamfer: i32) -> Option<Outline> {
        let points = stepped(ring);
        let count = points.len();
        let edge = |at: usize| between(points[at % count], points[(at + 1) % count]);
        // An edge's kind: along x, along y, or neither, at 45 degrees.
        let kind = |at: usize| edge(at)[0].abs().cmp(&edge(at)[1].abs());
        let equal = std::cmp::Ordering::Equal;
        // The kind of the first edge either way from one that is not at
        // 45 degrees.
        let beside = |at: usize, back: bool| {
            let found = (1..count).map(|far| if back { at + count - far } else { at + far });
            found.map(kind).find(|kind| *kind != equal)
        };
        // An edge at 45 degrees with the same kind either side of it is
        // one of theirs, and moves as they do.
        let kinds: Vec<_> = (0..count)
            .map(|at| match kind(at) {
                kind if kind != equal => Some(kind),
                _ => beside(at, true).filter(|kind| Some(*kind) == beside(at, false)),
            })
            .collect();
        // Begin where a run does.
        let begins =
            |at: &usize| kinds[*at].is_some() && kinds[*at] != kinds[(at + count - 1) % count];
        let first = (0..count).find(begins)?;
        let mut runs: Vec<Run> = Vec::new();
        let mut open = false;
        for at in (0..count).map(|at| (first + at) % count) {
            let Some(kind) = kinds[at] else {
                open = false;
                continue;
            };
            let level = kind == std::cmp::Ordering::Greater;
            if !open || runs.last().is_some_and(|run| run.level != level) {
                // The band is on the left: the way the edges move.
                let step = edge(at);
                let by = if level { [0, step[0].signum()] } else { [-step[1].signum(), 0] };
                runs.push(Run { level, points: vec![points[at]], by });
                open = true;
            }
            runs.last_mut()?.points.push(points[(at + 1) % count]);
        }
        let runs_alternate = runs.len() >= 2
            && runs.len() % 2 == 0
            && (0..runs.len()).all(|at| runs[at].level != runs[(at + 1) % runs.len()].level);
        let moves_alike = runs.iter().all(Run::moves_alike);
        if !runs_alternate || !moves_alike {
            return None;
        }
        let mut outline = Outline { joints: Vec::new(), runs };
        for at in 0..outline.runs.len() {
            let joint = outline.joint(at)?;
            outline.joints.push(joint);
        }
        // Every corner is cut from the outline as it came, and not from
        // what the cuts before it left: the cuts are then the same
        // whichever corner is taken first, and an outline that is its
        // own mirror image stays one.
        let mut cuts: Vec<Trim> = Vec::new();
        for at in 0..outline.runs.len() {
            cuts.extend(outline.cut(at, chamfer)?);
        }
        for (at, run) in outline.runs.iter_mut().enumerate() {
            let end = |back: bool| cuts.iter().find(|cut| cut.run == at && cut.back == back);
            let (front, back) = (end(false), end(true));
            let gone = |cut: Option<&Trim>| cut.map_or(0, |cut| cut.gone);
            let kept = gone(front)..run.points.len().checked_sub(gone(back))?;
            if kept.start > kept.end {
                return None;
            }
            let (first, last) = (front.map(|cut| cut.point), back.map(|cut| cut.point));
            let mut points: Vec<Point> =
                first.into_iter().chain(run.points[kept].iter().copied()).chain(last).collect();
            points.dedup();
            run.points = points;
        }
        outline.runs.iter().all(Run::moves_alike).then_some(outline)
    }

    /// The run after a joint, and which of the two beside it moves along
    /// y: the one before it, or the one after.
    fn beside(&self, joint: usize) -> (usize, bool) {
        ((joint + 1) % self.runs.len(), self.runs[joint].level)
    }

    /// From the end of the run before a joint to the start of the run
    /// after it.
    fn gap(&self, joint: usize) -> Point {
        let (after, _) = self.beside(joint);
        between(
            *self.runs[joint].points.last().expect("a run has a point"),
            self.runs[after].points[0],
        )
    }

    /// How many edges a joint's 45 degree stretch has at the wall, if the
    /// gap it spans is such a stretch.
    fn length(&self, joint: usize) -> Option<i32> {
        let (gap, Joint { step, .. }) = (self.gap(joint), self.joints[joint]);
        let (_, first) = self.beside(joint);
        let length = gap[0] * step[0] * if first { 1 } else { -1 };
        (gap == moved([0, 0], step, if first { length } else { -length }) && length >= 0)
            .then_some(length)
    }

    /// The joint after a run, from the outline as it is.
    fn joint(&self, at: usize) -> Option<Joint> {
        let (after, first) = self.beside(at);
        let (before, next) = (&self.runs[at], &self.runs[after]);
        let (level, upright) = if first { (before, next) } else { (next, before) };
        // What the two runs part by with each outline, as a step from the
        // level run's end.
        let apart = [upright.by[0], -level.by[1]];
        let gap = self.gap(at);
        let grows = match gap == [0, 0] {
            // No stretch yet: it grows where the outline bends inward.
            true => {
                let last = between(before.points[before.points.len() - 2], gap_end(before));
                let turn = cross(last, between(next.points[0], next.points[1]));
                if turn > 0 {
                    -1
                } else {
                    1
                }
            }
            false => {
                let step = [gap[0].signum(), gap[1].signum()];
                let step = if first { step } else { [-step[0], -step[1]] };
                match (step == apart, step == [-apart[0], -apart[1]]) {
                    (true, _) => 1,
                    (_, true) => -1,
                    _ => return None,
                }
            }
        };
        Some(Joint { step: [grows * apart[0], grows * apart[1]], grows })
    }

    /// How a joint's stretch is made long enough for the chamfer, if it
    /// is one that gets shorter: the corner is cut off, from the first
    /// place back along the level run from which a line at 45 degrees
    /// meets the upright run that many edges on, or more. Both runs are
    /// cut short there.
    fn cut(&self, joint: usize, chamfer: i32) -> Option<Vec<Trim>> {
        let Joint { step, grows } = self.joints[joint];
        if grows > 0 || self.length(joint).is_some_and(|length| length >= chamfer) {
            return self.length(joint).map(|_| Vec::new());
        }
        let (after, first) = self.beside(joint);
        let (level, upright) = if first { (joint, after) } else { (after, joint) };
        // Each run's corners in turn away from the joint.
        let away = |run: &Run, reversed: bool| -> Vec<Point> {
            match reversed {
                true => run.points.iter().rev().copied().collect(),
                false => run.points.clone(),
            }
        };
        let (near, far) = (away(&self.runs[level], first), away(&self.runs[upright], !first));
        // The places to cut from: each corner of the level run, and the
        // lattice points along each edge from it at the corner's own
        // height, as far as leaves the rest of the edge one that still
        // goes further along x than along y. The edge from such a place
        // on is a little less steep than it was, by under a microbrick.
        let mut places: Vec<(usize, Point)> = Vec::new();
        for (at, from) in near.iter().enumerate() {
            places.push((at, *from));
            if let Some(to) = near.get(at + 1) {
                let edge = between(*from, *to);
                let on =
                    (1..edge[0].abs() - edge[1].abs()).map(|far| from[0] + edge[0].signum() * far);
                places.extend(on.map(|x| (at, [x, from[1]])));
            }
        }
        for (kept, place) in places {
            for (at, pair) in far.windows(2).enumerate() {
                let edge = between(pair[0], pair[1]);
                // The line meets the edge's column at one of its ends'.
                for column in [pair[0][0], pair[1][0]] {
                    let length = (column - place[0]) * step[0];
                    let meets = moved(place, step, length);
                    let (in_edge, left) = (between(pair[0], meets), between(meets, pair[1]));
                    let way = edge[1].signum();
                    let fits = length >= chamfer
                        && in_edge[1] * way >= 0
                        && left[1] * way >= 1
                        && left[1].abs() >= left[0].abs()
                        && (left[0] == 0 || left[0] == edge[0]);
                    if !fits {
                        continue;
                    }
                    return Some(vec![
                        Trim { run: level, back: first, gone: kept + 1, point: place },
                        Trim { run: upright, back: !first, gone: at + 1, point: meets },
                    ]);
                }
            }
        }
        None
    }

    /// The outline's corners `inset` outlines in from the wall.
    fn ring(&self, inset: i32) -> Vec<Point> {
        let all = self
            .runs
            .iter()
            .flat_map(|run| run.points.iter().map(|point| moved(*point, run.by, inset)));
        let mut ring: Vec<Point> = Vec::new();
        for point in all {
            // Neither a corner twice, nor one on a straight stretch.
            while ring.len() >= 2
                && cross(
                    between(ring[ring.len() - 2], ring[ring.len() - 1]),
                    between(ring[ring.len() - 1], point),
                ) == 0
            {
                ring.pop();
            }
            if ring.last() != Some(&point) {
                ring.push(point);
            }
        }
        while ring.len() > 2
            && (ring[0] == ring[ring.len() - 1]
                || cross(
                    between(ring[ring.len() - 2], ring[ring.len() - 1]),
                    between(ring[ring.len() - 1], ring[0]),
                ) == 0)
        {
            ring.pop();
        }
        while ring.len() > 2
            && cross(between(ring[ring.len() - 1], ring[0]), between(ring[0], ring[1])) == 0
        {
            ring.remove(0);
        }
        ring
    }

    /// Whether every joint's stretch is a stretch at every outline of the
    /// chamfer.
    fn holds(&self, chamfer: i32) -> bool {
        (0..self.joints.len()).all(|joint| {
            let enough = if self.joints[joint].grows < 0 { chamfer } else { 0 };
            self.length(joint).is_some_and(|length| length >= enough)
        })
    }
}

fn gap_end(run: &Run) -> Point {
    run.points[run.points.len() - 1]
}

/// The box an edge crosses, and of its corners: the edge's two ends, the
/// one on the band's side of it, and the one on the other side.
fn crossed(from: Point, to: Point, left: bool) -> (Point, Point, [u8; 3]) {
    let low = [from[0].min(to[0]), from[1].min(to[1])];
    let ext = [(to[0] - from[0]).abs(), (to[1] - from[1]).abs()];
    let bit =
        |point: Point| 1u8 << ((point[0] != low[0]) as u8 | ((point[1] != low[1]) as u8) << 1);
    let (one, other) = ([to[0], from[1]], [from[0], to[1]]);
    let within = (cross(between(from, to), between(from, one)) > 0) == left;
    let (inner, outer) = if within { (one, other) } else { (other, one) };
    (low, ext, [bit(from) | bit(to), bit(inner), bit(outer)])
}

const BOX: u8 = 0b1111;

/// The bricks of a band as a round tube, lying flat on the ground: the
/// band is what `pieces` hold, `deep`, with a chamfer `chamfer` deep.
/// `None` if its outline cannot carry the chamfer (see [`Outline::of`]),
/// or leaves no top.
pub(crate) fn band(
    pieces: &[Piece],
    chamfer: i32,
    deep: i32,
    colour: [u8; 4],
) -> Option<Vec<Brick>> {
    if chamfer < 1 || deep < 2 * chamfer {
        return None;
    }
    let outlines: Vec<Outline> = crate::taut::outlines(pieces)?
        .iter()
        .map(|ring| Outline::of(ring, chamfer).filter(|outline| outline.holds(chamfer)))
        .collect::<Option<_>>()?;
    let top: Vec<Vec<Point>> = outlines.iter().map(|outline| outline.ring(chamfer)).collect();
    if top.iter().any(|ring| ring.len() < 3) {
        return None;
    }
    let mut made: Vec<Option<Brick>> = crate::taut::exact(&top)?
        .into_iter()
        .map(|piece| {
            Some(brick(piece.low, piece.ext, [0, deep], piece.corners, piece.corners, colour))
        })
        .collect();
    // A brick, if it has a shape: `None` spoils the band.
    let shaped = |low: Point, ext: Point, heights: [i32; 2], foot: u8, top: u8| {
        (heights[1] > heights[0] && ext[0] > 0 && ext[1] > 0)
            .then(|| shape(foot | top << 4).map(|_| brick(low, ext, heights, foot, top, colour)))
    };
    // Those with a sloped face are turned over for the foot as well.
    let mut sloped: Vec<Option<Brick>> = Vec::new();
    // What is whole in a box `inset` outlines in: from the foot's chamfer
    // to the top's, less the outlines whose faces are over it.
    let whole = |inset: i32| [chamfer - (inset - 1).max(0), deep - chamfer + (inset - 1).max(0)];
    // One edge at one outline: its sloped bricks and its whole one.
    let mut edge = |from: Point, to: Point, left: bool, inset: i32, under: bool, over: bool| {
        let (low, ext, [ends, inner, outer]) = crossed(from, to, left);
        let level = deep - chamfer + inset;
        if under && inset < chamfer {
            sloped.push(shaped(low, ext, [level, level + 1], ends | inner, inner).flatten());
        }
        if over && inset > 0 {
            let (foot, top) =
                if inset == chamfer { (ends | outer, ends) } else { (BOX, ends | inner) };
            sloped.push(shaped(low, ext, [level - 1, level], foot, top).flatten());
        }
        let part = match inset {
            0 => ends | inner,
            inset if inset == chamfer => ends | outer,
            _ => BOX,
        };
        if let Some(brick) = shaped(low, ext, whole(inset), part, part) {
            made.push(brick);
        }
    };
    let mut flat: Vec<Option<Brick>> = Vec::new();
    let mut boxes: Vec<Option<Brick>> = Vec::new();
    for outline in &outlines {
        for run in &outline.runs {
            for pair in run.points.windows(2) {
                let step = between(pair[0], pair[1]);
                for inset in 0..=chamfer {
                    let (from, to) = (moved(pair[0], run.by, inset), moved(pair[1], run.by, inset));
                    if step[0] != 0 && step[1] != 0 {
                        edge(from, to, true, inset, true, true);
                        continue;
                    }
                    // An edge along an axis: a ramp from where it was to
                    // where it is, and what is whole under that.
                    if inset == 0 {
                        continue;
                    }
                    let was = moved(pair[0], run.by, inset - 1);
                    let low = [was[0].min(to[0]), was[1].min(to[1])];
                    let ext = [(to[0] - was[0]).abs(), (to[1] - was[1]).abs()];
                    let bit = |point: Point| {
                        1u8 << ((point[0] != low[0]) as u8 | ((point[1] != low[1]) as u8) << 1)
                    };
                    let level = deep - chamfer + inset;
                    flat.push(
                        shaped(low, ext, [level - 1, level], BOX, bit(from) | bit(to)).flatten(),
                    );
                    if let Some(brick) = shaped(low, ext, whole(inset), BOX, BOX) {
                        boxes.push(brick);
                    }
                }
            }
        }
        for (at, joint) in outline.joints.iter().enumerate() {
            let (after, first) = outline.beside(at);
            let level = if first { &outline.runs[at] } else { &outline.runs[after] };
            let start = if first { gap_end(level) } else { level.points[0] };
            let length = outline.length(at)?;
            for inset in 0..=chamfer {
                let from = moved(start, level.by, inset);
                for step in 0..length + joint.grows * inset {
                    let (a, b) = (moved(from, joint.step, step), moved(from, joint.step, step + 1));
                    // Walked from the level run, the band is on the left
                    // if that run is the one before.
                    edge(a, b, first, inset, true, true);
                }
            }
        }
    }
    let turned: Vec<Option<Brick>> =
        sloped.iter().chain(&flat).map(|brick| brick.map(|brick| brick.across(2, deep))).collect();
    made.extend(sloped);
    made.extend(boxes);
    made.extend(flat);
    made.extend(turned);
    made.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Region;

    /// How many bricks hold a place given in sixty-fourths.
    fn held(bricks: &[Brick], p: [i64; 3]) -> usize {
        let holds = |b: &&Brick| {
            let at: [i64; 3] = std::array::from_fn(|a| p[a] - 64 * b.min[a] as i64);
            let ext: [i64; 3] = std::array::from_fn(|a| 64 * b.ext[a] as i64);
            (0..3).all(|a| (0..=ext[a]).contains(&at[a])) && shape(b.shape).unwrap().holds(ext, at)
        };
        bricks.iter().filter(holds).count()
    }

    /// A band of any outline is whole as a round tube: no two of its
    /// bricks hold one place, it holds every place well within the band
    /// at every height, and at half its depth every place of the band but
    /// by a corner that was cut. It holds nothing well outside the band,
    /// and is the same turned over.
    #[test]
    fn a_band_is_whole_with_no_brick_in_another() {
        let along =
            |path: &[[f64; 2]]| Region::Along { path: path.to_vec(), half: 4.0, filled: false };
        let disc = |radius: f64| Box::new(Region::Disc { centre: [0.0; 2], radius });
        let square = |half: f64| Box::new(Region::Rect { low: [-half; 2], high: [half; 2] });
        let regions = [
            ("straight", along(&[[-20.0, 0.0], [20.0, 0.0]])),
            ("slanted", along(&[[-20.0, -7.0], [20.0, 9.0]])),
            (
                "bend",
                along(&[[-24.0, 20.0], [0.0, 20.0], [12.0, 14.0], [18.0, 0.0], [18.0, -20.0]]),
            ),
            ("ring", Region::Less(disc(28.0), disc(20.0))),
            ("frame", Region::Less(square(20.0), square(12.0))),
        ];
        let (chamfer, deep) = (2, 8);
        for (name, region) in regions {
            let pieces = crate::solid::pieces(&region);
            let bricks =
                band(&pieces, chamfer, deep, [0; 4]).expect("its outline carries a chamfer");
            let low = bricks.iter().map(|b| b.min[0].min(b.min[1])).min().unwrap();
            let high = bricks.iter().map(|b| b.max()[0].max(b.max()[1])).max().unwrap();
            let (mut cut, mut cells) = (0, 0);
            for (z, y, x) in (0..deep)
                .flat_map(|z| (low..high).flat_map(move |y| (low..high).map(move |x| (z, y, x))))
            {
                let count =
                    held(&bricks, [64 * x as i64 + 13, 64 * y as i64 + 29, 64 * z as i64 + 37]);
                let at = [x as f64 + 13.0 / 64.0, y as f64 + 29.0 / 64.0];
                assert!(count <= 1, "{name}: ({x}, {y}, {z}) is in {count} bricks");
                // How far inside the band, or outside it, as the region
                // tells it: by more than this, at the least.
                let (inside, clear) = (region.holds(at), region.far(at));
                assert!(!(inside && clear > 4.0) || count == 1, "{name}: a gap at ({x}, {y}, {z})");
                assert!(
                    inside || clear < 1.5 || count == 0,
                    "{name}: a brick out at ({x}, {y}, {z})"
                );
                if z == deep / 2 && inside {
                    (cut, cells) = (cut + (count == 0) as usize, cells + 1);
                }
            }
            assert!(cut * 12 < cells, "{name}: {cut} of {cells} places of the band are cut off");
            let set: std::collections::HashSet<Brick> = bricks.iter().copied().collect();
            assert!(bricks.iter().all(|b| set.contains(&b.across(2, deep))), "{name}: turned over");
        }
    }
}
