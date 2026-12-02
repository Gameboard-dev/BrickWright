//! One brick on a grid.

use crate::brick::shape::Mask;

pub mod faces;
pub mod hull;
pub mod raw;
pub mod shape;

/// A brick: a box on a lattice and the shape cut from it.
///
/// A form builds its bricks in whole microbricks about its own origin, and
/// the document gives them in cells, the game's unit of place: half a
/// microbrick, so that a brick's sides are even (see
/// [`crate::document`]). Every pass over bricks, such as merging, faces
/// and overlap, works the same in either.
///
/// Bricks are kept as a plain `Vec<Brick>` per grid. At 24 bytes with no
/// pointers, a pass over a million of them reads 24 MB in order; every pass
/// here reads most fields of each brick, so separate arrays per field would
/// save nothing.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Brick {
    /// The low corner of the box.
    pub min: [i32; 3],
    /// The size of the box. Never zero.
    pub ext: [u16; 3],
    /// Which corners of the box the shape keeps (see [`crate::brick::shape`]).
    pub shape: Mask,
    /// The game's material, as its place in the list export has of them.
    /// 0 is plastic, and it is less than [`MATERIALS`].
    pub material: u8,
    /// Red, green, blue, alpha. The alpha keeps the material's intensity,
    /// whatever the material (see [`intensity`]): 255 is 0, which for
    /// Glass is not seen through at all.
    pub colour: [u8; 4],
}

impl Brick {
    /// The size of one brick in a raw brick file, and in memory.
    pub const BYTES: usize = 24;

    /// The high corner of the box, exclusive.
    pub fn max(&self) -> [i32; 3] {
        std::array::from_fn(|a| self.min[a] + self.ext[a] as i32)
    }

    /// Six times the brick's volume, in cubic microbricks: a whole number
    /// for every shape.
    pub fn volume6(&self) -> i64 {
        let share = crate::brick::shape::shape(self.shape).map_or(0, |shape| shape.volume6());
        share as i64 * self.ext.iter().map(|&e| e as i64).product::<i64>()
    }

    /// The brick's mirror image across the plane where coordinate `axis`
    /// is half of `twice`.
    pub fn across(&self, axis: usize, twice: i32) -> Brick {
        let mut min = self.min;
        min[axis] = twice - self.min[axis] - self.ext[axis] as i32;
        // Each corner changes places with the one across the brick from it.
        let shape = (0..8u8).filter(|c| self.shape >> c & 1 == 1).fold(0, |mask, c| mask | 1 << (c ^ 1 << axis));
        Brick { min, shape, ..*self }
    }

    /// The brick turned about the origin by one of the game's orientations.
    /// Its box stays on the lattice, and its shape turns with it.
    pub fn turned(&self, orientation: u8) -> Brick {
        let turn = crate::brick::shape::ORIENTATIONS[orientation as usize % 24];
        let (low, high) = (self.min, self.max());
        let ends: [(i32, i32); 3] = std::array::from_fn(|i| turn.stretch(i, low, high));
        Brick {
            min: ends.map(|(low, _)| low),
            ext: ends.map(|(low, high)| (high - low) as u16),
            shape: turn.mask(self.shape),
            ..*self
        }
    }

    /// Whether other bricks can be seen through this one, as its material's
    /// [`Look::seen_through`] says: Glass and Translucent Plastic at a
    /// transparency above 0, a hologram always. The alpha alone does not say
    /// so, since the other materials keep their own intensity there: a Glow
    /// brick at 5 has an alpha of 127, and is solid.
    pub fn seen_through(&self) -> bool {
        match look(self.material).seen_through {
            SeenThrough::Never => false,
            SeenThrough::ByTransparency => self.colour[3] < 255,
            SeenThrough::Always => true,
        }
    }

    /// Whether this brick and `other` are seen through and of one kind: one
    /// material and one colour, intensity and all. Where two such bricks
    /// touch there is no pane between them, so a form of them is drawn as
    /// one shell (see [`crate::brick::faces`]).
    pub fn one_kind_seen_through(&self, other: &Brick) -> bool {
        self.kind_seen_through().is_some_and(|kind| other.kind_seen_through() == Some(kind))
    }

    /// Which kind of brick seen through this is, as one number, if it is
    /// seen through: its material and its colour. Two bricks are
    /// [`Brick::one_kind_seen_through`] when this is the same for both, and
    /// it can be kept in a set.
    pub fn kind_seen_through(&self) -> Option<u64> {
        let colour = u32::from_le_bytes(self.colour) as u64;
        self.seen_through().then_some((self.material as u64) << 32 | colour)
    }

    /// The brick as it is stored in a raw brick file: little-endian fields in
    /// declaration order.
    pub fn to_bytes(&self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        for a in 0..3 {
            out[4 * a..4 * a + 4].copy_from_slice(&self.min[a].to_le_bytes());
            out[12 + 2 * a..14 + 2 * a].copy_from_slice(&self.ext[a].to_le_bytes());
        }
        out[18] = self.shape;
        out[19] = self.material;
        out[20..24].copy_from_slice(&self.colour);
        out
    }

