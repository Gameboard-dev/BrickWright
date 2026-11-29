//! Bricks as the game's own: a prefab for the clipboard, a world to open.
//!
//! Both are the same list of the game's bricks, written by the `brdb` crate.
//! This file turns a [`Brick`] into the game's brick; [`clipboard`] and
//! [`save`] put the result where the game finds it.
//!
//! **Units.** The game places bricks in units of half a microbrick, by
//! their centres, and sizes them by half their extent. A brick of cells
//! `min` to `min + ext` is therefore centred at `2 min + ext` units and has
//! the half-extent `ext`. The game's ground is at 0, so a brick whose cells
//! start at z = 0 rests on it.

pub mod clipboard;
pub mod open;
pub mod save;

use crate::editor::Build;
use brdb::assets::materials::{GLASS, GLOW, HOLOGRAM, METALLIC, PLASTIC, TRANSLUCENT_PLASTIC};
use brdb::pending::BrPendingFs;
use brdb::{BString, BrickSize, BrickType, Direction, Entity, Position, Rotation, World};
use brickwright_core::shape::{shape, Kind, ORIENTATIONS};
use brickwright_core::Brick;

/// The most bricks the game reads in one chunk of one grid. A chunk is a
/// cube 1,024 microbricks on a side.
pub const MOST_IN_A_CHUNK: usize = 1_000_000;

/// Where Brickwright's own record of a build is kept inside the game's
/// file: the forms it was built from, as a save's text (see
/// [`crate::saves`]). The game reads the entries it knows and passes this
/// one by. Brickwright opens it in place of the bricks (see [`open`]), so
/// one file is both the build for the game and the save for the editor.
pub const RECORD: &str = "Brickwright/Forms.json";

/// A world as the entries of the game's file, with the build's record
/// among them if it has one.
fn entries(world: &World, record: &str) -> Result<BrPendingFs, String> {
    let failed = |e: brdb::BrError| crate::text::words!("export", "unmade_file", why = e);
    let mut entries =
        world.to_unsaved().and_then(|unsaved| unsaved.to_pending()).map_err(failed)?;
    if !record.is_empty() {
        let (folder, name) = RECORD.split_once('/').expect("a folder and a name");
        let file = BrPendingFs::File(Some(record.as_bytes().to_vec()));
        let folder =
            (folder.to_string(), BrPendingFs::Folder(Some(vec![(name.to_string(), file)])));
        entries.patch(BrPendingFs::Root(vec![folder])).map_err(|e| failed(e.into()))?;
    }
    Ok(entries)
}

/// The build as the bytes of a prefab file, with its record.
pub fn prefab_bytes(build: &Build) -> Result<Vec<u8>, String> {
    let failed = |e: String| crate::text::words!("export", "unmade_prefab", why = e);
    let archive = entries(&prefab(build)?, &build.record)?;
    let archive = archive.to_brz_data(Some(3)).map_err(|e| failed(e.to_string()))?;
    let mut bytes = Vec::new();
    archive.write(&mut bytes, Some(3)).map_err(|e| failed(e.to_string()))?;
    Ok(bytes)
}

/// The game's brick for each kind of shape.
fn asset(kind: Kind) -> &'static str {
    match kind {
        Kind::Cube => "PB_DefaultMicroBrick",
        Kind::Ramp => "PB_DefaultMicroWedge",
        Kind::Tet => "PB_DefaultMicroWedgeTriangleCorner",
        Kind::Cut => "PB_DefaultMicroWedgeOuterCorner",
        Kind::Hip => "PB_DefaultMicroWedgeCorner",
        Kind::Inner => "PB_DefaultMicroWedgeInnerCorner",
        Kind::HalfOuter => "PB_DefaultMicroWedgeHalfOuterCorner",
        Kind::HalfInner => "PB_DefaultMicroWedgeHalfInnerCorner",
        Kind::HalfInnerInv => "PB_DefaultMicroWedgeHalfInnerCornerInverted",
    }
}

