//! Bricks as the card is given them: faces, sorted into tiles and directions.
//!
//! The card draws faces, not bricks. Each face that can be seen (see
//! `brickwright_core::faces`) becomes one 16-byte instance. A buried brick
//! becomes nothing, and a brick on a flat lawn becomes one face, so the card
//! is given only what could reach the screen.
//!
//! Faces are grouped twice, and both groupings exist to skip work per frame:
//!
//! - by **tile**, a cube of [`TILE`] microbricks, so tiles outside the view
//!   are skipped, and moving a set changes one matrix per tile;
//!
//! - within a tile by **side**, so the faces looking away from the camera
//!   are skipped. A camera above a landscape never draws an underside.
//!
//! A tile's faces seen through (see `Brick::seen_through`) are kept apart from
//! its solid ones, after them in the same buffer and grouped by side the
//! same way, because they are drawn after every solid face (see
//! `Renderer::draw_seen_through`).

use brickwright_core::faces::Seen;
use brickwright_core::shape::shape;
use brickwright_core::Brick;
use std::collections::HashMap;

/// The side of a tile, in microbricks. A power of two no larger than 64,
/// because a face stores its place in the tile in 6 bits an axis. Smaller
/// tiles cull more closely but cost more draw calls.
pub const TILE: i32 = 64;

/// One face for the card. The layout is described in `shaders/brick.wgsl`.
pub type Face = [u32; 4];

/// The six sides of a box and the slopes: the groups a tile's faces are in.
pub const GROUPS: usize = 7;

/// Every group of a tile: its solid faces' [`GROUPS`], then the same
/// groups of its faces seen through.
pub const ALL_GROUPS: usize = 2 * GROUPS;

/// The faces of the bricks whose low corner is in one tile.
pub struct Tile {
    /// The tile's low corner, in microbricks.
    pub origin: [i32; 3],
    /// The box round its bricks. Bricks may reach past the tile.
    pub low: [i32; 3],
    pub high: [i32; 3],
    /// The box round its bricks seen through, by which it is sorted among
    /// the other tiles with such bricks; empty (low above high) if it has
    /// none.
    pub through_low: [i32; 3],
    pub through_high: [i32; 3],
    /// Every face, group after group.
    pub faces: Vec<Face>,
    /// Where each group starts in `faces`, and where the last ends.
    pub starts: [u32; ALL_GROUPS + 1],
    /// The materials of its faces, one bit each by the material's number:
    /// a frame pays for a material's passes only where its tiles are seen.
    pub materials: u8,
}

/// A tile being filled.
struct Open {
    low: [i32; 3],
    high: [i32; 3],
    through_low: [i32; 3],
    through_high: [i32; 3],
    groups: [Vec<Face>; ALL_GROUPS],
    materials: u8,
}

impl Open {
    /// Grows the tile's boxes to take in a box, `min` to `min + ext`, of
    /// `brick`: once for each brick, not each face.
    fn take_in(&mut self, (min, ext): ([i32; 3], [u16; 3]), brick: &Brick) {
        let max = std::array::from_fn(|a| min[a] + ext[a] as i32);
        take_in(&mut self.low, &mut self.high, min, max);
        // A number past the list is drawn as plastic, and has no bit.
        self.materials |= 1u8.checked_shl(brick.material as u32).unwrap_or(0);
        if brick.seen_through() {
            take_in(&mut self.through_low, &mut self.through_high, min, max);
        }
    }

    /// Adds a face of a box, `min` to `min + ext`, with its corners in
    /// strip order, in the group of `side`, coloured as `brick`. The box's
    /// low corner must be in this tile, whose low corner is `origin`.
    fn add(
        &mut self,
        origin: [i32; 3],
        (min, ext): ([i32; 3], [u16; 3]),
        corners: [u8; 4],
        side: u8,
        brick: &Brick,
    ) {
        let through = brick.seen_through();
        let at = [0, 1, 2].map(|a| (min[a] - origin[a]) as u32);
        let [x, y, z] = ext.map(u32::from);
        let corners = (0..4).fold(0, |bits, i| bits | (corners[i] as u32) << (3 * i));
        self.groups[side as usize + through as usize * GROUPS].push([
            at[0] | at[1] << 6 | at[2] << 12 | corners << 18,
            x | y << 16,
            // The material rides above the size: each material's look
            // reads it, with its intensity from the colour's alpha.
            z | (brick.material as u32) << 16,
            u32::from_le_bytes(brick.colour),
        ]);
    }
}

