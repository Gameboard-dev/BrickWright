//! Exact geometry, before anything is laid on the lattice: smooth curves
//! through control points, flat regions, and the arithmetic of points and
//! vectors the rest of the crate shares.

pub mod curve;
pub mod region;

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
