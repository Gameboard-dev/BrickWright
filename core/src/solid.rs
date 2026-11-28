//! From a form's exact description to its bricks: the one path every form
//! takes.
//!
//! A form describes itself as slabs. A slab is a flat region with a depth: a
//! floor is a rectangle one slab deep, a ring is a disc less a disc. The path
//! from there is the same for all of them:
//!
//! 1. each slab's region is laid on the lattice once ([`crate::quantise`]);
//! 2. each cell and ramp of it is given the slab's depth, which makes a brick;
//! 3. bricks that are one above another through the depth are joined
//!    ([`crate::merge`]). Across a slab's plane nothing is joined here:
//!    step 1 has already laid the plane in the fewest, largest pieces, and
//!    with the region's own symmetry.

use crate::merge::{along, LONGEST};
use crate::quantise::{quantise, Piece};
use crate::region::Region;
use crate::Brick;

/// A flat region with a depth.
#[derive(Clone, Debug, PartialEq)]
pub struct Slab {
    pub region: Region,
    /// The axis the depth runs along: 0, 1 or 2. The region's own two axes
    /// are the other two, in order (see [`plane_axes`]).
    pub axis: usize,
    /// The depth: from this cell to before that one, along `axis`.
    pub from: i32,
    pub to: i32,
    pub colour: [u8; 4],
}

/// A frame set in another: where its origin is, and where its three axes
/// point, each a length of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

impl Frame {
    /// The frame turned by one of the game's orientations, about the
    /// origin of the frame it is set in.
    pub fn turned(self, quarter: u8) -> Frame {
        let turn = crate::shape::ORIENTATIONS[quarter as usize % 24];
        let turned = |v: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|i| {
                let along = v[turn.axis[i] as usize];
                if turn.flip >> i & 1 == 1 {
                    -along
                } else {
                    along
                }
            })
        };
        Frame { at: turned(self.at), axes: self.axes.map(turned) }
    }

    /// The frame seen across the plane where coordinate `axis` is half of
    /// `twice`. A mirror image of a frame is no turn of it, so its own x
    /// axis is pointed the other way as well, which makes it one: what
    /// stands in the frame must then be mirrored along its own x.
    pub fn across(self, axis: usize, twice: i32) -> Frame {
        let image = |mut v: [f32; 3]| {
            v[axis] = -v[axis];
            v
        };
        let mut at = self.at;
        at[axis] = twice as f32 - at[axis];
        let [x, y, z] = self.axes.map(image);
        Frame { at, axes: [x.map(|c| -c), y, z] }
    }
}

/// A part of a form that stands on a grid of its own, set in the form's
/// frame at any angle: a face that no brick of the form's grid lies in.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub frame: Frame,
    /// What stands in the frame. Parts of its own are not looked at.
    pub solid: Solid,
}

/// What a form is made of. Most forms are slabs: an outline with a depth,
/// laid on the lattice here. A form the game has the very bricks for, as a
/// pyramid is hips and ramps, gives those bricks as they are. A form with
/// faces at angles the lattice has not, as a pyramid on a triangle has,
/// gives each as a part on a grid of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub slabs: Vec<Slab>,
    pub bricks: Vec<Brick>,
    pub parts: Vec<Part>,
    /// The solid's box, where it has parts: they are at angles, so the
    /// form says what box it fills.
    pub reach: Option<([i32; 3], [i32; 3])>,
}

impl Solid {
    /// A solid of slabs alone.
    pub fn of(slabs: Vec<Slab>) -> Solid {
        Solid { slabs, ..Solid::default() }
    }

    /// The box round the solid: its low corner and its high one.
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        if let Some(reach) = self.reach {
            return reach;
        }
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut reach = |axis: usize, from: i32, to: i32| {
            (low[axis], high[axis]) = (low[axis].min(from), high[axis].max(to));
        };
        for slab in &self.slabs {
            let (u, v) = plane_axes(slab.axis);
            let (from, to) = slab.region.bounds();
            reach(u, from[0], to[0]);
            reach(v, from[1], to[1]);
            reach(slab.axis, slab.from, slab.to);
        }
        for brick in &self.bricks {
            (0..3).for_each(|axis| reach(axis, brick.min[axis], brick.max()[axis]));
        }
        (low, high)
    }

    /// Whether the solid can be made its own mirror image across the plane
    /// where coordinate `axis` is half of `twice`. Slabs always can: their
    /// outlines are mirrored before they are laid. A brick that lies
    /// across the plane cannot be cut in two, so it must be its own image.
    /// A part at an angle cannot be cut along the plane at all.
    pub fn mirrors(&self, axis: usize, twice: i32) -> bool {
        let crosses = |b: &&Brick| 2 * b.min[axis] < twice && 2 * b.max()[axis] > twice;
        self.parts.is_empty()
            && self.bricks.iter().filter(crosses).all(|b| b.across(axis, twice) == *b)
    }
}

