//! Bricks shown beside the forms: a raw brick file, and in a build for
//! development a generated landscape or every brick shape. They are a
//! backdrop for measuring and testing, shown and exported with the
//! document but not part of it.

// Read by the scenes for development and by `load`, which the web page
// has neither of.
#[cfg(any(feature = "dev", not(target_arch = "wasm32")))]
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
    use brickwright_core::brick::shape::{shape, Kind};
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

/// The scenes of bricks seen through, by the word after `glass:`, for
/// pictures and timings of glass (see docs/usage.md).
#[cfg(feature = "dev")]
pub const GLASS_SCENES: [&str; 15] = [
    "panes",
    "cross",
    "sphere",
    "mixed",
    "landscape",
    "white",
    "frosted",
    "cone",
    "torus",
    "pair",
    "layers",
    "materials",
    "notch",
    "stack",
    "stack-tight",
];

/// A scene of bricks seen through (see [`GLASS_SCENES`]):
///
/// - `panes`: a red, a green and a blue cube, each behind a pane of Glass,
///   at transparency 0, 5 and 10 from left to right as the default view
///   sees them, with panes of Translucent Plastic at the same three
///   transparencies over the cubes' tops;
///
/// - `cross`: two panes of Glass crossing, tinted red and blue, at 5, with
///   a yellow cube behind each corner they make;
///
/// - `sphere`: a sphere of green Glass at 5, with an orange cube inside;
///
/// - `mixed`: a plastic wall with a window of Glass at 6, a red cube seen
///   through it, and a cube of orange Translucent Plastic at 4 before it;
///
/// - `landscape`: the synthetic landscape of about `bricks` bricks, with its
///   turf Glass at 5, for timing a frame full of glass;
///
/// - `white`: a sphere of white Glass at 5, 40 across, floating 30 over the
///   ground so that the sky is behind it seen from a little below, to set
///   beside a picture of the game's;
///
/// - `frosted`: the same sphere of Translucent Plastic;
///
/// - `cone`, `torus`: a cone 40 across and high, and the usual torus, of
///   blue Glass at 5;
///
/// - `pair`: two blocks of Glass at 5 that touch, one red and one blue, so
///   that each keeps its pane where they meet;
///
/// - `layers`: a block of Hologram at 5 behind a pane of red Glass at 5, and
///   beside it a block of blue Glass at 5 behind a pane of Hologram at 5, to
///   see that the nearer of each shows the more;
///
/// - `materials`: a white block of each of the six materials in a row, at 5,
///   on a floor of Metallic at 2, behind a pane of Glass at 7;
///
/// - `notch`: a cube of pale blue Glass at 5, 48 on a side, with a quarter
///   of it cut away from top to bottom, as Box Cut leaves it, all in one
///   tile, so that its faces facing the eye overlap one another;
///
/// - `stack`: four panes of Translucent Plastic at 3, red, green, blue and
///   yellow, one behind another and each a little aside, each in a tile of
///   its own, where drawing tiles from the farthest is exact;
///
/// - `stack-tight`: the same four panes 6 apart, all in one tile.
#[cfg(feature = "dev")]
pub fn glass(subject: &str, bricks: usize) -> Vec<Brick> {
    use brickwright_core::brick::{alpha, GLASS, HOLOGRAM, MATERIALS, METALLIC, PLASTIC, TRANSLUCENT_PLASTIC};
    let block = |min: [i32; 3], ext: [u16; 3], [r, g, b]: [u8; 3], material, level| Brick {
        min,
        ext,
        shape: 0xff,
        material,
        colour: [r, g, b, if material == PLASTIC { 255 } else { alpha(level) }],
    };
    let cube = |min, ext, colour| block(min, ext, colour, PLASTIC, 0);
    let pale = [205, 225, 240];
    // A form at its usual settings but for its first three, of one glass.
    let form = |key: &str, sizes: [i64; 3], [r, g, b]: [u8; 3], material| {
        let mut form = brickwright_core::form::Form::new(key).expect("a form");
        (0..3).for_each(|i| form.set(i, sizes[i]));
        form.settle();
        let mut out = form.bricks([r, g, b, alpha(5)]);
        out.iter_mut().for_each(|brick| brick.material = material);
        out
    };
    let blue = [90, 140, 230];
    match subject {
        "panes" => {
            let mut out = Vec::new();
            let colours = [[210, 40, 40], [40, 170, 60], [40, 70, 210]];
            for (i, (colour, level)) in colours.into_iter().zip([0, 5, 10]).enumerate() {
                let x = 26 * i as i32 - 36;
                out.push(cube([x + 4, 10, 0], [12, 12, 12], colour));
                out.push(block([x, 0, 0], [20, 2, 18], pale, GLASS, level));
                out.push(block([x + 2, 8, 14], [16, 16, 2], pale, TRANSLUCENT_PLASTIC, level));
            }
            out
        },
        "cross" => {
            let mut out = vec![
                block([-24, -1, 0], [48, 2, 24], [230, 90, 90], GLASS, 5),
                block([-1, -24, 0], [2, 48, 24], [90, 120, 230], GLASS, 5),
            ];
            for (x, y) in [(-16, -16), (8, -16), (-16, 8), (8, 8)] {
                out.push(cube([x, y, 0], [8, 8, 8], [235, 200, 40]));
            }
            out
        },
        "sphere" => {
            let mut out = form("sphere", [40; 3], [60, 190, 90], GLASS);
            let (low, high) = out.iter().fold(([i32::MAX; 3], [i32::MIN; 3]), |(lo, hi), b| {
                (std::array::from_fn(|a| lo[a].min(b.min[a])), std::array::from_fn(|a| hi[a].max(b.max()[a])))
            });
            let middle: [i32; 3] = std::array::from_fn(|a| (low[a] + high[a]) / 2 - 6);
            out.push(cube(middle, [12, 12, 12], [240, 130, 30]));
            out
        },
        "mixed" => {
            let wall = [180, 160, 130];
            vec![
                // A wall 60 wide and 30 high with a window 24 by 14 in it.
                cube([-30, 0, 0], [60, 4, 8], wall),
                cube([-30, 0, 22], [60, 4, 8], wall),
                cube([-30, 0, 8], [18, 4, 14], wall),
                cube([12, 0, 8], [18, 4, 14], wall),
                block([-12, 1, 8], [24, 2, 14], pale, GLASS, 6),
                cube([-6, 16, 0], [12, 12, 12], [210, 40, 40]),
                block([-34, -24, 0], [16, 16, 16], [240, 140, 40], TRANSLUCENT_PLASTIC, 4),
            ]
        },
        "white" | "frosted" => {
            let material = if subject == "white" { GLASS } else { TRANSLUCENT_PLASTIC };
            let mut out = form("sphere", [40; 3], [235, 235, 240], material);
            out.iter_mut().for_each(|brick| brick.min[2] += 30);
            out
        },
        "cone" => form("cone", [40; 3], blue, GLASS),
        "torus" => {
            let torus = brickwright_core::form::Form::new("torus").expect("a form");
            let sizes = [0, 1, 2].map(|i| torus.get(i));
            form("torus", sizes, blue, GLASS)
        },
        "pair" => vec![
            block([-12, -6, 0], [12, 12, 12], [230, 60, 60], GLASS, 5),
            block([0, -6, 0], [12, 12, 12], blue, GLASS, 5),
        ],
        "layers" => vec![
            block([-24, 12, 0], [16, 16, 16], [120, 200, 255], HOLOGRAM, 5),
            block([-30, 0, 0], [28, 2, 22], [230, 60, 60], GLASS, 5),
            block([8, 12, 0], [16, 16, 16], blue, GLASS, 5),
            block([2, 0, 0], [28, 2, 22], [120, 200, 255], HOLOGRAM, 5),
        ],
        "materials" => {
            let white = [235, 235, 240];
            let mut out = vec![block([-40, -20, 0], [80, 50, 2], [200, 200, 205], METALLIC, 2)];
            for material in 0..MATERIALS as u8 {
                let x = 13 * material as i32 - 38;
                out.push(block([x, 6, 2], [10, 10, 10], white, material, 5));
            }
            out.push(block([-10, -14, 2], [20, 2, 16], pale, GLASS, 7));
            out
        },
        "notch" => {
            let ice = [170, 210, 240];
            vec![block([4, 4, 0], [24, 48, 48], ice, GLASS, 5), block([28, 4, 0], [24, 24, 48], ice, GLASS, 5)]
        },
        "stack" | "stack-tight" => {
            let apart = if subject == "stack" { 64 } else { 6 };
            let colours = [[220, 50, 50], [50, 190, 70], [50, 80, 220], [235, 200, 40]];
            let pane = |(i, colour): (usize, [u8; 3])| {
                let i = i as i32;
                block([2 + 6 * i, apart * i, 0], [30, 2, 30], colour, TRANSLUCENT_PLASTIC, 3)
            };
            colours.into_iter().enumerate().map(pane).collect()
        },
        "landscape" => {
            let mut out = synthetic(bricks);
            for turf in out.iter_mut().skip(1).step_by(2) {
                (turf.material, turf.colour[3]) = (GLASS, alpha(5));
            }
            out
        },
        _ => Vec::new(),
    }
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
    (material, [r, g, b, brickwright_core::brick::alpha(intensity)])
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
    use brickwright_core::brick::raw::{self, RawError};
    let file = path.display();
    // Only a build for development takes the generated landscape.
    let failed = |why: String| match cfg!(feature = "dev") {
        true => words!("launch", "scene_unopened_dev", file = file, why = why),
        false => words!("launch", "scene_unopened", file = file, why = why),
    };
    use crate::places::Unread;
    let most = (16 + raw::MOST * Brick::BYTES) as u64;
    let bytes = crate::places::read_at_most(path, most).map_err(|unread| match unread {
        Unread::Failed(e) => failed(e.to_string()),
        Unread::Large(length) => failed(words!("launch", "large_scene", length = length, most = most)),
    })?;
    let unraw = |error: RawError| match error {
        RawError::Header => words!("launch", "raw_header"),
        RawError::TooMany { count } => {
            words!("launch", "raw_many", count = count, most = raw::MOST)
        },
        RawError::Length { count, bytes, wanted } => {
            words!("launch", "raw_length", count = count, bytes = bytes, wanted = wanted)
        },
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
            assert!(brickwright_core::brick::shape::shape(pair[1].shape).is_some());
        }
    }
}
