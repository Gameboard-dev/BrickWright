//! Bricks as the card is given them: faces, sorted into tiles and directions.
//!
//! The card draws faces, not bricks. Each face that can be seen (see
//! `brickwright_core::faces`) becomes one 16-byte instance. A buried brick
//! becomes nothing, and a brick on a flat lawn becomes one face, so the card
//! is given only what could reach the screen.
//!
//! Faces are grouped twice, and both groupings exist to skip work per frame:
//! - by **tile**, a cube of [`TILE`] microbricks, so tiles outside the view
//!   are skipped, and a later edit re-sends only its own tiles;
//! - within a tile by **side**, so the faces looking away from the camera
//!   are skipped. A camera above a landscape never draws an underside.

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

/// The faces of the bricks whose low corner is in one tile.
pub struct Tile {
    /// The tile's low corner, in microbricks.
    pub origin: [i32; 3],
    /// The box round its bricks. Bricks may reach past the tile.
    pub low: [i32; 3],
    pub high: [i32; 3],
    /// Every face, group after group.
    pub faces: Vec<Face>,
    /// Where each group starts in `faces`, and where the last ends.
    pub starts: [u32; GROUPS + 1],
    /// The materials of its faces, one bit each by the material's number:
    /// a frame pays for a material's passes only where its tiles are seen.
    pub materials: u8,
}

/// Sorts the faces of `bricks` into tiles. `seen` is each brick's seen sides,
/// from `brickwright_core::faces::seen`.
pub fn tiles(bricks: &[Brick], seen: &[u8]) -> Vec<Tile> {
    struct Open {
        low: [i32; 3],
        high: [i32; 3],
        groups: [Vec<Face>; GROUPS],
        materials: u8,
    }
    let mut open: HashMap<[i32; 3], Open> = HashMap::new();
    for (brick, &seen) in bricks.iter().zip(seen) {
        let Some(shape) = shape(brick.shape).filter(|_| seen != 0) else {
            continue;
        };
        let origin = brick.min.map(|m| m & !(TILE - 1));
        let tile = open.entry(origin).or_insert_with(|| Open {
            low: [i32::MAX; 3],
            high: [i32::MIN; 3],
            groups: Default::default(),
            materials: 0,
        });
        // A number past the list is drawn as plastic, and has no bit.
        tile.materials |= 1u8.checked_shl(brick.material as u32).unwrap_or(0);
        let max = brick.max();
        for a in 0..3 {
            tile.low[a] = tile.low[a].min(brick.min[a]);
            tile.high[a] = tile.high[a].max(max[a]);
        }
        let at = [0, 1, 2].map(|a| (brick.min[a] - origin[a]) as u32);
        let [x, y, z] = brick.ext.map(u32::from);
        for face in shape.faces().iter().filter(|f| seen >> f.side & 1 == 1) {
            let corners = (0..4).fold(0, |bits, i| bits | (face.strip[i] as u32) << (3 * i));
            tile.groups[face.side as usize].push([
                at[0] | at[1] << 6 | at[2] << 12 | corners << 18,
                x | y << 16,
                // The material rides above the size: each material's look
                // reads it, with its intensity from the colour's alpha.
                z | (brick.material as u32) << 16,
                u32::from_le_bytes(brick.colour),
            ]);
        }
    }
    let mut out: Vec<Tile> = open
        .into_iter()
        .map(|(origin, tile)| {
            let mut starts = [0; GROUPS + 1];
            for (g, group) in tile.groups.iter().enumerate() {
                starts[g + 1] = starts[g] + group.len() as u32;
            }
            let (low, high, materials) = (tile.low, tile.high, tile.materials);
            Tile { origin, low, high, faces: tile.groups.concat(), starts, materials }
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
        // low x, low y, the two triangles below and above, and the slope
        assert_eq!(tile.starts, [0, 1, 1, 2, 2, 3, 4, 5]);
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