/// The game's materials, as `brdb` names them, each with what its
/// intensity is called: the key of its slider's words in
/// `languages/en.json` under `materials`. Plastic has no intensity. A
/// brick's material is its place here, so plastic is first: what a brick
/// is unless told otherwise.
pub const MATERIALS: [(&BString, Option<&str>); brickwright_core::brick::MATERIALS] = [
    (&PLASTIC, None),
    (&GLASS, Some("transparency")),
    (&TRANSLUCENT_PLASTIC, Some("transparency")),
    (&GLOW, Some("glow")),
    (&METALLIC, Some("reflectivity")),
    (&HOLOGRAM, Some("opaqueness")),
];

/// A material's name as the panel shows it, from the game's own name for
/// it: `BMC_TranslucentPlastic` is "Translucent Plastic".
pub fn material_name(material: &BString) -> String {
    let name: &str = material.as_ref();
    let mut words = String::new();
    for letter in name.trim_start_matches("BMC_").chars() {
        if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.push(letter);
    }
    words
}

/// What a material's intensity is called, if it has one.
pub fn slider(material: u8) -> Option<&'static str> {
    MATERIALS.get(material as usize).and_then(|material| material.1)
}

/// The game's intensity runs from 0 to this.
pub const MOST_INTENSE: u8 = 10;
/// The intensity the game gives a material that is told none, and a
/// form whose material is first given one.
pub const USUAL: u8 = 5;

/// A form's intensity is kept in its colour's alpha: 255 is none, which is
/// glass not seen through at all, and 0 is the most. So the intensity is
/// the alpha's distance from 255 in tenths, rounded, and back.
pub fn intensity(alpha: u8) -> u8 {
    (((255 - alpha as u32) * MOST_INTENSE as u32 + 127) / 255) as u8
}

pub fn alpha(intensity: u8) -> u8 {
    255 - ((intensity.min(MOST_INTENSE) as u32 * 255 + 5) / MOST_INTENSE as u32) as u8
}

/// One brick as the game's, `raise` units higher.
fn game_brick(brick: &Brick, raise: i32) -> Result<brdb::Brick, String> {
    let shape = shape(brick.shape).ok_or_else(|| {
        crate::text::words!("export", "no_game_shape", at = format!("{:?}", brick.min))
    })?;
    // The game's brick is made in its own frame and then turned, so its
    // size is given in that frame.
    let size = ORIENTATIONS[shape.orientation as usize].local_size(brick.ext);
    let centre: [i32; 3] = std::array::from_fn(|a| 2 * brick.min[a] + brick.ext[a] as i32);
    let [r, g, b, alpha] = brick.colour;
    let (material, _) = MATERIALS.get(brick.material as usize).ok_or_else(|| {
        crate::text::words!("export", "no_game_material", at = format!("{:?}", brick.min))
    })?;
    Ok(brdb::Brick {
        asset: BrickType::Procedural {
            asset: BString::str(asset(shape.kind)),
            size: BrickSize { x: size[0], y: size[1], z: size[2] },
        },
        position: Position::new(centre[0], centre[1], centre[2] + raise),
        // The game numbers an orientation as its direction times four plus
        // its quarter turns (see `ORIENTATIONS`).
        direction: [
            Direction::XPositive,
            Direction::XNegative,
            Direction::YPositive,
            Direction::YNegative,
            Direction::ZPositive,
            Direction::ZNegative,
        ][shape.orientation as usize / 4],
        rotation: [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270]
            [shape.orientation as usize % 4],
        color: (r, g, b).into(),
        material: (*material).clone(),
        material_intensity: slider(brick.material).map_or(USUAL, |_| intensity(alpha)),
        ..Default::default()
    })
}

/// The build as a prefab: what Copy puts on the clipboard. The game sets a
/// prefab down by its own box wherever the player puts it, so it is not
/// raised.
pub fn prefab(build: &Build) -> Result<World, String> {
    game_world(build, 0, MOST_IN_A_CHUNK, true)
}

