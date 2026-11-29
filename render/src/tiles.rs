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
//!
//! A tile's faces seen through (see `Brick::is_glass`) are kept apart from
//! its solid ones, after them in the same buffer and grouped by side the
//! same way, because they are drawn after every solid face (see
//! `Renderer::draw_glass`).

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
    pub glass_low: [i32; 3],
    pub glass_high: [i32; 3],
    /// Every face, group after group.
    pub faces: Vec<Face>,
    /// Where each group starts in `faces`, and where the last ends.
    pub starts: [u32; ALL_GROUPS + 1],
}

/// Grows the box `low` to `high` to take in `brick`.
fn take_in(low: &mut [i32; 3], high: &mut [i32; 3], brick: &Brick) {
    let max = brick.max();
    for a in 0..3 {
        low[a] = low[a].min(brick.min[a]);
        high[a] = high[a].max(max[a]);
    }
}

/// Sorts the faces of `bricks` into tiles. `seen` is each brick's seen sides,
/// from `brickwright_core::faces::seen`.
pub fn tiles(bricks: &[Brick], seen: &[u8]) -> Vec<Tile> {
    struct Open {
        low: [i32; 3],
        high: [i32; 3],
        glass_low: [i32; 3],
        glass_high: [i32; 3],
        groups: [Vec<Face>; ALL_GROUPS],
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
            glass_low: [i32::MAX; 3],
            glass_high: [i32::MIN; 3],
            groups: Default::default(),
        });
        take_in(&mut tile.low, &mut tile.high, brick);
        let glass = brick.is_glass();
        if glass {
            take_in(&mut tile.glass_low, &mut tile.glass_high, brick);
        }
        let at = [0, 1, 2].map(|a| (brick.min[a] - origin[a]) as u32);
        let [x, y, z] = brick.ext.map(u32::from);
        for face in shape.faces().iter().filter(|f| seen >> f.side & 1 == 1) {
            let corners = (0..4).fold(0, |bits, i| bits | (face.strip[i] as u32) << (3 * i));
            tile.groups[face.side as usize + glass as usize * GROUPS].push([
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
            let mut starts = [0; ALL_GROUPS + 1];
            for (g, group) in tile.groups.iter().enumerate() {
                starts[g + 1] = starts[g] + group.len() as u32;
            }
            Tile {
                origin,
                low: tile.low,
                high: tile.high,
                glass_low: tile.glass_low,
                glass_high: tile.glass_high,
                faces: tile.groups.concat(),
                starts,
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
            let face = super::tiles(&[brick], &seen(&[brick]))[0].faces[0];
            assert_eq!([face[2] & 0xffff, face[2] >> 16], [u16::MAX as u32, material as u32]);
        }
    }

    /// A brick seen through has its faces in the groups after the solid
    /// ones, by the same sides, and the box it is sorted by is its own.
    #[test]
    fn faces_seen_through_are_kept_apart() {
        let solid =
            Brick { min: [0; 3], ext: [4; 3], shape: 0xff, material: 0, colour: [9, 9, 9, 255] };
        let glass = Brick { min: [10, 0, 0], material: 1, colour: [9, 9, 9, 100], ..solid };
        let tiles = tiles(&[solid, glass], &[0x3f, 0x21]);
        let tile = &tiles[0];
        let count = |g: usize| tile.starts[g + 1] - tile.starts[g];
        assert!((0..GROUPS).all(|g| count(g) == (g < 6) as u32), "each side of the solid cube");
        let through: Vec<u32> = (GROUPS..ALL_GROUPS).map(count).collect();
        assert_eq!(through, [1, 0, 0, 0, 0, 1, 0], "the glass's low x side and its top");
        assert_eq!((tile.glass_low, tile.glass_high), (glass.min, glass.max()));
        assert_eq!((tile.low, tile.high), (solid.min, glass.max()));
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
