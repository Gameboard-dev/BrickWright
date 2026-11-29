//! Raw brick files: a list of bricks and nothing else.
//!
//! The format exists to carry scenes between programs for measuring and
//! testing, such as a landscape built by the old editor. It is not a save
//! format. A file is the eight bytes of [`MAGIC`], the number of bricks as a
//! little-endian u32, then each brick as [`Brick::to_bytes`] writes it.

use crate::Brick;

pub const MAGIC: &[u8; 8] = b"BWRAW1\0\0";
const HEADER: usize = 12;

/// The most bricks a raw file may hold: 16 million, a 384 MB file. A file
/// is input from outside the program, so its size is bounded before any of
/// it is trusted.
pub const MOST: usize = 1 << 24;

pub fn encode(bricks: &[Brick]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + bricks.len() * Brick::BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(bricks.len() as u32).to_le_bytes());
    bricks.iter().for_each(|b| out.extend_from_slice(&b.to_bytes()));
    out
}

/// Why bytes are not a raw brick file. The program says it in words; this
/// crate has none of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawError {
    /// It does not start with [`MAGIC`].
    Header,
    /// It claims `count` bricks, more than [`MOST`].
    TooMany { count: usize },
    /// It claims `count` bricks, but holds `bytes` bytes of them where
    /// that many take `wanted`.
    Length { count: usize, bytes: usize, wanted: usize },
    /// The brick at `index` has an unknown shape, an empty box or a place
    /// out of range.
    Brick { index: usize },
}

/// Reads a raw brick file, or says why it is not one.
pub fn decode(bytes: &[u8]) -> Result<Vec<Brick>, RawError> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err(RawError::Header);
    }
    let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let body = &bytes[HEADER..];
    if count > MOST {
        return Err(RawError::TooMany { count });
    }
    if body.len() != count * Brick::BYTES {
        return Err(RawError::Length { count, bytes: body.len(), wanted: count * Brick::BYTES });
    }
    body.chunks_exact(Brick::BYTES)
        .enumerate()
        .map(|(index, b)| {
            Brick::from_bytes(b.try_into().expect("chunks are one brick long"))
                .ok_or(RawError::Brick { index })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bricks() -> Vec<Brick> {
        (0..5)
            .map(|i| Brick {
                min: [i, -i, 7 * i],
                ext: [1 + i as u16, 2, 3],
                shape: [0xff, 0x77, 0x17, 0x07, 0x7f][i as usize],
                material: 0,
                colour: [i as u8, 0, 0, 255],
            })
            .collect()
    }

    #[test]
    fn a_file_reads_back_as_written() {
        assert_eq!(decode(&encode(&bricks())), Ok(bricks()));
        assert_eq!(decode(&encode(&[])), Ok(vec![]));
    }

    #[test]
    fn damaged_files_are_refused_with_what_is_wrong() {
        let good = encode(&bricks());
        let mut wrong_magic = good.clone();
        wrong_magic[0] = b'X';
        let mut huge = good.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut bad_shape = good.clone();
        bad_shape[HEADER + 18] = 0x01;
        let short =
            RawError::Length { count: 5, bytes: 5 * Brick::BYTES - 1, wanted: 5 * Brick::BYTES };
        let refused = [
            (&good[..5], RawError::Header),
            (&good[..good.len() - 1], short),
            (&wrong_magic[..], RawError::Header),
            (&huge[..], RawError::TooMany { count: u32::MAX as usize }),
            (&bad_shape[..], RawError::Brick { index: 0 }),
        ];
        for (bad, why) in refused {
            assert_eq!(decode(bad), Err(why));
        }
    }
}
