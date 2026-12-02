//! Which sides of each brick can be seen.
//!
//! A side of a brick is hidden when solid bricks next to it cover the whole
//! of that side of its box. Hidden sides are never drawn, which is most of
//! the renderer's speed: a solid landscape shows only its surface.
//!
//! The method: for each of the six directions, every side of a brick is a
//! rectangle in the plane it lies in, and so is the whole side of a
//! neighbour that could cover it. A brick's side is hidden if the
//! neighbours' rectangles in its plane cover its rectangle between them.
//! Nothing is counted cell by cell, so a brick thousands of microbricks
//! across costs no more than a small one.
//!
//! The rectangles of a plane are kept in square buckets, found by
//! hashing, as wide as the plane's rectangles are on average: a side then
//! looks only at the few rectangles near it, and a side with nothing
//! against it is known at its first empty bucket.
//!
//! A brick is see-through where [`Brick::seen_through`] says: Glass and
//! Translucent Plastic above transparency 0, and a hologram. A see-through
//! brick covers nothing of a solid brick, which is seen through it. A
//! see-through form is drawn as one shell, as Brickadia draws it: where a
//! see-through brick touches one of its own kind
//! ([`Brick::one_kind_seen_through`]) or a solid brick, only the part of
//! its side that nothing touches is drawn. That part is worked out from
//! the sides against it, triangles too, by [`left`]: a square side with a
//! triangle against half of it keeps the other half, which is drawn as a
//! [`Part`]. Without this each side between two bricks inside the form
//! would be a pane, and a glass sphere would look nearly solid. A scene
//! with nothing see-through skips this.
//!
//! The six directions share nothing, so each runs on its own thread.

use crate::brick::shape::{axes_of, shape, CUBE, SLOPE};
use crate::Brick;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::OnceLock;

/// A rectangle in a plane: its low corner and its high one.
type Rect = [i32; 4];

/// The narrowest a bucket is, in cells: 16 microbricks. Bricks come here
/// in cells (see [`crate::document::in_cells`]); at 16 cells, half as wide
/// in the world, each rectangle was filed in four times the buckets, and
/// finding the landscape's faces took half as long again.
const NARROWEST: i64 = 32;

/// A [`Part`]'s `half` for the whole of its rectangle.
pub(crate) const WHOLE: u8 = 4;

/// The most parts one side is drawn as. A side that would need more, such
/// as a large pane under a scatter of small bricks, is drawn whole: the
/// card is given a few faces, not thousands.
const MOST_PARTS: usize = 64;

/// What can be seen of a set of bricks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// For each brick, the sides of it drawn whole: bit `s` for side `s`
    /// (2 * axis, plus 1 for the high side) and bit [`SLOPE`] for sloped
    /// faces, which are always seen. Zero means nothing of the brick is
    /// drawn, which leaves it in an export all the same.
    pub sides: Vec<u8>,
    /// The parts of see-through sides that are drawn in place of the whole side,
    /// whose bit in `sides` is then clear.
    pub parts: Vec<Part>,
    /// How many see-through sides are drawn whole though something covers part of
    /// them, because what is left is no set of rectangles and triangles of
    /// the lattice (see [`left`]). Each such side is a pane inside a form.
    pub rough: usize,
}

impl Seen {
    /// Every side of every brick drawn whole: nothing hidden.
    pub fn every_side(bricks: &[Brick]) -> Seen {
        let sides = bricks.iter().map(|b| shape(b.shape).map_or(0, |s| s.sides)).collect();
        Seen { sides, parts: Vec::new(), rough: 0 }
    }
}

/// A piece of a see-through brick's side, drawn in place of the whole side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// The brick's place in the list.
    pub brick: u32,
    /// The side, numbered as in [`Seen::sides`].
    pub side: u8,
    /// Where the side's plane crosses its axis.
    pub plane: i32,
    /// The rectangle in that plane, across the two axes after the side's
    /// own (y and z for a side across x, z and x across y, x and y across
    /// z): low u, low v, high u, high v.
    pub rect: Rect,
    /// 4 (`WHOLE`) for the whole rectangle, or the corner of it a right
    /// triangle leaves out: bit 0 for its high u end, bit 1 for its high v
    /// end.
    pub half: u8,
}

impl Part {
    /// The part as a face of a box one microbrick deep against its plane,
    /// so that the renderer draws it as it draws any face: the box's low
    /// corner and size, and the face's corners in strip order, outward as a
    /// shape's are (see [`crate::brick::shape::Face`]).
    pub fn face(&self) -> ([i32; 3], [u16; 3], [u8; 4]) {
        let (axis, high, u, v) = axes_of(self.side);
        let (mut min, mut ext) = ([0; 3], [1; 3]);
        min[axis] = self.plane - high as i32;
        (min[u], min[v]) = (self.rect[0], self.rect[1]);
        ext[u] = (self.rect[2] - self.rect[0]) as u16;
        ext[v] = (self.rect[3] - self.rect[1]) as u16;
        let cube = shape(CUBE).expect("the cube is a shape");
        let s = cube.faces().iter().find(|f| f.side == self.side).expect("a cube has every side").strip;
        // A strip a b d c is the ring a b c d round the face. A ring less
        // one corner runs the same way round, so the triangle faces out too.
        let ring = [s[0], s[1], s[3], s[2]];
        if self.half == WHOLE {
            return (min, ext, s);
        }
        let out = (high as u8) << axis | (self.half & 1) << u | (self.half >> 1) << v;
        let [a, b, c] = match ring.iter().position(|&corner| corner == out) {
            Some(0) => [ring[1], ring[2], ring[3]],
            Some(1) => [ring[2], ring[3], ring[0]],
            Some(2) => [ring[3], ring[0], ring[1]],
            _ => [ring[0], ring[1], ring[2]],
        };
        (min, ext, [a, b, c, c])
    }
}

