//! Brickwright's core: forms, the one path from a form to its bricks, the
//! bricks' shapes, and which of their faces can be seen. It opens no window
//! and no file, so it builds for native and wasm.

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod brick;
pub mod document;
pub mod fill;
pub mod form;
pub mod geometry;
pub mod solid;

pub use brick::Brick;
