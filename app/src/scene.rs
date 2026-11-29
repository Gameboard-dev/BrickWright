//! Bricks shown beside the forms: a raw brick file, and in a build for
//! development a generated landscape or every brick shape. They are a
//! backdrop for measuring and testing, shown and exported with the
//! document but not part of it.

use brickwright_core::Brick;

/// A rolling landscape of about `bricks` bricks: for every microbrick of
/// ground, a column of earth and one piece of turf on it, a cube or a ramp.
/// Columns one microbrick wide are the hardest ground for the renderer: no
/// brick is large, and each hill shows its columns' sides.
#[cfg(feature = "dev")]
pub fn synthetic(bricks: usize) -> Vec<Brick> {
    // Two bricks a column, on a rectangle of 5 by 4.
    let columns = (bricks / 2).max(1) as f32;
    let width = (columns * 1.25).sqrt().round().max(1.0) as i32;
    let depth = (columns / width as f32).round().max(1.0) as i32;
    // Turf with its top sloping towards one of four sides, or flat.
    const TURF: [u8; 5] = [0xff, 0xcf, 0x3f, 0xaf, 0x5f];
    let mut out = Vec::with_capacity((2 * width * depth) as usize);
    for y in 0..depth {
        for x in 0..width {
            let (fx, fy) = (x as f32, y as f32);
            let height = 40.0
                + 22.0 * (fx / 71.0).sin() * (fy / 53.0).cos()
                + 9.0 * ((fx + fy) / 29.0).sin()
                + 3.0 * (fx / 7.3).sin() * (fy / 9.1).sin();
            let height = height.round().max(1.0) as u16;
            let chance = hash(x as u32, y as u32);
            let min = [x - width / 2, y - depth / 2, 0];
            let earth = [112 + (chance >> 8 & 15) as u8, 84, 56, 255];
            let green = [58, 128 + (chance >> 12 & 63) as u8, 52, 255];
            out.push(Brick { min, ext: [1, 1, height], shape: 0xff, material: 0, colour: earth });
            out.push(Brick {
                min: [min[0], min[1], height as i32],
                ext: [1, 1, 1],
                shape: TURF[(chance % 5) as usize],
                material: 0,
                colour: green,
            });
        }
    }
    out
}

/// Every shape in every pose, in rows: one row a kind, one colour a kind.
/// Each brick is 2 by 3 by 4 microbricks, a different length along each
/// axis, so that a brick the game turns the wrong way or sizes along the
/// wrong axis does not look like the editor's. It is the scene to compare
/// between the editor and the game.
#[cfg(any(test, feature = "dev"))]
pub fn shapes() -> Vec<Brick> {
    use brickwright_core::shape::{shape, Kind};
    const KINDS: [(Kind, [u8; 3]); 9] = [
        (Kind::Cube, [214, 208, 196]),
        (Kind::Ramp, [200, 60, 50]),
        (Kind::Tet, [230, 140, 40]),
        (Kind::Cut, [225, 200, 50]),
        (Kind::Hip, [70, 160, 70]),
        (Kind::Inner, [50, 150, 170]),
        (Kind::HalfOuter, [60, 90, 190]),
        (Kind::HalfInner, [140, 80, 180]),
        (Kind::HalfInnerInv, [200, 90, 150]),
    ];
    let mut out = Vec::new();
    for (row, (kind, [r, g, b])) in KINDS.into_iter().enumerate() {
        let poses = (0..=255u8).filter(|&mask| shape(mask).is_some_and(|s| s.kind == kind));
        for (column, mask) in poses.enumerate() {
            out.push(Brick {
                min: [6 * column as i32, 7 * row as i32, 0],
                ext: [2, 3, 4],
                shape: mask,
                material: 0,
                colour: [r, g, b, 255],
            });
        }
    }
    out
}

/// What `--material` asks for: a material, its intensity from 0 to 10,
/// and a colour, or none to keep each brick's own.
#[cfg(feature = "dev")]
pub type Paint = (u8, u8, Option<[u8; 3]>);

/// `bricks`, all of them painted as `--material` asks, or as they are.
#[cfg(feature = "dev")]
pub fn painted(mut bricks: Vec<Brick>, material: Option<Paint>) -> Vec<Brick> {
    if let Some(material) = material {
        for brick in &mut bricks {
            (brick.material, brick.colour) = paint(material, brick.colour);
        }
    }
    bricks
}

/// The material and colour of a brick of `colour` painted with `paint`:
/// the intensity goes in the colour's alpha, as the editor keeps it.
#[cfg(feature = "dev")]
pub fn paint((material, intensity, rgb): Paint, colour: [u8; 4]) -> (u8, [u8; 4]) {
    let [r, g, b] = rgb.unwrap_or([colour[0], colour[1], colour[2]]);
    (material, [r, g, b, crate::export::alpha(intensity)])
}

/// A well-mixed number from two coordinates.
/// https://github.com/skeeto/hash-prospector (the lowbias32 finisher)
#[cfg(feature = "dev")]
fn hash(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ h >> 16
}

/// Reads a raw brick file. The file is input from outside: its length is
/// checked before it is read, and its contents by `raw::decode`.
#[cfg(not(target_arch = "wasm32"))]
pub fn load(path: &std::path::Path) -> Result<Vec<Brick>, String> {
    use crate::text::words;
    use brickwright_core::raw::{self, RawError};
    let file = path.display();
    // Only a build for development takes the generated landscape.
    let failed = |why: String| match cfg!(feature = "dev") {
        true => words!("launch", "scene_unopened_dev", file = file, why = why),
        false => words!("launch", "scene_unopened", file = file, why = why),
    };
    let length = std::fs::metadata(path).map_err(|e| failed(e.to_string()))?.len();
    let most = (16 + raw::MOST * Brick::BYTES) as u64;
    if length > most {
        return Err(failed(words!("launch", "large_scene", length = length, most = most)));
    }
    let bytes = std::fs::read(path).map_err(|e| failed(e.to_string()))?;
    let unraw = |error: RawError| match error {
        RawError::Header => words!("launch", "raw_header"),
        RawError::TooMany { count } => {
            words!("launch", "raw_many", count = count, most = raw::MOST)
        }
        RawError::Length { count, bytes, wanted } => {
            words!("launch", "raw_length", count = count, bytes = bytes, wanted = wanted)
        }
        RawError::Brick { index } => words!("launch", "raw_brick", index = index),
    };
    raw::decode(&bytes).map_err(|error| failed(unraw(error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shapes_scene_has_every_pose_once() {
        let bricks = shapes();
        assert_eq!(bricks.len(), 125);
        let mut masks: Vec<u8> = bricks.iter().map(|b| b.shape).collect();
        masks.sort();
        masks.dedup();
        assert_eq!(masks.len(), 125);
    }

    #[cfg(feature = "dev")]
    #[test]
    fn the_synthetic_scene_has_the_bricks_asked_for_and_no_overlap() {
        let bricks = synthetic(20_000);
        assert!((19_000..=21_000).contains(&bricks.len()), "{}", bricks.len());
        assert_eq!(bricks, synthetic(20_000), "the same scene every time");
        // Each column is earth from the ground up and turf directly on it.
        for pair in bricks.chunks(2) {
            assert_eq!(pair[1].min, [pair[0].min[0], pair[0].min[1], pair[0].max()[2]]);
            assert!(brickwright_core::shape::shape(pair[1].shape).is_some());
        }
    }
}
