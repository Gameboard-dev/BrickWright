//! How the editor runs: in a window, or hidden with no window for pictures
//! and measurements; the frame both draw, and how often the window draws
//! it and rests in the background.

#[cfg(not(target_arch = "wasm32"))]
pub mod hidden;
pub mod pace;
pub mod rest;
pub mod shell;
pub mod window;
