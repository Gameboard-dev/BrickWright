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
//! **The outlines.** An outline is on the lattice, and every sloped edge
//! of it rises or runs one microbrick: an edge goes `a` along and 1 up,
//! or 1 along and `a` up (see [`Quarter`]). The next outline in is the
//! same edges moved one microbrick: an edge that runs along x moves along
//! y, and one that runs along y moves along x. Each edge then stays on
//! the lattice and keeps its slope, so every outline is as smooth as the
//! widest.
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
/// to the next. First the edges that go some microbricks along x and one
/// down, then those at 45 degrees, then those that go one along x and
/// some down. The edges turn one way all along, so the outline has no
/// dent.
#[derive(Clone, Debug, PartialEq)]
struct Quarter {
    /// How high its top is.
    top: i32,
    /// How far along x each of the first edges goes.
    shallow: Vec<i32>,
    /// How many edges at 45 degrees follow them.
    diagonal: i32,
    /// How far down each of the last edges goes.
    steep: Vec<i32>,
}

impl Quarter {
    /// The quarter of the oval with these radii along x and y, with at
    /// least `least` edges at 45 degrees, or `None` if the lattice has no
    /// room for it.
    ///
    /// Every corner of the first edges is where the oval is at a whole
    /// height, and every corner of the last where it is at a whole
    /// distance along x, each to the nearest lattice point: the outline
    /// is the oval's own, drawn through points of it. The 45 degree
    /// stretch is put where the oval is at 45 degrees. A chord so short
    /// stands off the oval by a small part of a microbrick.
    ///
    /// Rounding each corner on its own can leave the steps out of order,
    /// a longer one after a shorter. They are put in order, which moves a
    /// corner by a microbrick at most and takes the dents out.
    ///
    /// A circle is the same across its diagonal, so its 45 degree stretch
    /// is chosen to be so too.
    fn of(radii: [i32; 2], least: i32) -> Option<Quarter> {
        let [a, b] = radii.map(f64::from);
        if a < 1.0 || b < 1.0 {
            return None;
        }
        let along = |y: i32| (a * (1.0 - (y as f64 / b).powi(2)).max(0.0).sqrt()).round() as i32;
        let down = |x: i32| (b * (1.0 - (x as f64 / a).powi(2)).max(0.0).sqrt()).round() as i32;
        // The quarter whose 45 degree stretch begins at this height and is
        // this many edges long, and how far its end is from the oval.
        let made = |diagonal: i32, from: i32| -> Option<(i32, Quarter)> {
            let (x, y) = (along(from) + diagonal, from - diagonal);
            if y < 0 || from > radii[1] || x > radii[0] || (a == b && x != from) {
                return None;
            }
            let xs: Vec<i32> = (from..=radii[1]).rev().map(along).collect();
            let mut ys: Vec<i32> = (x..=radii[0]).map(down).collect();
            let off = (ys[0] - y).abs();
            ys[0] = y;
            if ys[ys.len() - 1] != 0 || off > 1 {
                return None;
            }
            let mut shallow: Vec<i32> = xs.windows(2).map(|pair| pair[1] - pair[0]).collect();
            let mut steep: Vec<i32> = ys.windows(2).map(|pair| pair[0] - pair[1]).collect();
            if shallow.iter().chain(&steep).any(|step| *step < 1) {
                return None;
            }
            shallow.sort_unstable_by(|one, other| other.cmp(one));
            steep.sort_unstable();
            Some((off, Quarter { top: radii[1], shallow, diagonal, steep }))
        };
        // Where the oval is at 45 degrees.
        let turn = b * b / a.hypot(b);
        (least..=least + radii[0] + radii[1]).find_map(|diagonal| {
            let middle = (turn + diagonal as f64 / 2.0).round() as i32;
            let near = (middle - 3..=middle + 3).filter_map(|from| made(diagonal, from));
            near.min_by_key(|(off, _)| *off).map(|(_, quarter)| quarter)
        })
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
        let shallow = self.shallow.iter().map(|step| [*step, 1]);
        let diagonal = (0..self.diagonal).map(|_| [1, 1]);
        let steep = self.steep.iter().map(|step| [1, *step]);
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

    /// The boxes its edges cross in the quarter where x and y are both
    /// more than nothing, each with the corner of the box that is in the
    /// band there: the low corner under the outer edge, and the high
    /// corner over the hole's.
    fn edges(&self) -> Vec<(Point, Point, u8)> {
        let boxes = |quarter: &Quarter, corner: u8| {
            let corners = quarter.corners();
            let edge = |pair: &[Point]| {
                let (from, to) = (pair[0], pair[1]);
                ([from[0], to[1]], [to[0] - from[0], from[1] - to[1]], corner)
            };
            corners.windows(2).map(edge).collect::<Vec<_>>()
        };
        let hole = self.hole.iter().flat_map(|hole| boxes(hole, 3));
        boxes(&self.outer, 0).into_iter().chain(hole).collect()
    }
}

/// A brick over a box of the plane, from one height to another, with
/// these corners of the box at its foot and these at its top.
fn brick(low: Point, ext: Point, heights: [i32; 2], foot: u8, top: u8, colour: [u8; 4]) -> Brick {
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
/// can be truly the oval's: the widest, and the top is then wider at the
/// diagonals; or the top, and the tube is then narrower there seen from
/// above. Half way shares the difference between the two.
const ROUND_AT: f64 = 0.5;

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
    let chamfer = ((CHAMFER * thick.min(deep) as f64).round() as i32).min((thick - 1) / 2);
    let chamfer = chamfer.min(deep / 2);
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
        true => Some(Quarter::of(inner.map(|side| side + own), own)?.grown(-own)?),
        false => None,
    };
    let rim = Quarter::of(outer.map(|side| side - own), chamfer - own)?.grown(own)?;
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
    let mut quarter = Vec::new();
    for level in 0..=chamfer {
        // The tube is whole within this outline between these heights.
        let (foot, head) = (chamfer - level, deep - chamfer + level);
        for (low, ext, corner) in wall.within(level)?.edges() {
            let mut push = |heights: [i32; 2], foot: u8, top: u8| {
                if heights[1] > heights[0] {
                    quarter.push(brick(low, ext, heights, foot, top, colour));
                }
            };
            // The half of the box that is within the outline, and the
            // half that is outside it.
            let (within, outside) = (ALONG | 1 << corner, ALONG | 1 << (3 - corner));
            match level {
                // The widest: nothing is outside it.
                0 => push([foot, head], within, within),
                // The top: what is within it is laid already.
                level if level == chamfer => {
                    push([foot + 1, head - 1], outside, outside);
                    push([head - 1, head], outside, ALONG);
                }
                // Between: the whole box, and over it the box less the
                // corner that the face of the outline outside this cuts
                // off.
                _ => {
                    push([foot + 1, head - 1], BOX, BOX);
                    push([head - 1, head], BOX, within);
                }
            }
            // Under this outline's own face: the half within it, coming
            // to a point over its square corner.
            if level < chamfer {
                push([head, head + 1], within, 1 << corner);
            }
        }
    }
    // The other three quarters, and the foot, which is the top turned
    // over: a brick that is its own image turned over is there once.
    for brick in quarter {
        let across = brick.across(0, 0);
        for brick in [brick, across, brick.across(1, 0), across.across(1, 0)] {
            let over = brick.across(2, deep);
            bricks.push(brick);
            bricks.extend((over != brick).then_some(over));
        }
    }
    Some(Solid { bricks: merge(crate::solid::trimmed(bricks, holes)), ..Solid::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter's outline goes from its top to its side with every edge
    /// a microbrick along or a microbrick down, turning one way all
    /// along, and never far from the oval. A circle's is the same across
    /// its diagonal.
    #[test]
    fn a_quarter_is_the_ovals_own_outline_with_no_dent() {
        for (radii, least) in
            [([28, 28], 2), ([70, 70], 6), ([42, 28], 2), ([9, 30], 1), ([5, 5], 0)]
        {
            let quarter = Quarter::of(radii, least).expect("it has room");
            let corners = quarter.corners();
            assert_eq!((corners[0], corners[corners.len() - 1]), ([0, radii[1]], [radii[0], 0]));
            assert!(quarter.diagonal >= least, "{radii:?}: {}", quarter.diagonal);
            // Each edge's slope, as a turn from level: they only grow.
            let slopes: Vec<f64> = corners
                .windows(2)
                .map(|pair| {
                    ((pair[0][1] - pair[1][1]) as f64).atan2((pair[1][0] - pair[0][0]) as f64)
                })
                .collect();
            assert!(
                slopes.windows(2).all(|pair| pair[0] <= pair[1] + 1e-9),
                "{radii:?}: {slopes:?}"
            );
            for [x, y] in &corners {
                let far = (*x as f64 / radii[0] as f64).hypot(*y as f64 / radii[1] as f64);
                let off = (far - 1.0).abs() * radii[0].min(radii[1]) as f64;
                assert!(off < 1.3, "{radii:?}: ({x}, {y}) is {off:.2} off the oval");
            }
            if radii[0] == radii[1] {
                let turned: Vec<Point> = corners.iter().rev().map(|[x, y]| [*y, *x]).collect();
                assert_eq!(corners, turned, "{radii:?}");
            }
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