/// Which sides of each brick can be seen, and the parts of see-through sides
/// drawn in place of whole ones.
pub fn seen(bricks: &[Brick]) -> Seen {
    let per_side = each_side(|side| on_side(bricks, side));
    let mut out = Seen::every_side(bricks);
    for (side, found) in per_side.into_iter().enumerate() {
        for (bits, &h) in out.sides.iter_mut().zip(&found.hidden) {
            *bits &= !((h as u8) << side);
        }
        out.parts.extend(found.parts);
        out.rough += found.rough;
    }
    // The sloped faces' bit comes after the six sides' bits.
    const { assert!(SLOPE == 6) };
    out
}

/// Runs `work` for each of the six sides, on six threads where there are
/// threads.
fn each_side<T: Send>(work: impl Fn(u8) -> T + Sync) -> Vec<T> {
    #[cfg(not(target_arch = "wasm32"))]
    return std::thread::scope(|scope| {
        let work = &work;
        let threads: Vec<_> = (0..6).map(|side| scope.spawn(move || work(side))).collect();
        threads.into_iter().map(|t| t.join().expect("a side's thread panicked")).collect()
    });
    #[cfg(target_arch = "wasm32")]
    return (0..6).map(work).collect();
}

/// What is found of one side of every brick.
struct Side {
    /// Whether the side is not drawn whole: hidden, or drawn as parts.
    hidden: Vec<bool>,
    parts: Vec<Part>,
    rough: usize,
}

/// A side's face on its rectangle: the whole of it, or a right triangle
/// (`half` as in [`Part::half`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Piece {
    rect: Rect,
    half: u8,
}

/// Rectangles in planes, each kept with `T` in the square buckets it
/// touches (see the top of this file).
struct Buckets<T> {
    widths: FxHashMap<i32, i32>,
    held: FxHashMap<[i32; 3], Vec<T>>,
}

impl<T: Copy> Buckets<T> {
    /// `items` gives each rectangle's plane, the rectangle and what is kept
    /// with it. It is gone through twice, once to size the buckets, so
    /// that nothing is collected first.
    fn new<I: Iterator<Item = (i32, Rect, T)>>(items: impl Fn() -> I) -> Buckets<T> {
        // How wide each plane's buckets are: the side of a square as large
        // as its rectangles are on average.
        let mut sizes: FxHashMap<i32, (i64, i64)> = FxHashMap::default();
        for (plane, rect, _) in items() {
            let (count, area) = sizes.entry(plane).or_default();
            (*count, *area) = (*count + 1, *area + area_of(rect));
        }
        let width = |(count, area): (i64, i64)| ((area / count) as f64).sqrt() as i64;
        let widths: FxHashMap<i32, i32> =
            sizes.into_iter().map(|(plane, size)| (plane, width(size).max(NARROWEST) as i32)).collect();
        let mut held: FxHashMap<[i32; 3], Vec<T>> = FxHashMap::default();
        for (plane, rect, item) in items() {
            for ([bu, bv], _) in touched(rect, widths[&plane]) {
                held.entry([plane, bu, bv]).or_default().push(item);
            }
        }
        Buckets { widths, held }
    }

    fn width(&self, plane: i32) -> Option<i32> {
        self.widths.get(&plane).copied()
    }

    fn get(&self, plane: i32, [bu, bv]: [i32; 2]) -> Option<&[T]> {
        self.held.get(&[plane, bu, bv]).map(|items| &items[..])
    }
}

/// The buckets a rectangle touches, each with its own square.
fn touched(rect: Rect, width: i32) -> impl Iterator<Item = ([i32; 2], Rect)> {
    let along = move |a: usize| rect[a].div_euclid(width)..=(rect[a + 2] - 1).div_euclid(width);
    along(0).flat_map(move |bu| {
        along(1).map(move |bv| ([bu, bv], [bu * width, bv * width, (bu + 1) * width, (bv + 1) * width]))
    })
}