/// The build as the game's bricks in a `World`, with no chunk of more than
/// `most` bricks.
///
/// A chunk with more has the bricks over the limit put on grids of their
/// own, frozen exactly where their grid is, so nothing moves in the game.
/// Raising happens here, before chunks are counted: bricks moved afterwards
/// could fall into other chunks.
///
/// A turned grid of the editor's is a grid of the game's, frozen where it
/// stands and turned as it is. Its bricks are written as they stand on it.
fn game_world(build: &Build, raise: i32, most: usize, as_prefab: bool) -> Result<World, String> {
    let mut world = World::new();
    world.meta.bundle.description = crate::text::words!("export", "description");
    world.bricks = build.bricks.iter().map(|b| game_brick(b, raise)).collect::<Result<_, _>>()?;
    if as_prefab {
        // The prefab's pivot and box are those of the world's grid as
        // built, so they are worked out before any brick leaves it.
        world.make_prefab();
    }
    let mut main = pieces(std::mem::take(&mut world.bricks), 0, most).into_iter();
    world.bricks = main.next().unwrap_or_default();
    for piece in main {
        world.add_brick_grid(Entity { frozen: true, ..Default::default() }, piece);
    }
    for turned in &build.turned {
        // The grid's origin in the game's units, two to a microbrick.
        let [x, y, z] = turned.at.map(|v| 2.0 * v);
        let [qx, qy, qz, qw] = turned.turn;
        let grid = Entity {
            frozen: true,
            location: (x, y, z + raise as f32).into(),
            rotation: brdb::Quat4f { x: qx, y: qy, z: qz, w: qw },
            ..Default::default()
        };
        let bricks = turned.bricks.iter().map(|b| game_brick(b, 0)).collect::<Result<_, _>>()?;
        // The writer moves a brick of any grid but the world's by half a
        // chunk, so the chunks are counted as it will write them.
        for piece in pieces(bricks, brdb::CHUNK_HALF, most) {
            world.add_brick_grid(grid.clone(), piece);
        }
    }
    if !world.grids.is_empty() {
        world.register_all_components();
    }
    Ok(world)
}