/// The two axes of the plane across `axis`, in order: y and z across x, x
/// and z across y, x and y across z.
pub const fn plane_axes(axis: usize) -> (usize, usize) {
    [(1, 2), (0, 2), (0, 1)][axis]
}

/// A block cut out of a form: along each of x, y and z, from one share of
/// the form's size to another, in [`crate::form::PARTS`]. From 0 to all
/// the parts is the whole form that way, so a block that is from half
/// the parts to all of them along z, and the whole form along x and y, is
/// its upper half, and one that is so along x and y is a quarter of it.
/// The box the shares are of is the form's with nothing cut out of it. A
/// block that is nothing along an axis, as one of all noughts, cuts
/// nothing: it is a place for a cut not yet made.
pub type Block = [[i64; 2]; 3];

/// A block as a box of the lattice: the planes it lies between along each
/// axis.
pub type Hole = [[i32; 2]; 3];

/// The blocks that take something away, as boxes of the lattice within
/// the box from `low` to `high`.
pub fn holes(low: [i32; 3], high: [i32; 3], blocks: &[Block]) -> Vec<Hole> {
    use crate::form::PARTS;
    let hole = |block: &Block| -> Hole {
        std::array::from_fn(|axis| {
            let size = (high[axis] - low[axis]) as i64;
            block[axis].map(|share| low[axis] + ((2 * share * size + PARTS) / (2 * PARTS)) as i32)
        })
    };
    let open = |hole: &Hole| hole.iter().all(|[from, to]| to > from);
    // A block that is the whole form would leave nothing: it cuts nothing,
    // as a form settled would have it.
    let set = |block: &&Block| **block != [[0, PARTS]; 3];
    blocks.iter().filter(set).map(hole).filter(open).collect()
}

/// Bricks with what is in the holes cut out of them. A cube is cut
/// through, and so is any brick across an axis it runs straight along. A
/// sloped brick cut any other way would leave a shape no brick has: it is
/// kept whole if its middle is out of the hole, and left out if not. So
/// whoever makes the bricks puts their edges where the cuts are to be,
/// where it can.
pub fn trimmed(bricks: Vec<Brick>, holes: &[Hole]) -> Vec<Brick> {
    let less = |brick: Brick, hole: &Hole| -> Vec<Brick> {
        let ends = |brick: &Brick, axis: usize| (brick.min[axis], brick.max()[axis]);
        let clear = |axis: usize| {
            ends(&brick, axis).1 <= hole[axis][0] || ends(&brick, axis).0 >= hole[axis][1]
        };
        // Along an axis it cannot be cut across, it is in the hole or out
        // of it by its middle.
        let whole = |axis: usize| {
            let (from, to) = ends(&brick, axis);
            let sticks_out = from < hole[axis][0] || to > hole[axis][1];
            let middle = (from + to).div_euclid(2);
            !crate::shape::runs_along(brick.shape, axis)
                && sticks_out
                && !(hole[axis][0]..hole[axis][1]).contains(&middle)
        };
        if (0..3).any(|axis| clear(axis) || whole(axis)) {
            return vec![brick];
        }
        // What is left of it: the parts past the hole along each axis in
        // turn, each cut off what is still to be looked at.
        let (mut kept, mut rest) = (Vec::new(), brick);
        for axis in (0..3).filter(|axis| crate::shape::runs_along(brick.shape, *axis)) {
            let (from, to) = ends(&rest, axis);
            let part = |from: i32, to: i32| {
                let mut part = rest;
                (part.min[axis], part.ext[axis]) = (from, (to - from) as u16);
                part
            };
            let (low, high) = (hole[axis][0].max(from), hole[axis][1].min(to));
            kept.extend((from < low).then(|| part(from, low)));
            kept.extend((to > high).then(|| part(high, to)));
            rest = part(low, high);
        }
        kept
    };
    holes.iter().fold(bricks, |bricks, hole| {
        bricks.into_iter().flat_map(|brick| less(brick, hole)).collect()
    })
}