/// For each brick, whether its `side` is not drawn whole, and the parts of
/// see-through sides drawn in its place.
fn on_side(bricks: &[Brick], side: u8) -> Side {
    let (axis, high, u, v) = axes_of(side);
    // A brick's low or high side across the axis: its plane, and its
    // rectangle there.
    let face = |brick: &Brick, high: bool| {
        let (lo, hi) = (brick.min, brick.max());
        (if high { hi[axis] } else { lo[axis] }, [lo[u], lo[v], hi[u], hi[v]])
    };
    // A neighbour covers this side with its opposite side, if that is
    // whole and not see-through.
    let covers = |brick: &&Brick| {
        let whole = shape(brick.shape).is_some_and(|s| s.full_sides >> (side ^ 1) & 1 == 1);
        whole && !brick.seen_through()
    };
    let covering = || {
        bricks.iter().filter(covers).map(|brick| {
            let (plane, rect) = face(brick, !high);
            (plane, rect, rect)
        })
    };
    let solid = Buckets::new(covering);
    let mut hidden: Vec<bool> = bricks
        .iter()
        .map(|brick| {
            let (plane, rect) = face(brick, high);
            solid.width(plane).is_some_and(|width| {
                touched(rect, width).all(|(key, square)| {
                    let near = solid.get(plane, key);
                    near.is_some_and(|near| covered(meet(rect, square), near))
                })
            })
        })
        .collect();
    let mut found = Side { hidden: Vec::new(), parts: Vec::new(), rough: 0 };

    // See-through sides not hidden already, and what touches them: the side
    // of each brick against them, solid or see-through, whole or a triangle. The
    // whole solid sides are in `solid` already. The rest are put in
    // buckets of their own: a solid brick's in a plane some of those
    // see-through sides are in, and a see-through brick's in a plane where
    // some are of its own kind. In a landscape whose turf is glass of many
    // colours, that
    // leaves most out.
    let open = |&i: &usize| {
        let brick = &bricks[i];
        !hidden[i] && brick.seen_through() && half_on(brick, side).is_some()
    };
    let through: Vec<usize> = (0..bricks.len()).filter(open).collect();
    if !through.is_empty() {
        let planes: FxHashSet<i32> = through.iter().map(|&i| face(&bricks[i], high).0).collect();
        let kinds: FxHashSet<(i32, u64)> = through
            .iter()
            .map(|&i| (face(&bricks[i], high).0, bricks[i].kind_seen_through().unwrap_or(0)))
            .collect();
        let against = || {
            bricks.iter().enumerate().filter_map(|(i, brick)| {
                let (plane, rect) = face(brick, !high);
                let wanted = match brick.kind_seen_through() {
                    Some(kind) => kinds.contains(&(plane, kind)),
                    None => planes.contains(&plane) && !covers(&brick),
                };
                let half = half_on(brick, side ^ 1).filter(|_| wanted)?;
                Some((plane, rect, (Piece { rect, half }, i as u32)))
            })
        };
        let near = Buckets::new(against);
        for i in through {
            let brick = &bricks[i];
            let (plane, rect) = face(brick, high);
            let half = half_on(brick, side).expect("a see-through brick with a face on the side");
            let meets = |piece: &Rect| area_of(meet(*piece, rect)) > 0;
            let solids = solid.width(plane).into_iter().flat_map(|width| {
                let found = touched(rect, width).filter_map(|(key, _)| solid.get(plane, key));
                found.flatten().filter(|r| meets(r)).map(|&rect| Piece { rect, half: WHOLE })
            });
            let touching = |&&(piece, j): &&(Piece, u32)| {
                let other = &bricks[j as usize];
                meets(&piece.rect) && (!other.seen_through() || brick.one_kind_seen_through(other))
            };
            let others = near.width(plane).into_iter().flat_map(|width| {
                let found = touched(rect, width).filter_map(|(key, _)| near.get(plane, key));
                found.flat_map(|items| items.iter().filter(touching).map(|&(piece, _)| piece))
            });
            let mut pieces: Vec<Piece> = solids.chain(others).collect();
            if pieces.is_empty() {
                continue;
            }
            pieces.sort_unstable();
            pieces.dedup();
            let mut remains = Remains { parts: Vec::new(), rough: false };
            let left = left(rect, Piece { rect, half }, &pieces, &mut remains);
            found.rough += (remains.rough || left.is_err()) as usize;
            match left {
                Ok(Left::All) | Err(Rough) => {},
                Ok(Left::Nothing) => hidden[i] = true,
                Ok(Left::Some) => {
                    hidden[i] = true;
                    found.parts.extend(remains.parts.into_iter().map(|Piece { rect, half }| Part {
                        brick: i as u32,
                        side,
                        plane,
                        rect,
                        half,
                    }));
                },
            }
        }
    }
    found.hidden = hidden;
    found
}

/// A brick's face on `side`, as a [`Piece::half`]: [`WHOLE`], the corner a
/// triangle leaves out, or `None` if it has no face there.
///
/// Every brick against a see-through side asks this, so it is looked up in a
/// table of every mask and side, made once, and not worked out each time.
fn half_on(brick: &Brick, side: u8) -> Option<u8> {
    static TABLE: OnceLock<Box<[[Option<u8>; 6]; 256]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = Box::new([[None; 6]; 256]);
        for (mask, sides) in table.iter_mut().enumerate() {
            for (side, half) in sides.iter_mut().enumerate() {
                *half = shape(mask as u8).and_then(|shape| {
                    let face = shape.faces().iter().find(|f| f.side == side as u8)?;
                    if face.full {
                        return Some(WHOLE);
                    }
                    let (axis, high, u, v) = axes_of(side as u8);
                    let mut on_side = (0..8u8).filter(|c| c >> axis & 1 == high as u8);
                    let out = on_side.find(|c| !face.strip.contains(c))?;
                    Some(out >> u & 1 | (out >> v & 1) << 1)
                });
            }
        }
        table
    });
    table[brick.shape as usize][side as usize]
}

