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

/// What a form is made of. Most forms are slabs: an outline with a depth,
/// laid on the lattice here. A form the game has the very bricks for, as a
/// pyramid is hips and ramps, gives those bricks as they are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub slabs: Vec<Slab>,
    pub bricks: Vec<Brick>,
}

impl Solid {
    /// A solid of slabs alone.
    pub fn of(slabs: Vec<Slab>) -> Solid {
        Solid { slabs, bricks: Vec::new() }
    }

    /// The box round the solid: its low corner and its high one.
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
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
    pub fn mirrors(&self, axis: usize, twice: i32) -> bool {
        let crosses = |b: &&Brick| 2 * b.min[axis] < twice && 2 * b.max()[axis] > twice;
        self.bricks.iter().filter(crosses).all(|b| b.across(axis, twice) == *b)
    }
}

/// The two axes of the plane across `axis`, in order: y and z across x, x
/// and z across y, x and y across z.
pub const fn plane_axes(axis: usize) -> (usize, usize) {
    [(1, 2), (0, 2), (0, 1)][axis]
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

thread_local! {
    /// The regions laid last, each with its pieces, the latest last. A
    /// form whose depth or colour changes has the outline it had, and
    /// its pieces are found here and not laid again. Each thread keeps its
    /// own, so nothing is shared or locked.
    static LAID: std::cell::RefCell<Vec<(Region, Vec<Piece>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A region as pieces on the lattice. A region of straight edges between
/// lattice points is exact already, and is cut into pieces as it stands. A
/// region with curves is laid on the lattice by the one rule for them.
pub fn pieces(region: &Region) -> Vec<Piece> {
    let kept = |laid: &Vec<(Region, Vec<Piece>)>| {
        laid.iter().find(|(known, _)| known == region).map(|(_, pieces)| pieces.clone())
    };
    if let Some(pieces) = LAID.with_borrow(kept) {
        return pieces;
    }
    let exact = region.outline().and_then(|loops| crate::taut::exact(&loops));
    let pieces = exact.unwrap_or_else(|| {
        let (low, high) = region.bounds();
        // Two cells of margin: the quantiser needs to see past every edge.
        let (low, high) = ([low[0] - 2, low[1] - 2], [high[0] + 2, high[1] + 2]);
        quantise(low, high, |p| region.holds(p), |p| region.far(p))
    });
    LAID.with_borrow_mut(|laid| {
        if laid.len() == KEPT {
            laid.remove(0);
        }
        laid.push((region.clone(), pieces.clone()));
    });
    pieces
}

/// A solid seen across a plane: the plane across which coordinate `axis`
/// is half of `twice`. Flipped, everything is where its image was. With
/// `both`, what is on the low side of the plane is kept and the high side is
/// its image, which makes the solid its own mirror image (see
/// [`Solid::mirrors`] for the bricks that allows).
pub fn across(solid: Solid, axis: usize, twice: i32, both: bool) -> Solid {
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
    Solid { slabs: out, bricks }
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
