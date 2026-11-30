//! Brickwright's core: forms, the one path from a form to its bricks, the
//! bricks' shapes, and which of their faces can be seen. It opens no window
//! and no file, so it builds for native and wasm.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod brick;
pub mod curve;
pub mod document;
pub mod faces;
pub mod fill;
pub mod form;
pub mod hull;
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

/// The cross product of two vectors in the plane: twice the area of the
/// triangle they span, positive where `b` turns left from `a`.
pub(crate) fn cross<T>(a: [T; 2], b: [T; 2]) -> T
where
    T: Copy + std::ops::Mul<Output = T> + std::ops::Sub<Output = T>,
{
    a[0] * b[1] - a[1] * b[0]
}

/// The difference of two points in space, `a` less `b`.
pub(crate) fn sub3<T: Copy + std::ops::Sub<Output = T>>(a: [T; 3], b: [T; 3]) -> [T; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The cross product of two vectors in space.
pub(crate) fn cross3<T>(a: [T; 3], b: [T; 3]) -> [T; 3]
where
    T: Copy + std::ops::Mul<Output = T> + std::ops::Sub<Output = T>,
{
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The dot product of two vectors in space.
pub(crate) fn dot3<T>(a: [T; 3], b: [T; 3]) -> T
where
    T: Copy + std::ops::Mul<Output = T> + std::ops::Add<Output = T>,
{
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The greatest whole number that divides both.
/// https://en.wikipedia.org/wiki/Euclidean_algorithm
pub(crate) fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}