    /// Reads a brick written by [`Brick::to_bytes`]. `None` if the bytes are
    /// not a brick this program can draw: an unknown shape, an empty box, a
    /// side longer than [`LONGEST_READ`] or a corner out of reach.
    pub fn from_bytes(b: &[u8; Self::BYTES]) -> Option<Brick> {
        let brick = Brick {
            min: std::array::from_fn(|a| i32::from_le_bytes([0, 1, 2, 3].map(|i| b[4 * a + i]))),
            ext: std::array::from_fn(|a| u16::from_le_bytes([b[12 + 2 * a], b[13 + 2 * a]])),
            shape: b[18],
            material: b[19],
            colour: [b[20], b[21], b[22], b[23]],
        };
        let sound = crate::brick::shape::shape(brick.shape).is_some()
            && brick.ext.iter().all(|&e| e > 0 && e <= LONGEST_READ)
            && within_reach(brick.min);
        sound.then_some(brick)
    }
}

/// How far from the origin the low corner of a brick read from outside
/// the program may lie, along each axis: in microbricks in a raw brick
/// file, and in cells in the game's files. It is far inside `i32`, so that
/// no later sum of a corner and sizes overflows, even once a raw file's
/// corner is doubled to cells: a brick's size is at most `u16::MAX`.
pub const FARTHEST: i32 = 1 << 28;

/// The longest side a brick read from a raw brick file may have, in
/// microbricks. The file's bricks are in whole microbricks, and the editor
/// doubles them to cells (see [`crate::document::in_cells`]), where a side
/// is at most `u16::MAX`. The game's own longest brick, 4,000 microbricks,
/// is far shorter.
pub const LONGEST_READ: u16 = u16::MAX / 2;

/// Whether a corner lies within [`FARTHEST`] of the origin along every
/// axis. `unsigned_abs` because `i32::MIN.abs()` overflows.
pub fn within_reach(corner: [i32; 3]) -> bool {
    corner.iter().all(|&m| m.unsigned_abs() < FARTHEST.unsigned_abs())
}

/// How many materials the game has. A brick's material is its place in
/// the list of them that export has, which is this long, so anything read
/// from outside, as a save is, must be under it.
pub const MATERIALS: usize = 6;

/// Each material by its place in that list (`app/src/export/mod.rs`,
/// `MATERIALS`, whose test checks they agree). The renderer's shader has
/// the same numbers (`render/src/shaders/scene/brick.wgsl`, checked by a test
/// in `render/src/scene/pipelines.rs`).
pub const PLASTIC: u8 = 0;
pub const GLASS: u8 = 1;
pub const TRANSLUCENT_PLASTIC: u8 = 2;
pub const GLOW: u8 = 3;
pub const METALLIC: u8 = 4;
pub const HOLOGRAM: u8 = 5;

/// What a material does, wherever that matters: one row of [`LOOKS`]. Code
/// that depends on what a material does asks this, and never names
/// materials, so each property is decided here once. Each material's own
/// colours are its shader's (`render/src/shaders/scene/materials.wgsl`); this
/// says which bricks are seen through and what passes and frames a
/// material needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Whether, and when, bricks behind it are seen through it.
    pub seen_through: SeenThrough,
    /// It mirrors what is round it, which can be drawn only from the
    /// picture of everything else: a pass after the picture.
    pub reflects: bool,
    /// Its look moves, so frames are drawn over time while it is in view.
    pub animated: bool,
}

/// When bricks of a material are seen through (see [`Brick::seen_through`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeenThrough {
    /// Never: the material is solid.
    Never,
    /// By its intensity, which is its transparency: at 0 it is solid, as
    /// Glass and Translucent Plastic are.
    ByTransparency,
    /// At every intensity, which is how opaque it is: a hologram is light
    /// with no body.
    Always,
}

/// The plain look: solid and still.
const PLAIN: Look = Look { seen_through: SeenThrough::Never, reflects: false, animated: false };

/// Each material's look, by its place in the list.
pub const LOOKS: [Look; MATERIALS] = [
    // Plastic
    PLAIN,
    // Glass
    Look { seen_through: SeenThrough::ByTransparency, ..PLAIN },
    // Translucent Plastic
    Look { seen_through: SeenThrough::ByTransparency, ..PLAIN },
    // Glow
    PLAIN,
    // Metallic
    Look { reflects: true, ..PLAIN },
    // Hologram: seen through, and its bands move.
    Look { seen_through: SeenThrough::Always, animated: true, ..PLAIN },
];

/// A material's intensity runs from 0 to this, as its slider in the game
/// does.
pub const MOST_INTENSE: u8 = 10;

/// A brick's intensity, kept in its colour's alpha: 255 is 0, which is
/// glass not seen through at all, and 0 is [`MOST_INTENSE`]. So the
/// intensity is the alpha's distance from 255 in tenths, rounded. The
/// renderer's shader reads it the same way (`intensity_of` in
/// `render/src/shaders/scene/brick.wgsl`).
pub fn intensity(alpha: u8) -> u8 {
    (((255 - alpha as u32) * MOST_INTENSE as u32 + 127) / 255) as u8
}

