//! Brickwright's renderer: brick sets in, frames out, through wgpu alone.
//!
//! The same code draws in a window, in a browser (WebGPU) and with no window
//! at all (tests, screenshots, measurements). It uses no feature that one of
//! those lacks: no mesh shaders, no compute pass, no indirect draws. The
//! speed comes from giving the card little to do (see [`tiles`]).

// Memory safety is the compiler's to check here: no unsafe code at all.
#![forbid(unsafe_code)]

pub mod camera;
mod faults;
mod gpu;
pub mod graphics;
// Reading a picture back waits for the card, which a browser forbids.
mod occlusion;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod pipelines;
mod post;
mod renderer;
mod ssr;
mod through;
pub mod tiles;

pub use camera::{Camera, Sun};
pub use faults::{Fault, Faults};
pub use glam;
pub use gpu::{Fallback, Gpu, GpuError, ReadError};
pub use graphics::{Allowed, Graphics};
#[cfg(not(target_arch = "wasm32"))]
pub use offscreen::Offscreen;
pub use renderer::{ball, line, Drawn, Mark, Renderer, Rows, Slice, MOVES_EVERY};
pub use wgpu;