/// A solid with blocks cut out of it. A slab that a block reaches into is
/// made into slabs: those of its depth that are clear of the block, and
/// one between, whose outline has the block's rectangle taken out of it.
/// That outline is laid on the lattice afterwards, so the cut edges are
/// straight and whole wherever they are. Its bricks are cut as [`trimmed`]
/// cuts them. Parts on grids of their own are not cut. What is left stays
/// where it was.
pub fn cut(mut solid: Solid, blocks: &[Block]) -> Solid {
    let (low, high) = solid.bounds();
    let holes = holes(low, high, blocks);
    solid.bricks = trimmed(std::mem::take(&mut solid.bricks), &holes);
    for hole in &holes {
        let less = |slab: Slab| -> Vec<Slab> {
            let (u, v) = plane_axes(slab.axis);
            let [from, to] = hole[slab.axis].map(|plane| plane.clamp(slab.from, slab.to));
            let corner = |side: usize| [hole[u][side] as f64, hole[v][side] as f64];
            let rest = Region::Less(
                Box::new(slab.region.clone()),
                Box::new(Region::Rect { low: corner(0), high: corner(1) }),
            );
            let depths = [(slab.from, from, None), (from, to, Some(rest)), (to, slab.to, None)];
            let part = |(from, to, region): (i32, i32, Option<Region>)| {
                let region = region.unwrap_or_else(|| slab.region.clone());
                (to > from).then_some(Slab { region, from, to, ..slab.clone() })
            };
            depths.into_iter().filter_map(part).collect()
        };
        solid.slabs = std::mem::take(&mut solid.slabs).into_iter().flat_map(less).collect();
    }
    solid
}

/// The bricks of a form's solid. Its slabs must not overlap, nor its own
/// bricks.
pub fn build(solid: &Solid) -> Vec<Brick> {
    let slabs = &solid.slabs;
    // The bricks of the slabs that are deep along x, along y and along z.
    let mut bricks: [Vec<Brick>; 3] = Default::default();
    for slab in slabs {
        for piece in pieces(&slab.region) {
            // A slab deeper than the game's longest brick is several bricks deep.
            let mut from = slab.from;
            while from < slab.to {
                let depth = (slab.to - from).min(LONGEST as i32);
                bricks[slab.axis].push(brick(&piece, slab, from, depth));
                from += depth;
            }
        }
    }
    let joined = bricks.into_iter().enumerate().map(|(axis, bricks)| along(bricks, axis));
    joined.flatten().chain(solid.bricks.iter().copied()).collect()
}

/// How many regions' pieces are kept for asking again.
const KEPT: usize = 8;

/// A region's pieces, and whether it fits the lattice.
type Laid = (Vec<Piece>, bool);