/// The alpha that keeps an intensity (see [`intensity`]).
pub fn alpha(intensity: u8) -> u8 {
    255 - ((intensity.min(MOST_INTENSE) as u32 * 255 + 5) / MOST_INTENSE as u32) as u8
}

/// The look of a material by its place; plastic's for a place past the
/// list, which nothing read from outside has (see [`MATERIALS`]).
pub fn look(material: u8) -> Look {
    LOOKS.get(material as usize).copied().unwrap_or(PLAIN)
}

/// The materials whose look has `property`, one bit each by place: to ask
/// at once whether any of a tile's materials has it.
pub fn having(property: impl Fn(&Look) -> bool) -> u8 {
    (0..MATERIALS).filter(|&m| property(&LOOKS[m])).fold(0, |bits, m| bits | 1 << m)
}

/// What the forms' tests measure their bricks by.
#[cfg(test)]
pub(crate) mod measure {
    use super::Brick;

    /// The bricks' volume, in cubic microbricks, exactly.
    pub fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// Whether the bricks are their own mirror image across the middle of
    /// their box along `axis`.
    pub fn mirrors(bricks: &[Brick], axis: usize) -> bool {
        let low = bricks.iter().map(|b| b.min[axis]).min().unwrap();
        let high = bricks.iter().map(|b| b.max()[axis]).max().unwrap();
        let key = |b: &Brick| (b.min, b.ext, b.shape);
        let mut images: Vec<_> = bricks.iter().map(|b| key(&b.across(axis, low + high))).collect();
        let mut own: Vec<_> = bricks.iter().map(key).collect();
        images.sort_unstable();
        own.sort_unstable();
        images == own
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brick_survives_its_bytes() {
        let brick = Brick {
            min: [-5, 70_000, 3],
            ext: [1, 300, LONGEST_READ],
            shape: 0x77,
            material: 2,
            colour: [1, 2, 3, 128],
        };
        assert_eq!(Brick::from_bytes(&brick.to_bytes()), Some(brick));
        assert_eq!(std::mem::size_of::<Brick>(), Brick::BYTES);
    }

    /// Glass and Translucent Plastic are seen through only below full alpha,
    /// a hologram at every alpha, and nothing else at any: the other
    /// materials keep their intensity in the alpha too.
    #[test]
    fn only_glass_translucent_plastic_and_hologram_are_seen_through() {
        let brick =
            |material, alpha| Brick { min: [0; 3], ext: [1; 3], shape: 0xff, material, colour: [9, 9, 9, alpha] };
        for material in 0..MATERIALS as u8 {
            let through = [GLASS, TRANSLUCENT_PLASTIC, HOLOGRAM].contains(&material);
            assert_eq!(brick(material, 127).seen_through(), through, "material {material}");
            let at_full = brick(material, 255).seen_through();
            assert_eq!(at_full, material == HOLOGRAM, "material {material} at full alpha");
        }
    }

    /// A material past the list is drawn plain, and `having` gives one bit
    /// for each material with the property.
    #[test]
    fn each_material_has_its_look() {
        assert_eq!(look(MATERIALS as u8), look(PLASTIC));
        assert_eq!(having(|look| look.reflects), 1 << METALLIC);
        assert_eq!(having(|look| look.animated), 1 << HOLOGRAM);
        let through = LOOKS.iter().filter(|look| look.seen_through != SeenThrough::Never).count();
        let bits = having(|look| look.seen_through != SeenThrough::Never);
        assert_eq!(bits.count_ones() as usize, through);
    }

    /// Every intensity comes back from its alpha as it was set, and the
    /// ends are where the game has them.
    #[test]
    fn an_intensity_survives_its_alpha() {
        assert!((0..=MOST_INTENSE).all(|level| intensity(alpha(level)) == level));
        assert_eq!((alpha(0), alpha(MOST_INTENSE)), (255, 0));
        assert_eq!(intensity(128), 5);
    }

    #[test]
    fn hostile_bytes_are_refused() {
        let good = Brick { min: [0; 3], ext: [1; 3], shape: 0xff, material: 0, colour: [0; 4] };
        let bad = [
            Brick { shape: 0x03, ..good },                   // a flat mask is no shape
            Brick { ext: [1, 0, 1], ..good },                // an empty box
            Brick { min: [i32::MAX, 0, 0], ..good },         // would overflow min + ext
            Brick { min: [0, i32::MIN, 0], ..good },         // whose abs() overflows
            Brick { min: [0, 0, FARTHEST], ..good },         // just out of reach
            Brick { ext: [1, LONGEST_READ + 1, 1], ..good }, // too long in cells
        ];
        for brick in bad {
            assert_eq!(Brick::from_bytes(&brick.to_bytes()), None, "{brick:?}");
        }
        // The longest side that is read fits in cells, doubled.
        let long = Brick { ext: [LONGEST_READ; 3], min: [FARTHEST - 1; 3], ..good };
        let read = Brick::from_bytes(&long.to_bytes()).expect("as long as is read");
        assert_eq!(crate::document::in_cells(read).ext, [u16::MAX - 1; 3]);
    }
}