fn area_of(rect: Rect) -> i64 {
    (rect[2] - rect[0]).max(0) as i64 * (rect[3] - rect[1]).max(0) as i64
}

/// The part of two rectangles that is in both: of no area if they are
/// apart.
fn meet(a: Rect, b: Rect) -> Rect {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// Whether rectangles cover the whole of `rect` between them.
///
/// If one of them covers it, they do. If not, it is cut in two along an
/// edge of one that crosses it, and they must cover both halves. Bricks
/// that overlap, as two forms set into each other do, are no trouble: no
/// areas are added up.
fn covered(rect: Rect, rects: &[Rect]) -> bool {
    // The parts of them inside it, looked at where they are needed and
    // kept nowhere: every side of every brick asks this, and a list made
    // at each cut cost more than going through the few near rectangles
    // again.
    let within = rects.iter().map(|other| meet(rect, *other)).filter(|part| area_of(*part) > 0);
    if within.clone().any(|part| part == rect) {
        return true;
    }
    // A part that is not the whole has an edge inside it. Each half is
    // inside `rect`, so the parts inside it are found among `rects` alike.
    crossing(rect, within).is_some_and(|cut| {
        let [low, high] = split(rect, cut);
        covered(low, rects) && covered(high, rects)
    })
}

/// An edge of one of `rects` that crosses `rect`, as an axis (0 for u, 1
/// for v) and a place: where `rect` can be cut so that each half has less
/// of that rectangle's edge inside it.
fn crossing(rect: Rect, rects: impl Iterator<Item = Rect>) -> Option<(usize, i32)> {
    let edges = rects.flat_map(|r| [(0, r[0]), (1, r[1]), (0, r[2]), (1, r[3])]);
    edges.into_iter().find(|&(a, at)| rect[a] < at && at < rect[a + 2])
}

/// `rect` cut in two across axis `a` at `at`: the low half, then the high.
fn split(rect: Rect, (a, at): (usize, i32)) -> [Rect; 2] {
    let (mut low, mut high) = (rect, rect);
    (low[a + 2], high[a]) = (at, at);
    [low, high]
}

/// What is left of a side on a rectangle once the pieces against it are
/// taken away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Left {
    /// Nothing: it is covered, or the side has nothing there.
    Nothing,
    /// The whole of the side there: nothing covers any of it.
    All,
    /// Some of it, given as parts.
    Some,
}

/// What is left can't be given as parts at all, and the side is drawn
/// whole: its triangle's own edge crosses a rectangle off the lattice, or
/// it would take more than [`MOST_PARTS`].
struct Rough;

/// How a piece lies on a rectangle inside its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Full,
    Empty,
    /// The right triangle of the rectangle that leaves out this corner.
    Half(u8),
    /// The piece's long edge crosses the rectangle other than corner to
    /// corner.
    Cut,
}

/// How `piece` lies on `rect`, which is inside the piece's rectangle.
///
/// A triangle that leaves out corner m holds the points on the far side of
/// its long edge from m. With a and b a point's distances from m along u
/// and v, and w and h the rectangle's sides, that is a/w + b/h >= 1, worked
/// in whole numbers as a h + b w - w h >= 0, so that a corner on the edge
/// is known exactly.
fn on(piece: Piece, rect: Rect) -> On {
    if piece.half == WHOLE {
        return On::Full;
    }
    let [u0, v0, u1, v1] = piece.rect.map(i64::from);
    let (w, h) = (u1 - u0, v1 - v0);
    let past = |c: usize| {
        let (x, y) = (rect[if c & 1 == 1 { 2 } else { 0 }] as i64, rect[if c & 2 == 2 { 3 } else { 1 }] as i64);
        let a = if piece.half & 1 == 1 { u1 - x } else { x - u0 };
        let b = if piece.half & 2 == 2 { v1 - y } else { y - v0 };
        a * h + b * w - w * h
    };
    let at = [0, 1, 2, 3].map(past);
    if at.iter().all(|&p| p >= 0) {
        return On::Full;
    }
    if at.iter().all(|&p| p <= 0) {
        return On::Empty;
    }
    // The edge runs corner to corner where two opposite corners are on it
    // and the other two either side of it.
    let half = (0..4).find(|&c| at[c] < 0 && at[c ^ 3] > 0 && at[c ^ 1] == 0 && at[c ^ 2] == 0);
    half.map_or(On::Cut, |c| On::Half(c as u8))
}

/// A line across `rect` at which `piece`'s long edge meets the lattice: as
/// an axis (0 for u, 1 for v) and a place. The edge of a triangle w by h
/// passes through a corner of the lattice every w/g along u and h/g along
/// v, g being their greatest common divisor, so cut along those lines its
/// rectangle is g by g smaller ones, and the edge runs corner to corner
/// through those it crosses. `None` if no such line crosses `rect`.
fn on_lattice(piece: Piece, rect: Rect) -> Option<(usize, i32)> {
    let size = [piece.rect[2] - piece.rect[0], piece.rect[3] - piece.rect[1]];
    let g = crate::geometry::gcd(size[0] as i64, size[1] as i64) as i32;
    (0..2).find_map(|a| {
        let step = size[a] / g;
        let at = piece.rect[a] + ((rect[a] - piece.rect[a]).div_euclid(step) + 1) * step;
        (at < rect[a + 2]).then_some((a, at))
    })
}

