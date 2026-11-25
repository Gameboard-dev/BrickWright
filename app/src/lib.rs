//! The Brickwright editor. So far: a scene of bricks in a window with a
//! camera, and hidden mode for pictures and measurements.

pub mod args;
// A web page can put no file on the clipboard and write no world.
#[cfg(not(target_arch = "wasm32"))]
pub mod export;
#[cfg(not(target_arch = "wasm32"))]
pub mod hidden;
pub mod orbit;
pub mod scene;
pub mod window;

use brickwright_core::Brick;
use brickwright_render::glam::Mat4;
use brickwright_render::{Gpu, Renderer};
// `std::time::Instant` on the desktop, the page's clock in a browser, where
// the standard one does not exist. winit already builds this crate.
use web_time::Instant;

/// One event for the log: a level and a sentence, on one line.
pub fn log(level: &str, text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{level}: {text}");
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&format!("{level}: {text}").into());
}

/// What giving a scene to the card took.
pub struct Shown {
    pub bricks: usize,
    pub faces: usize,
    /// Working out which sides can be seen, in milliseconds.
    pub seen_ms: f64,
    /// Sorting the faces into tiles and sending them, in milliseconds.
    pub sent_ms: f64,
}

/// Gives `bricks` to the renderer as its one set.
pub fn show(gpu: &Gpu, renderer: &mut Renderer, bricks: &[Brick]) -> Shown {
    let start = Instant::now();
    let seen = brickwright_core::faces::seen(bricks);
    let seen_ms = start.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let faces = renderer.set_bricks(gpu, 0, bricks, &seen, Mat4::IDENTITY);
    let sent_ms = start.elapsed().as_secs_f64() * 1000.0;
    let shown = Shown { bricks: bricks.len(), faces, seen_ms, sent_ms };
    log(
        "info",
        &format!(
            "{} bricks, {} faces to draw; seen sides {:.0} ms, tiles sent {:.0} ms; card: {}",
            shown.bricks, shown.faces, shown.seen_ms, shown.sent_ms, gpu.name
        ),
    );
    shown
}

/// The web page's entry: the synthetic scene in the page's canvas.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    let options = args::Options { bricks: 400_000, ..Default::default() };
    let bricks = scene::synthetic(options.bricks);
    if let Err(why) = window::run(options, bricks) {
        log("error", &why);
    }
}
