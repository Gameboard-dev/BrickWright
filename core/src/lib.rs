//! Brickwright's core: bricks, their shapes, and which of their faces can be
//! seen. It opens no window and no file, so it builds for native and wasm.

pub mod brick;
pub mod faces;
pub mod raw;
pub mod shape;

pub use brick::Brick;
