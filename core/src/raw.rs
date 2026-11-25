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

/// Reads a raw brick file, or says in words why it is not one.
pub fn decode(bytes: &[u8]) -> Result<Vec<Brick>, String> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err("it does not start with the raw brick header BWRAW1".into());
    }
    let count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let body = &bytes[HEADER..];
    if count > MOST {
        return Err(format!("it claims {count} bricks, more than the {MOST} allowed"));
    }
    if body.len() != count * Brick::BYTES {
        return Err(format!(
            "it claims {count} bricks but holds {} bytes of them, not {}",
            body.len(),
            count * Brick::BYTES
        ));
    }
    body.chunks_exact(Brick::BYTES)
        .enumerate()
        .map(|(i, b)| {
            Brick::from_bytes(b.try_into().expect("chunks are one brick long")).ok_or_else(|| {
                format!("brick {i} has an unknown shape, an empty box or a place out of range")
            })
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
    fn damaged_files_are_refused_in_words() {
        let good = encode(&bricks());
        let mut wrong_magic = good.clone();
        wrong_magic[0] = b'X';
        let mut huge = good.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut bad_shape = good.clone();
        bad_shape[HEADER + 18] = 0x01;
        for bad in [&good[..5], &good[..good.len() - 1], &wrong_magic, &huge, &bad_shape] {
            assert!(decode(bad).is_err());
        }
    }
}
