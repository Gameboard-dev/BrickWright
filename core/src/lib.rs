//! Brickwright's core: forms, the one path from a form to its bricks, the
//! bricks' shapes, and which of their faces can be seen. It opens no window
//! and no file, so it builds for native and wasm.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod brick;
pub mod curve;
pub mod document;
pub mod faces;
pub mod form;
pub mod merge;
pub mod numbered;
pub mod overlap;
pub mod quantise;
pub mod raw;
pub mod region;
pub mod shape;
pub mod solid;
mod taut;

pub use brick::Brick;

/// The greatest whole number that divides both.
/// https://en.wikipedia.org/wiki/Euclidean_algorithm
pub(crate) fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}