/// The bricks of one grid in pieces: the first stays on the grid, and
/// each other goes on a grid of its own, so that no chunk holds more than
/// `most`. A chunk with too many is cut into as few pieces as will do, of
/// even size, in layers from the bottom up, so that each grid is one block
/// of the build. A build under the limit, which is nearly every build,
/// comes back whole after one count.
fn pieces(bricks: Vec<brdb::Brick>, shift: i32, most: usize) -> Vec<Vec<brdb::Brick>> {
    use std::collections::BTreeMap;
    let most = most.max(1);
    let chunk = |b: &brdb::Brick| {
        let c = (b.position - Position::new(shift, shift, shift)).to_relative().0;
        (c.x, c.y, c.z)
    };
    let mut full: BTreeMap<(i16, i16, i16), Vec<u32>> = BTreeMap::new();
    for (i, b) in bricks.iter().enumerate() {
        full.entry(chunk(b)).or_default().push(i as u32);
    }
    full.retain(|_, of| of.len() > most);
    if full.is_empty() {
        return vec![bricks];
    }
    // Which piece each brick goes in: 0 stays on the main grid.
    let mut piece = vec![0u32; bricks.len()];
    let mut next = 1;
    for mut of in full.into_values() {
        of.sort_unstable_by_key(|&i| {
            let p = bricks[i as usize].position;
            (p.z, p.y, p.x, i)
        });
        let (n, k) = (of.len(), of.len().div_ceil(most));
        for (rank, &i) in of.iter().enumerate() {
            let cut = (rank * k / n) as u32;
            piece[i as usize] = if cut == 0 { 0 } else { next + cut - 1 };
        }
        next += k as u32 - 1;
    }
    let mut out: Vec<Vec<brdb::Brick>> = (0..next).map(|_| Vec::new()).collect();
    for (b, p) in bricks.into_iter().zip(piece) {
        out[p as usize].push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use brdb::{Brz, IntoReader};
    use brickwright_core::form::{Circle, Cube, Form, UNPAINTED};

    /// Every brick of a prefab's file on the given grid: its centre in
    /// units and the game's orientation number.
    fn read_back(bytes: &[u8], grid: usize) -> Vec<([i32; 3], u8)> {
        let db = Brz::read_slice(bytes).expect("the prefab is a brz").into_reader();
        // The reader gives bricks of grids other than the main one half a
        // chunk low on every axis.
        let low = if grid == 1 { 0 } else { 1024 };
        let mut out = Vec::new();
        for chunk in db.brick_chunk_index(grid).expect("the grid has chunks") {
            let soa = db.brick_chunk_soa(grid, chunk.index).expect("the chunk reads");
            let base =
                [chunk.index.x, chunk.index.y, chunk.index.z].map(|c| c as i32 * 2048 + 1024 + low);
            for (at, &turn) in soa.relative_positions.iter().zip(&soa.orientations) {
                out.push((
                    [base[0] + at.x as i32, base[1] + at.y as i32, base[2] + at.z as i32],
                    turn,
                ));
            }
        }
        out.sort();
        out
    }

    fn written(bricks: &[Brick]) -> Vec<([i32; 3], u8)> {
        let mut out: Vec<([i32; 3], u8)> = bricks
            .iter()
            .map(|b| {
                let turn = shape(b.shape).unwrap().orientation;
                (std::array::from_fn(|a| 2 * b.min[a] + b.ext[a] as i32), turn)
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_prefab_reads_back_with_every_brick_where_it_was_put() {
        let circle = Form::Circle(Circle {
            radius: 30,
            thickness: 5,
            depth: 6,
            wide: 7,
            long: 0,
            ..Default::default()
        });
        let cube = Form::Cube(Cube { width: 9, depth: 8, height: 7, ..Default::default() });
        let arch = Form::new("arch").unwrap();
        for form in [circle, cube, arch] {
            let bricks = form.bricks(UNPAINTED);
            let bytes = prefab(&Build::of(bricks.clone())).unwrap().to_brz_vec().unwrap();
            assert!(
                read_back(&bytes, 1) == written(&bricks),
                "the prefab does not read back as written"
            );
        }
    }

    #[test]
    fn a_brick_is_sized_in_its_own_frame_and_centred_on_its_cells() {
        // A ramp lying along x: the game's wedge is made along its own z.
        let ramp =
            Brick { min: [2, -4, 0], ext: [10, 1, 3], shape: 0x3f, material: 0, colour: UNPAINTED };
        assert_eq!(shape(ramp.shape).unwrap().kind, Kind::Ramp);
        let made = game_brick(&ramp, 6).unwrap();
        assert_eq!(made.position, Position::new(14, -7, 9));
        let BrickType::Procedural { asset, size } = made.asset else { panic!("not sized") };
        assert_eq!(asset, BString::str("PB_DefaultMicroWedge"));
        let mut sides = [size.x, size.y, size.z];
        sides.sort();
        assert_eq!(sides, [1, 3, 10]);
        assert_eq!(size.z, 10, "its length is along the wedge's own z");
    }

    /// A brick is of its material, at the intensity its alpha says, in the
    /// game's tenths. Plastic has none.
    #[test]
    fn a_brick_is_written_in_its_material() {
        let made = |material, alpha| {
            let brick =
                Brick { min: [0; 3], ext: [1; 3], shape: 0xff, material, colour: [1, 2, 3, alpha] };
            game_brick(&brick, 0).map(|made| (made.material, made.material_intensity))
        };
        let glass = MATERIALS.iter().position(|material| *material.0 == GLASS).unwrap() as u8;
        assert_eq!(made(0, 255).unwrap(), (PLASTIC, 5));
        assert_eq!(made(0, 10).unwrap(), (PLASTIC, USUAL), "plastic has no intensity");
        assert_eq!(made(glass, 128).unwrap(), (GLASS, 5));
        assert_eq!(made(glass, 0).unwrap(), (GLASS, MOST_INTENSE));
        // Every material but plastic has an intensity of its own.
        for material in 1..MATERIALS.len() as u8 {
            assert_eq!(made(material, alpha(7)).unwrap().1, 7);
        }
        assert!(made(MATERIALS.len() as u8, 255).is_err(), "no such material");
        // Core and the renderer name each material by its place here.
        use brickwright_core::brick as at;
        let named = [
            (at::PLASTIC, &PLASTIC),
            (at::GLASS, &GLASS),
            (at::TRANSLUCENT_PLASTIC, &TRANSLUCENT_PLASTIC),
            (at::GLOW, &GLOW),
            (at::METALLIC, &METALLIC),
            (at::HOLOGRAM, &HOLOGRAM),
        ];
        assert!(named.iter().all(|(place, name)| MATERIALS[*place as usize].0 == *name));
        let through: Vec<_> = (0..MATERIALS.len())
            .filter(|&m| at::LOOKS[m].seen_through == at::SeenThrough::ByTransparency)
            .map(|m| MATERIALS[m].0)
            .collect();
        assert_eq!(through, [&GLASS, &TRANSLUCENT_PLASTIC]);
        // Every transparency comes back as it was set.
        assert!((0..=MOST_INTENSE).all(|level| intensity(alpha(level)) == level));
        assert!(slider(glass).is_some() && slider(0).is_none());
        let names: Vec<String> =
            MATERIALS.iter().map(|material| material_name(material.0)).collect();
        assert_eq!(names[..3], ["Plastic", "Glass", "Translucent Plastic"]);
    }

    #[test]
    fn a_chunk_over_the_limit_is_shared_among_grids_and_nothing_moves() {
        // 600 cubes in one chunk and 20 in the next, with at most 250 a chunk.
        let cube = |x: i32, z: i32| Brick {
            min: [x, 0, z],
            ext: [1; 3],
            shape: 0xff,
            material: 0,
            colour: UNPAINTED,
        };
        let mut bricks: Vec<Brick> = (0..600).map(|i| cube(i % 30, i / 30)).collect();
        bricks.extend((0..20).map(|i| cube(1100 + i, 0)));
        let world = game_world(&Build::of(bricks.clone()), 0, 250, true).unwrap();
        let sizes: Vec<usize> = std::iter::once(world.bricks.len())
            .chain(world.grids.iter().map(|g| g.1.len()))
            .collect();
        assert_eq!(sizes, [220, 200, 200], "the main grid keeps a third and the other chunk");
        assert!(world.grids.iter().all(|(grid, _)| grid.frozen));
        // Read back, the grids together hold every brick where it was.
        let bytes = world.to_brz_vec().unwrap();
        let mut all: Vec<([i32; 3], u8)> =
            (1..=3).flat_map(|grid| read_back(&bytes, grid)).collect();
        all.sort();
        assert_eq!(all.len(), bricks.len());
        assert!(all == written(&bricks), "a brick moved or changed");
    }

    #[test]
    fn a_turned_grid_goes_out_as_a_grid_where_it_stands() {
        use crate::editor::Turned;
        let bricks = Form::Cube(Cube { width: 4, depth: 2, height: 3, ..Default::default() })
            .bricks(UNPAINTED);
        let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        let turned =
            Turned { at: [10.0, -20.25, 5.0], turn: quarter, foot: 5.0, bricks: bricks.clone() };
        let world = game_world(
            &Build { turned: vec![turned], ..Build::default() },
            6,
            MOST_IN_A_CHUNK,
            false,
        )
        .unwrap();
        assert!(world.bricks.is_empty());
        let (grid, on_it) = &world.grids[0];
        assert!(grid.frozen);
        assert_eq!((grid.location.x, grid.location.y, grid.location.z), (20.0, -40.5, 16.0));
        assert_eq!((grid.rotation.z, grid.rotation.w), (quarter[2], quarter[3]));
        // The bricks are written as they stand on the grid: the grid
        // carries the place and the turn.
        assert_eq!(on_it.len(), bricks.len());
        let bytes = world.to_brz_vec().unwrap();
        assert!(
            read_back(&bytes, 2) == written(&bricks),
            "the bricks, as they stand on their grid"
        );
    }
}
