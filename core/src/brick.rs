//! One brick on a grid.

use crate::shape::Mask;

/// A brick: a box of microbricks and the shape cut from it.
///
/// Bricks are kept as a plain `Vec<Brick>` per grid. At 24 bytes with no
/// pointers, a pass over a million of them reads 24 MB in order; every pass
/// here reads most fields of each brick, so separate arrays per field would
/// save nothing.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Brick {
    /// The low corner of the box, in microbricks.
    pub min: [i32; 3],
    /// The size of the box, in microbricks. Never zero.
    pub ext: [u16; 3],
    /// Which corners of the box the shape keeps (see [`crate::shape`]).
    pub shape: Mask,
    /// The game's material, as its place in the list export has of them.
    /// 0 is plastic, and it is less than [`MATERIALS`].
    pub material: u8,
    /// Red, green, blue, alpha. The alpha is how far a material that is
    /// seen through is: 255 is not at all.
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
        let share = crate::shape::shape(self.shape).map_or(0, |shape| shape.volume6());
        share as i64 * self.ext.iter().map(|&e| e as i64).product::<i64>()
    }

    /// The brick's mirror image across the plane where coordinate `axis`
    /// is half of `twice`.
    pub fn across(&self, axis: usize, twice: i32) -> Brick {
        let mut min = self.min;
        min[axis] = twice - self.min[axis] - self.ext[axis] as i32;
        // Each corner changes places with the one across the brick from it.
        let shape = (0..8u8)
            .filter(|c| self.shape >> c & 1 == 1)
            .fold(0, |mask, c| mask | 1 << (c ^ 1 << axis));
        Brick { min, shape, ..*self }
    }

    /// The brick turned about the origin by one of the game's orientations.
    /// Its box stays on the lattice, and its shape turns with it.
    pub fn turned(&self, orientation: u8) -> Brick {
        let turn = crate::shape::ORIENTATIONS[orientation as usize % 24];
        let (low, high) = (self.min, self.max());
        let ends: [(i32, i32); 3] = std::array::from_fn(|i| turn.stretch(i, low, high));
        Brick {
            min: ends.map(|(low, _)| low),
            ext: ends.map(|(low, high)| (high - low) as u16),
            shape: turn.mask(self.shape),
            ..*self
        }
    }

    /// Whether other bricks can be seen through this one: it is of a
    /// material that is seen through, at a transparency above 0. The alpha
    /// alone does not say so, since the other materials keep their own
    /// intensity there: a Glow brick at 5 has an alpha of 127, and is solid.
    pub fn is_glass(&self) -> bool {
        properties(self.material).sees_through && self.colour[3] < 255
    }

    /// Whether this brick and `other` are one glass: both seen through, of
    /// one material and one colour, intensity and all. Where two such bricks
    /// touch there is no pane between them, so a form of them is drawn as
    /// one shell (see [`crate::faces`]).
    pub fn one_glass(&self, other: &Brick) -> bool {
        self.glass().is_some_and(|glass| other.glass() == Some(glass))
    }

    /// Which glass the brick is, as one number, if it is seen through: its
    /// material and its colour. Two bricks are [`Brick::one_glass`] when
    /// this is the same for both, and it can be kept in a set.
    pub fn glass(&self) -> Option<u64> {
        let colour = u32::from_le_bytes(self.colour) as u64;
        self.is_glass().then_some((self.material as u64) << 32 | colour)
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
    /// not a brick this program can draw: an unknown shape or an empty box.
    pub fn from_bytes(b: &[u8; Self::BYTES]) -> Option<Brick> {
        let brick = Brick {
            min: std::array::from_fn(|a| i32::from_le_bytes([0, 1, 2, 3].map(|i| b[4 * a + i]))),
            ext: std::array::from_fn(|a| u16::from_le_bytes([b[12 + 2 * a], b[13 + 2 * a]])),
            shape: b[18],
            material: b[19],
            colour: [b[20], b[21], b[22], b[23]],
        };
        let sound = crate::shape::shape(brick.shape).is_some()
            && brick.ext.iter().all(|&e| e > 0)
            // far inside i32, so no later sum of a corner and a size overflows
            && brick.min.iter().all(|&m| m.abs() < 1 << 28);
        sound.then_some(brick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brick_survives_its_bytes() {
        let brick = Brick {
            min: [-5, 70_000, 3],
            ext: [1, 300, 65_535],
            shape: 0x77,
            material: 2,
            colour: [1, 2, 3, 128],
        };
        assert_eq!(Brick::from_bytes(&brick.to_bytes()), Some(brick));
        assert_eq!(std::mem::size_of::<Brick>(), Brick::BYTES);
    }

    /// Only a material that is seen through is, and only below full alpha:
    /// the other materials keep their intensity in the alpha too.
    #[test]
    fn only_glass_and_translucent_plastic_are_seen_through() {
        let brick = |material, alpha| Brick {
            min: [0; 3],
            ext: [1; 3],
            shape: 0xff,
            material,
            colour: [9, 9, 9, alpha],
        };
        for material in 0..MATERIALS as u8 {
            let through = [GLASS, TRANSLUCENT_PLASTIC].contains(&material);
            assert_eq!(brick(material, 127).is_glass(), through, "material {material}");
            assert!(!brick(material, 255).is_glass(), "material {material} at full alpha");
        }
    }

    #[test]
    fn hostile_bytes_are_refused() {
        let good = Brick { min: [0; 3], ext: [1; 3], shape: 0xff, material: 0, colour: [0; 4] };
        let bad = [
            Brick { shape: 0x03, ..good },           // a flat mask is no shape
            Brick { ext: [1, 0, 1], ..good },        // an empty box
            Brick { min: [i32::MAX, 0, 0], ..good }, // would overflow min + ext
        ];
        for brick in bad {
            assert_eq!(Brick::from_bytes(&brick.to_bytes()), None, "{brick:?}");
        }
    }
}

/// How many materials the game has. A brick's material is its place in
/// the list of them that export has, which is this long, so anything read
/// from outside, as a save is, must be under it.
pub const MATERIALS: usize = 6;

/// Each material by its place in that list (`app/src/export/mod.rs`,
/// `MATERIALS`, whose test checks they agree). The renderer's shader has
/// the same numbers (`render/src/shaders/brick.wgsl`, checked by a test
/// in `render/src/pipelines.rs`).
pub const PLASTIC: u8 = 0;
pub const GLASS: u8 = 1;
pub const TRANSLUCENT_PLASTIC: u8 = 2;
pub const GLOW: u8 = 3;
pub const METALLIC: u8 = 4;
pub const HOLOGRAM: u8 = 5;

/// What a material does, wherever that matters: one row of [`PROPERTIES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Properties {
    /// Bricks behind it can be seen through it, by its intensity, which is
    /// its transparency. At transparency 0 it is solid.
    pub sees_through: bool,
}

/// Each material's properties, by its place in the list. Code that
/// depends on what a material does asks these, and never names materials,
/// so a property is decided here once.
pub const PROPERTIES: [Properties; MATERIALS] = {
    let plain = Properties { sees_through: false };
    let through = Properties { sees_through: true };
    [plain, through, through, plain, plain, plain]
};

/// The properties of a material, by its place; those of plastic for a
/// place past the list, which nothing read from outside has (see
/// [`MATERIALS`]).
pub fn properties(material: u8) -> Properties {
    PROPERTIES.get(material as usize).copied().unwrap_or(PROPERTIES[PLASTIC as usize])
}