/// What is left of a side as parts, as [`left`] finds it.
struct Remains {
    parts: Vec<Piece>,
    /// Whether some of it is drawn though covered: where what is left is
    /// not a rectangle or a half of one on the lattice, the side's face is
    /// drawn there as it is.
    rough: bool,
}

/// What is left of `side` on `rect`, a rectangle inside the side's own, once
/// `pieces` are taken away; the parts of what is left are added to `remains`
/// unless it is [`Left::All`] or [`Left::Nothing`].
///
/// As [`covered`] does, it cuts `rect` along an edge of a piece that
/// crosses it, until every piece holds the whole of it. There each piece is
/// the whole rectangle, nothing of it, or one of its halves on a diagonal;
/// a piece whose long edge cuts it otherwise is cut along the lattice its
/// edge passes through ([`on_lattice`]). Two halves that are left, or two
/// that are all, are put back together, so a side keeps as few parts as
/// the pieces against it allow. Where what is left is none of these, the
/// side there is left as it is, a little pane inside the form, and the
/// side is counted rough.
fn left(rect: Rect, side: Piece, pieces: &[Piece], remains: &mut Remains) -> Result<Left, Rough> {
    let mine = on(side, rect);
    if mine == On::Empty {
        return Ok(Left::Nothing);
    }
    let here: Vec<Piece> = pieces.iter().copied().filter(|p| area_of(meet(p.rect, rect)) > 0).collect();
    if here.is_empty() {
        return Ok(Left::All);
    }
    if let Some(cut) = crossing(rect, here.iter().map(|p| p.rect)) {
        return both(rect, cut, side, &here, remains);
    }
    // Every piece now holds the whole of `rect`. Bit m of `halves` is set
    // where one holds the half that leaves out corner m.
    let (mut halves, mut crossed) = (0u8, None);
    for &piece in &here {
        match on(piece, rect) {
            On::Full => return Ok(Left::Nothing),
            On::Empty => {},
            On::Half(m) => halves |= 1 << m,
            On::Cut => crossed = crossed.or(Some(piece)),
        }
    }
    if let Some(piece) = crossed {
        return match on_lattice(piece, rect) {
            Some(cut) => both(rect, cut, side, &here, remains),
            None => rough(remains),
        };
    }
    let mine = match mine {
        On::Full => WHOLE,
        On::Half(m) => m,
        _ => return both(rect, on_lattice(side, rect).ok_or(Rough)?, side, &here, remains),
    };
    // The two halves on one diagonal are the whole rectangle.
    if halves & 0b1001 == 0b1001 || halves & 0b0110 == 0b0110 {
        return Ok(Left::Nothing);
    }
    if mine == WHOLE {
        // The half leaving out m covers all but the half leaving out the
        // corner opposite m.
        return match halves.count_ones() {
            0 => Ok(Left::All),
            1 => add(remains, rect, halves.trailing_zeros() as u8 ^ 3).map(|_| Left::Some),
            _ => rough(remains),
        };
    }
    // The side is a half itself: the same half covers it, the other half
    // on its diagonal misses it, and a half on the other diagonal covers
    // part of it.
    if halves >> mine & 1 == 1 {
        return Ok(Left::Nothing);
    }
    match halves & !(1 << (mine ^ 3)) {
        0 => Ok(Left::All),
        _ => rough(remains),
    }
}

/// The side left as it is on a rectangle where what is left of it is not
/// on the lattice (see [`left`]).
fn rough(remains: &mut Remains) -> Result<Left, Rough> {
    remains.rough = true;
    Ok(Left::All)
}

/// [`left`] on the two halves of `rect` cut across axis `a` at `at`, put
/// together.
fn both(rect: Rect, cut: (usize, i32), side: Piece, pieces: &[Piece], remains: &mut Remains) -> Result<Left, Rough> {
    let [low, high] = split(rect, cut);
    let found = [(low, left(low, side, pieces, remains)?), (high, left(high, side, pieces, remains)?)];
    match found.map(|(_, left)| left) {
        [Left::Nothing, Left::Nothing] => Ok(Left::Nothing),
        [Left::All, Left::All] => Ok(Left::All),
        _ => {
            for (rect, _) in found.iter().filter(|(_, left)| *left == Left::All) {
                whole(*rect, side, remains)?;
            }
            Ok(Left::Some)
        },
    }
}

/// The whole of `side` on `rect` as parts.
fn whole(rect: Rect, side: Piece, remains: &mut Remains) -> Result<(), Rough> {
    match on(side, rect) {
        On::Full => add(remains, rect, WHOLE),
        On::Half(m) => add(remains, rect, m),
        On::Empty => Ok(()),
        On::Cut => {
            let [low, high] = split(rect, on_lattice(side, rect).ok_or(Rough)?);
            whole(low, side, remains)?;
            whole(high, side, remains)
        },
    }
}

