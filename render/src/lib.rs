//! Brickwright's renderer: brick sets in, frames out, through wgpu alone.
//!
//! The same code draws in a window, in a browser (WebGPU) and with no window
//! at all (tests, screenshots, measurements). It uses no feature that one of
//! those lacks: no mesh shaders, no compute pass, no indirect draws. The
//! speed comes from giving the card little to do (see [`scene::tiles`]).

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

mod card;
mod effects;
pub mod graphics;
pub mod scene;

pub use card::faults::{Fault, Faults};
#[cfg(not(target_arch = "wasm32"))]
pub use card::offscreen::Offscreen;
pub use card::{Fallback, Gpu, GpuError, ReadError};
pub use glam;
pub use graphics::{Allowed, Graphics, Shadows};
pub use scene::camera::{Camera, Sun};
pub use scene::{ball, line, Drawn, Mark, Renderer, Rows, Slice, MOVES_EVERY};
pub use wgpu;