thread_local! {
    /// The regions laid last, each as it was laid, the latest last. A
    /// form whose depth or colour changes has the outline it had, and
    /// its pieces are found here and not laid again. Each thread keeps its
    /// own, so nothing is shared or locked.
    static LAID: std::cell::RefCell<Vec<(Region, Laid)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A region laid on the lattice. A region of straight edges between
/// lattice points is exact already, and is cut into pieces as it stands. A
/// region with curves is laid on the lattice by the one rule for them.
fn laid(region: &Region) -> Laid {
    let kept = |laid: &Vec<(Region, Laid)>| {
        laid.iter().find(|(known, _)| known == region).map(|(_, laid)| laid.clone())
    };
    if let Some(laid) = LAID.with_borrow(kept) {
        return laid;
    }
    let exact = region.outline().and_then(|loops| crate::taut::exact(&loops));
    let made = exact.map(|pieces| (pieces, true)).unwrap_or_else(|| {
        let (low, high) = region.bounds();
        // Two cells of margin: the quantiser needs to see past every edge.
        let (low, high) = ([low[0] - 2, low[1] - 2], [high[0] + 2, high[1] + 2]);
        quantise(low, high, |p| region.holds(p), |p| region.far(p))
    });
    LAID.with_borrow_mut(|laid| {
        if laid.len() == KEPT {
            laid.remove(0);
        }
        laid.push((region.clone(), made.clone()));
    });
    made
}

/// A region as pieces on the lattice.
pub fn pieces(region: &Region) -> Vec<Piece> {
    laid(region).0
}

/// Whether a region fits the lattice: whether its outline could be pulled
/// taut. One that does not is built of single cells along its curves, as
/// where two edges of a narrow slot each want a long wedge through the
/// same cells.
pub fn fits(region: &Region) -> bool {
    laid(region).1
}

/// A solid seen across a plane: the plane across which coordinate `axis`
/// is half of `twice`. Flipped, everything is where its image was. With
/// `both`, what is on the low side of the plane is kept and the high side is
/// its image, which makes the solid its own mirror image (see
/// [`Solid::mirrors`] for the bricks that allows).
pub fn across(solid: Solid, axis: usize, twice: i32, both: bool) -> Solid {
    // A part is flipped with its frame, and stays as it is where the solid
    // is to be its own image, which a solid with parts is never asked.
    let flipped = |part: Part| Part {
        frame: part.frame.across(axis, twice),
        solid: across(part.solid, 0, 0, false),
    };
    let parts = match both {
        true => solid.parts,
        false => solid.parts.into_iter().map(flipped).collect(),
    };
    let slabs = solid.slabs;
    let bricks = solid.bricks.iter().flat_map(|brick| {
        let image = brick.across(axis, twice);
        // Kept and mirrored: a brick below the plane, and its image. A
        // brick across the plane is its own image, and is kept once.
        let below = 2 * brick.max()[axis] <= twice;
        let across = 2 * brick.min[axis] < twice && !below;
        match (both, below, across) {
            (false, ..) => vec![image],
            (true, true, _) => vec![*brick, image],
            (true, false, true) => vec![*brick],
            (true, false, false) => Vec::new(),
        }
    });
    let bricks = bricks.collect();
    let mut out = Vec::with_capacity(slabs.len());
    for slab in slabs {
        if slab.axis != axis {
            // The plane cuts the slab's own plane along a line.
            let (u, _) = plane_axes(slab.axis);
            let within = if axis == u { 0 } else { 1 };
            let region =
                Region::Across { region: Box::new(slab.region), axis: within, twice, both };
            out.push(Slab { region, ..slab });
        } else if !both {
            out.push(Slab { from: twice - slab.to, to: twice - slab.from, ..slab });
        } else {
            // Through the slab's depth. The part of it below the plane is
            // kept, with its image above: one slab if that part reaches
            // the plane, two if it stops short.
            let reach = slab.to.min((twice + 1) / 2);
            if reach <= slab.from {
                continue;
            }
            if 2 * reach >= twice {
                out.push(Slab { to: twice - slab.from, ..slab });
            } else {
                out.push(Slab { from: twice - reach, to: twice - slab.from, ..slab.clone() });
                out.push(Slab { to: reach, ..slab });
            }
        }
    }
    Solid { slabs: out, bricks, parts, reach: solid.reach }
}

/// A piece of a slab's plane given depth.
fn brick(piece: &Piece, slab: &Slab, from: i32, depth: i32) -> Brick {
    let (u, v) = plane_axes(slab.axis);
    let (mut min, mut ext) = ([0; 3], [0u16; 3]);
    (min[u], min[v], min[slab.axis]) = (piece.low[0], piece.low[1], from);
    (ext[u], ext[v], ext[slab.axis]) = (piece.ext[0] as u16, piece.ext[1] as u16, depth as u16);
    // Each corner of the plane's cell is a corner of the box at both ends
    // of the depth.
    let shape = (0..8u8)
        .filter(|c| piece.corners >> ((c >> u & 1) | (c >> v & 1) << 1) & 1 == 1)
        .fold(0, |mask, c| mask | 1 << c);
    Brick { min, ext, shape, material: 0, colour: slab.colour }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{shape, Kind};

    #[test]
    fn a_ring_is_cubes_and_ramps_of_the_slab_depth_along_any_axis() {
        let disc = |radius| Box::new(Region::Disc { centre: [0.0, 0.0], radius });
        for axis in 0..3 {
            let slab = Slab {
                region: Region::Less(disc(20.0), disc(16.0)),
                axis,
                from: -2,
                to: 3,
                colour: [9, 8, 7, 255],
            };
            let bricks = build(&Solid::of(vec![slab]));
            assert!(!bricks.is_empty());
            for brick in &bricks {
                let kind = shape(brick.shape).expect("a real shape").kind;
                assert!(matches!(kind, Kind::Cube | Kind::Ramp), "{kind:?}");
                assert_eq!((brick.min[axis], brick.ext[axis]), (-2, 5));
                assert_eq!(brick.colour, [9, 8, 7, 255]);
            }
        }
    }

    #[test]
    fn a_slab_deeper_than_the_longest_brick_is_split() {
        let slab = Slab {
            region: Region::Rect { low: [0.0, 0.0], high: [1.0, 1.0] },
            axis: 2,
            from: 0,
            to: 9000,
            colour: [0, 0, 0, 255],
        };
        let mut depths: Vec<u16> = build(&Solid::of(vec![slab])).iter().map(|b| b.ext[2]).collect();
        depths.sort();
        assert_eq!(depths, [1000, 4000, 4000]);
    }
}