fn add(remains: &mut Remains, rect: Rect, half: u8) -> Result<(), Rough> {
    if remains.parts.len() >= MOST_PARTS {
        return Err(Rough);
    }
    remains.parts.push(Piece { rect, half });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brick::shape::CUBE;
    use crate::brick::{GLASS, GLOW, HOLOGRAM, TRANSLUCENT_PLASTIC};

    fn cube(min: [i32; 3], ext: [u16; 3]) -> Brick {
        Brick { min, ext, shape: CUBE, material: 0, colour: [200, 200, 200, 255] }
    }

    fn glass(brick: Brick) -> Brick {
        Brick { material: GLASS, colour: [0, 0, 255, 100], ..brick }
    }

    #[test]
    fn a_lone_brick_shows_every_side() {
        assert_eq!(seen(&[cube([-40, 3, 100], [33, 2, 17])]).sides, [0x3f]);
    }

    /// A solid block of unit cubes, checked against the plain rule: a side is
    /// seen exactly when the cell beyond it is empty.
    #[test]
    fn a_block_of_cubes_shows_only_its_surface() {
        let (nx, ny, nz) = (19, 18, 17);
        let mut bricks = Vec::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    bricks.push(cube([x - 7, y - 20, z + 9], [1; 3]));
                }
            }
        }
        for (brick, bits) in bricks.iter().zip(seen(&bricks).sides) {
            let [x, y, z] = [brick.min[0] + 7, brick.min[1] + 20, brick.min[2] - 9];
            let expected = [x == 0, x == nx - 1, y == 0, y == ny - 1, z == 0, z == nz - 1]
                .iter()
                .enumerate()
                .fold(0, |bits, (s, &edge)| bits | (edge as u8) << s);
            assert_eq!(bits, expected, "{:?}", brick.min);
        }
    }

    #[test]
    fn a_large_side_needs_all_of_it_covered() {
        // A 40 x 40 slab under two bricks that cover its top but for one
        // cell: the top is seen. With the gap filled it is hidden.
        let slab = cube([-5, -5, 0], [40, 40, 2]);
        let most = [cube([-5, -5, 2], [40, 39, 1]), cube([-5, 34, 2], [39, 1, 1])];
        let gap = cube([34, 34, 2], [1, 1, 1]);
        assert_eq!(seen(&[slab, most[0], most[1]]).sides[0] >> 5 & 1, 1);
        assert_eq!(seen(&[slab, most[0], most[1], gap]).sides[0] >> 5 & 1, 0);
    }

    /// Random bricks of every size, set into each other as they fall,
    /// checked against the plain rule: a side is hidden exactly when every
    /// cell beyond it is the first of some other brick.
    #[test]
    fn sides_are_hidden_as_the_plain_rule_says() {
        // https://en.wikipedia.org/wiki/Linear_congruential_generator
        let mut state = 12345u64;
        let mut random = |below: u64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) % below
        };
        for _ in 0..40 {
            let bricks: Vec<Brick> = (0..30)
                .map(|_| {
                    let min = [0; 3].map(|_| random(40) as i32 - 20);
                    cube(min, [0; 3].map(|_| 1 + random(24) as u16))
                })
                .collect();
            // Whether a cell is the first of some other brick behind the
            // side: in it, and against its side that faces this one.
            let holds = |p: [i32; 3], but: usize, axis: usize, high: bool| {
                let within = |b: &Brick| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]);
                let against = |b: &Brick| {
                    if high {
                        b.min[axis] == p[axis]
                    } else {
                        b.max()[axis] == p[axis] + 1
                    }
                };
                bricks.iter().enumerate().any(|(i, b)| i != but && within(b) && against(b))
            };
            let found = seen(&bricks);
            assert!(found.parts.is_empty() && found.rough == 0, "nothing see-through, no parts");
            for (i, (brick, bits)) in bricks.iter().zip(found.sides).enumerate() {
                for side in 0..6u8 {
                    let (axis, high, _, _) = axes_of(side);
                    let (mut lo, mut hi) = (brick.min, brick.max());
                    (lo[axis], hi[axis]) = if high { (hi[axis], hi[axis] + 1) } else { (lo[axis] - 1, lo[axis]) };
                    let cells = (lo[0]..hi[0])
                        .flat_map(|x| (lo[1]..hi[1]).flat_map(move |y| (lo[2]..hi[2]).map(move |z| [x, y, z])));
                    let hidden = cells.into_iter().all(|cell| holds(cell, i, axis, high));
                    assert_eq!(bits >> side & 1 == 0, hidden, "brick {i} side {side}");
                }
            }
        }
    }

    #[test]
    fn slopes_and_glass_cover_nothing() {
        let floor = cube([0, 0, 0], [4, 4, 1]);
        // A ramp's sloped side faces +x and +y; set against a wall there, it
        // hides none of the wall.
        let ramp = Brick { shape: 0x77, ..cube([0, 0, 1], [1, 1, 1]) };
        let wall = cube([1, 0, 1], [1, 1, 1]);
        let bits = seen(&[floor, ramp, wall]).sides;
        assert_eq!(bits[1] >> SLOPE & 1, 1, "the slope is always seen");
        assert_eq!(bits[2] & 1, 1, "the wall's low x side, behind the slope");
        assert_eq!(bits[1] >> 4 & 1, 0, "the ramp's underside, on the floor");

        // A tetrahedron's underside is a triangle: half of the floor's top
        // under it can still be seen.
        let tet = Brick { shape: 0x17, ..cube([0, 0, 1], [4, 4, 4]) };
        assert_eq!(seen(&[floor, tet]).sides[0] >> 5 & 1, 1, "the floor's top, under a triangle");

        let pane = glass(cube([0, 0, 1], [4, 4, 1]));
        let bits = seen(&[floor, pane]).sides;
        assert_eq!(bits[0] >> 5 & 1, 1, "the floor's top, under glass");
        assert_eq!(bits[1] >> 4 & 1, 0, "the glass's underside, on the floor");
        // A glowing brick keeps its intensity in its alpha, and is solid.
        let glow = Brick { material: GLOW, ..pane };
        assert_eq!(seen(&[floor, glow]).sides[0] >> 5 & 1, 0, "the floor's top, under glow");
        // A hologram is seen through at every intensity, alpha 255 too.
        let hologram = Brick { material: HOLOGRAM, colour: [9, 9, 9, 255], ..pane };
        let bits = seen(&[floor, hologram]).sides;
        assert_eq!(bits[0] >> 5 & 1, 1, "the floor's top, under a hologram");
        assert_eq!(bits[1] >> 4 & 1, 0, "the hologram's underside, on the floor");
    }

    /// Two blocks seen through side by side: of one kind, the sides between
    /// them are hidden; of another colour, another intensity or another
    /// material, both are kept, a pane of each. Every material seen through
    /// keeps this one rule, a hologram as glass.
    #[test]
    fn a_see_through_brick_hides_only_its_own_kind() {
        let between = |a: Brick, b: Brick| {
            let bits = seen(&[a, b]).sides;
            (bits[0] >> 1 & 1, bits[1] & 1)
        };
        for material in [GLASS, TRANSLUCENT_PLASTIC, HOLOGRAM] {
            let a = Brick { material, ..glass(cube([0, 0, 0], [4, 4, 4])) };
            let b = Brick { min: [4, 0, 0], ..a };
            assert_eq!(between(a, b), (0, 0), "one kind of material {material}");
            let other = if material == GLASS { TRANSLUCENT_PLASTIC } else { GLASS };
            let others = [
                Brick { colour: [255, 0, 0, 100], ..b },
                Brick { colour: [0, 0, 255, 101], ..b },
                Brick { material: other, ..b },
            ];
            for other in others {
                assert_eq!(between(a, other), (1, 1), "{a:?} beside {other:?}");
            }
        }
    }

    /// The user's checker case: a square side with a triangle against half
    /// of it keeps the other half as a part, and the triangle is hidden.
    #[test]
    fn a_triangle_against_half_a_square_leaves_the_other_half() {
        let block = glass(cube([0, 0, 0], [6, 4, 2]));
        // A ramp on top whose underside is the triangle leaving out the
        // high x, high y corner of the block's top.
        let ramp = Brick { shape: 0x77, ..glass(cube([0, 0, 2], [6, 4, 3])) };
        let found = seen(&[block, ramp]);
        assert_eq!(found.sides[0] >> 5 & 1, 0, "the block's top is not drawn whole");
        assert_eq!(found.sides[1] >> 4 & 1, 0, "the ramp's underside is hidden");
        let part = Part { brick: 0, side: 5, plane: 2, rect: [0, 0, 6, 4], half: 0 };
        assert_eq!(found.parts, [part], "the other half: the one leaving out the low corner");
        // Its face: the corners of the top at high x, high y and both
        // between, anticlockwise from above.
        let (min, ext, strip) = part.face();
        assert_eq!((min, ext), ([0, 0, 1], [6, 4, 1]));
        assert_eq!(strip, [5, 7, 6, 6]);
    }

    /// The forms a user is likely to make see-through, each checked on many
    /// points of its sides: a point is drawn exactly once if nothing of its
    /// own kind, nor anything solid, is just beyond it, and not at all if
    /// something is. So the drawn faces are the form's surface and nothing
    /// inside it, with no pane drawn twice. Only a side counted rough may
    /// draw a point inside, and on the forms that have such sides they are
    /// a small share of the surface.
    #[test]
    fn a_see_through_form_is_drawn_as_one_shell() {
        use crate::form::Form;
        let form = |key: &str, settings: &[(&str, i64)]| {
            let mut form = Form::new(key).expect("a form");
            for (name, value) in settings {
                let i = form.settings().iter().position(|s| s.key == *name).expect("a setting");
                form.set(i, *value);
            }
            form.settle();
            let mut bricks = form.bricks([200, 220, 240, 127]);
            bricks.iter_mut().for_each(|brick| brick.material = GLASS);
            bricks
        };
        let mut sphere = form("sphere", &[("width", 40), ("depth", 40), ("height", 40)]);
        // A solid cube inside, which the glass against it does not draw.
        sphere.push(cube([-6, -6, 14], [12, 12, 12]));
        // A hologram, seen through at full alpha, is drawn as one shell too.
        let mut hologram = sphere.clone();
        for brick in hologram.iter_mut().filter(|brick| brick.material == GLASS) {
            (brick.material, brick.colour[3]) = (HOLOGRAM, 255);
        }
        // Each form, and the most of its sides' points that may be drawn
        // inside it, in thousandths.
        let scenes = [
            ("sphere", sphere, 0),
            ("hologram sphere", hologram, 0),
            ("ellipsoid", form("sphere", &[("width", 60), ("depth", 40), ("height", 26)]), 0),
            ("arch", form("arch", &[("profile", 1)]), 0),
            ("torus", form("torus", &[]), 0),
            ("cone", form("cone", &[("width", 40), ("depth", 40), ("height", 40)]), 20),
        ];
        for (name, bricks, most) in scenes {
            let found = seen(&bricks);
            let (points, inside) = shell_is_drawn(name, &bricks, &found);
            assert_eq!(inside == 0, found.rough == 0, "{name}: {inside} points inside");
            assert!(inside * 1000 <= points * most, "{name}: {inside} of {points} points inside");
        }
    }

    /// Checks that `found` draws the surface of the see-through bricks in
    /// `bricks`, as [`a_see_through_form_is_drawn_as_one_shell`] says, and gives how many
    /// points it looked at and how many of them are drawn inside.
    fn shell_is_drawn(name: &str, bricks: &[Brick], found: &Seen) -> (usize, usize) {
        // Points are taken in units of a prime fraction of a microbrick, at
        // odd places, so that none falls on an edge of a face.
        const FINE: i64 = 101;
        const SPOTS: [i64; 3] = [17, 53, 88];
        // How much finer the step beyond a side is than those units: small
        // enough not to pass a slope that meets the side, and enough to
        // keep `Shape::holds` far inside an i64.
        const NUDGE: i64 = 64;
        let (mut points, mut inside_drawn) = (0, 0);
        for (i, brick) in bricks.iter().enumerate().filter(|(_, b)| b.seen_through()) {
            for side in 0..6u8 {
                let Some(half) = half_on(brick, side) else { continue };
                let (axis, high, u, v) = axes_of(side);
                let plane = if high { brick.max()[axis] } else { brick.min[axis] };
                let rect = [brick.min[u], brick.min[v], brick.max()[u], brick.max()[v]];
                let cells = (rect[0]..rect[2]).flat_map(|x| (rect[1]..rect[3]).map(move |y| (x, y)));
                let spots = SPOTS.iter().flat_map(|&a| SPOTS.iter().map(move |&b| (a, b)));
                let spots: Vec<(i64, i64)> = spots.collect();
                for (x, y) in cells {
                    for &(a, b) in &spots {
                        let at = (x as i64 * FINE + a, y as i64 * FINE + b);
                        if !holds(Piece { rect, half }, FINE, at) {
                            continue;
                        }
                        points += 1;
                        let mut p = [0; 3];
                        p[axis] = plane as i64 * FINE * NUDGE + if high { 1 } else { -1 };
                        (p[u], p[v]) = (at.0 * NUDGE, at.1 * NUDGE);
                        let beyond = bricks.iter().enumerate().any(|(j, other)| {
                            let kind = !other.seen_through() || brick.one_kind_seen_through(other);
                            j != i && kind && inside(other, FINE * NUDGE, p)
                        });
                        let parts = found.parts.iter().filter(|part| {
                            let piece = Piece { rect: part.rect, half: part.half };
                            part.brick == i as u32 && part.side == side && holds(piece, FINE, at)
                        });
                        let drawn = (found.sides[i] >> side & 1) as usize + parts.count();
                        let at = format!("{name}: brick {i} side {side} at {at:?}");
                        assert!(drawn <= 1, "{at}: drawn {drawn} times");
                        assert!(beyond || drawn == 1, "{at}: open but not drawn");
                        inside_drawn += (beyond && drawn == 1) as usize;
                    }
                }
            }
        }
        assert!(points > 1000, "{name}: {points} points");
        (points, inside_drawn)
    }

    /// Whether a point, in units of 1/`fine` microbrick, is in `piece`.
    fn holds(piece: Piece, fine: i64, (x, y): (i64, i64)) -> bool {
        let [u0, v0, u1, v1] = piece.rect.map(|c| c as i64 * fine);
        if x <= u0 || x >= u1 || y <= v0 || y >= v1 {
            return false;
        }
        if piece.half == WHOLE {
            return true;
        }
        let (w, h) = (u1 - u0, v1 - v0);
        let a = if piece.half & 1 == 1 { u1 - x } else { x - u0 };
        let b = if piece.half & 2 == 2 { v1 - y } else { y - v0 };
        a * h + b * w > w * h
    }

    /// Whether a point, in units of 1/`fine` microbrick, is inside a brick.
    fn inside(brick: &Brick, fine: i64, p: [i64; 3]) -> bool {
        let low = brick.min.map(|c| c as i64 * fine);
        let ext = brick.ext.map(|e| e as i64 * fine);
        let local = [0, 1, 2].map(|a| p[a] - low[a]);
        (0..3).all(|a| local[a] > 0 && local[a] < ext[a]) && shape(brick.shape).is_some_and(|s| s.holds(ext, local))
    }
}
