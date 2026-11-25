//! Brickwright's core: forms, the one path from a form to its bricks, the
//! bricks' shapes, and which of their faces can be seen. It opens no window
//! and no file, so it builds for native and wasm.

pub mod brick;
pub mod document;
pub mod faces;
pub mod form;
pub mod merge;
pub mod quantise;
pub mod raw;
pub mod region;
pub mod shape;
pub mod solid;
mod taut;

pub use brick::Brick;