/// Grows the box `low` to `high` to take in the box `min` to `max`.
fn take_in(low: &mut [i32; 3], high: &mut [i32; 3], min: [i32; 3], max: [i32; 3]) {
    for a in 0..3 {
        low[a] = low[a].min(min[a]);
        high[a] = high[a].max(max[a]);
    }
}

/// Sorts the faces of `bricks` into tiles, as `seen` says which can be seen
/// (see `brickwright_core::faces::seen`).
///
/// A part of a side seen through is drawn as a face of its own box (see
/// `Part::face`), which goes in the tile its low corner is in: a large
/// brick's side may reach many tiles past the brick's own.
pub fn tiles(bricks: &[Brick], seen: &Seen) -> Vec<Tile> {
    let mut open: HashMap<[i32; 3], Open> = HashMap::new();
    // The tile a box's low corner is in, and that tile's low corner.
    fn tile(open: &mut HashMap<[i32; 3], Open>, min: [i32; 3]) -> ([i32; 3], &mut Open) {
        let origin = min.map(|m| m & !(TILE - 1));
        let tile = open.entry(origin).or_insert_with(|| Open {
            low: [i32::MAX; 3],
            high: [i32::MIN; 3],
            through_low: [i32::MAX; 3],
            through_high: [i32::MIN; 3],
            groups: Default::default(),
            materials: 0,
        });
        (origin, tile)
    }
    for (brick, &sides) in bricks.iter().zip(&seen.sides) {
        let Some(shape) = shape(brick.shape).filter(|_| sides != 0) else {
            continue;
        };
        let (origin, tile) = tile(&mut open, brick.min);
        tile.take_in((brick.min, brick.ext), brick);
        for face in shape.faces().iter().filter(|f| sides >> f.side & 1 == 1) {
            tile.add(origin, (brick.min, brick.ext), face.strip, face.side, brick);
        }
    }
    for part in &seen.parts {
        let (min, ext, corners) = part.face();
        let (origin, tile) = tile(&mut open, min);
        tile.take_in((min, ext), &bricks[part.brick as usize]);
        tile.add(origin, (min, ext), corners, part.side, &bricks[part.brick as usize]);
    }
    let mut out: Vec<Tile> = open
        .into_iter()
        .map(|(origin, tile)| {
            let mut starts = [0; ALL_GROUPS + 1];
            for (g, group) in tile.groups.iter().enumerate() {
                starts[g + 1] = starts[g] + group.len() as u32;
            }
            Tile {
                origin,
                low: tile.low,
                high: tile.high,
                through_low: tile.through_low,
                through_high: tile.through_high,
                faces: tile.groups.concat(),
                starts,
                materials: tile.materials,
            }
        })
        .collect();
    // A fixed order, so two runs give the card the same buffers.
    out.sort_by_key(|t| t.origin);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::faces::seen;

    #[test]
    fn faces_keep_their_brick_and_their_group() {
        // A ramp at a negative place, large enough to cross its tile.
        let ramp = Brick {
            min: [-3, 70, 129],
            ext: [100, 2, 40_000],
            shape: 0x77,
            material: 0,
            colour: [10, 20, 30, 255],
        };
        let tiles = tiles(&[ramp], &seen(&[ramp]));
        assert_eq!(tiles.len(), 1);
        let tile = &tiles[0];
        assert_eq!(tile.origin, [-64, 64, 128]);
        assert_eq!((tile.low, tile.high), (ramp.min, ramp.max()));
        // low x, low y, the two triangles below and above, and the slope;
        // and nothing seen through
        assert_eq!(tile.starts, [0, 1, 1, 2, 2, 3, 4, 5, 5, 5, 5, 5, 5, 5, 5]);
        for face in &tile.faces {
            let at = [face[0] & 63, face[0] >> 6 & 63, face[0] >> 12 & 63];
            assert_eq!(at, [61, 6, 1]);
            assert_eq!([face[1] & 0xffff, face[1] >> 16, face[2] & 0xffff], [100, 2, 40_000]);
            assert_eq!(face[3].to_le_bytes(), ramp.colour);
        }
        // Each material reaches the card, over a size as large as it gets.
        for material in 0..brickwright_core::brick::MATERIALS as u8 {
            let brick = Brick { material, ext: [1, 1, u16::MAX], ..ramp };
            let tile = &super::tiles(&[brick], &seen(&[brick]))[0];
            let face = tile.faces[0];
            assert_eq!([face[2] & 0xffff, face[2] >> 16], [u16::MAX as u32, material as u32]);
            assert_eq!(tile.materials, 1 << material, "the tile knows its materials");
        }
        let both = [ramp, Brick { material: 4, min: [-3, 72, 129], ..ramp }];
        assert_eq!(super::tiles(&both, &seen(&both))[0].materials, 0b1_0001);
    }

    /// A brick seen through has its faces in the groups after the solid
    /// ones, by the same sides, and the box it is sorted by is its own.
    #[test]
    fn faces_seen_through_are_kept_apart() {
        let solid =
            Brick { min: [0; 3], ext: [4; 3], shape: 0xff, material: 0, colour: [9, 9, 9, 255] };
        let glass = Brick { min: [10, 0, 0], material: 1, colour: [9, 9, 9, 100], ..solid };
        let seen = Seen { sides: vec![0x3f, 0x21], ..Seen::default() };
        let tiles = tiles(&[solid, glass], &seen);
        let tile = &tiles[0];
        let count = |g: usize| tile.starts[g + 1] - tile.starts[g];
        assert!((0..GROUPS).all(|g| count(g) == (g < 6) as u32), "each side of the solid cube");
        let through: Vec<u32> = (GROUPS..ALL_GROUPS).map(count).collect();
        assert_eq!(through, [1, 0, 0, 0, 0, 1, 0], "the glass's low x side and its top");
        assert_eq!((tile.through_low, tile.through_high), (glass.min, glass.max()));
        assert_eq!((tile.low, tile.high), (solid.min, glass.max()));
    }

    /// The part of a long glass slab's top that a glass block on half of it
    /// leaves is drawn in the tile where the part starts, as a face of its
    /// own box, past the tile of the slab.
    #[test]
    fn a_part_of_a_side_goes_in_its_own_tile() {
        let slab = Brick {
            min: [0; 3],
            ext: [200, 4, 2],
            shape: 0xff,
            material: brickwright_core::brick::GLASS,
            colour: [9, 9, 9, 100],
        };
        let block = Brick { min: [0, 0, 2], ext: [100, 4, 3], ..slab };
        let seen = seen(&[slab, block]);
        assert_eq!(seen.parts.len(), 1);
        let tiles = tiles(&[slab, block], &seen);
        let far = tiles.iter().find(|t| t.origin == [64, 0, 0]).expect("a tile for the part");
        assert_eq!((far.through_low, far.through_high), ([100, 0, 1], [200, 4, 2]));
        assert_eq!(far.faces.len(), 1);
        let top = GROUPS + 5;
        assert_eq!(far.starts[top + 1] - far.starts[top], 1, "a top seen through");
        let face = far.faces[0];
        assert_eq!([face[0] & 63, face[0] >> 6 & 63, face[0] >> 12 & 63], [36, 0, 1]);
        assert_eq!([face[1] & 0xffff, face[1] >> 16, face[2] & 0xffff], [100, 4, 1]);
    }

    #[test]
    fn buried_bricks_give_no_faces() {
        let cube = |min: [i32; 3]| Brick {
            min,
            ext: [1; 3],
            shape: 0xff,
            material: 0,
            colour: [0, 0, 0, 255],
        };
        let mut bricks = Vec::new();
        for i in 0..27 {
            bricks.push(cube([i % 3, i / 3 % 3, i / 9]));
        }
        let faces: usize = tiles(&bricks, &seen(&bricks)).iter().map(|t| t.faces.len()).sum();
        assert_eq!(faces, 54, "a 3 x 3 x 3 block shows 9 faces on each of 6 sides");
    }
}
