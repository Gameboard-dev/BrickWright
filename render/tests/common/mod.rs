//! What the picture tests share: a card, bricks, and pictures of them.

// Each test file is its own program and uses only some of these, so the
// rest are unused in it.
#![allow(dead_code)]

use brickwright_core::brick::alpha;
use brickwright_core::Brick;
use brickwright_render::glam::Vec3;
use brickwright_render::{Allowed, Camera, Gpu, Graphics, Offscreen, Renderer, Shadows};

pub const SIZE: (u32, u32) = (320, 240);

/// A card a test draws with, used by one test at a time where that is
/// needed; it is used as a [`Gpu`].
///
/// Mesa's lavapipe, Linux's software renderer and what GitHub's Linux
/// machines draw with, crashes (SIGSEGV) when several tests in one process
/// draw with it from their own threads at once: two runs in three of
/// `render/tests/materials.rs` on Mesa 26, and every run on GitHub's
/// machines, while one test at a time never did. So on Linux each test
/// holds a lock while it has its card. Elsewhere the tests run side by side
/// as cargo runs them.
pub struct Card {
    gpu: Gpu,
    _turn: Turn,
}

#[cfg(target_os = "linux")]
type Turn = std::sync::MutexGuard<'static, ()>;
#[cfg(not(target_os = "linux"))]
type Turn = ();

/// Waits for this test's turn with the card, on Linux (see [`Card`]). A
/// test that failed while it had the card leaves the lock poisoned, which
/// says nothing about the card, so the next test takes it all the same.
fn turn() -> Turn {
    #[cfg(target_os = "linux")]
    {
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl std::ops::Deref for Card {
    type Target = Gpu;
    fn deref(&self) -> &Gpu {
        &self.gpu
    }
}

pub fn gpu() -> Card {
    // A struct's fields are made in the order written: the turn is taken
    // before the card is opened.
    Card {
        _turn: turn(),
        gpu: pollster::block_on(Gpu::hidden(false)).expect("these tests need a graphics card"),
    }
}

/// The software renderer, as a computer with no card draws: WARP on
/// Windows.
pub fn software() -> Card {
    Card { _turn: turn(), gpu: pollster::block_on(Gpu::hidden(true)).expect("Windows has a software renderer") }
}

/// What the picture tests draw with: the card's best, with shadows and
/// plastic's sheen on even where the best leaves them out. The tests are
/// of how things look in sun and shadow, and they also run where there is
/// no graphics card, as on GitHub's machines, whose software renderers'
/// best leaves both out.
pub fn lit(gpu: &Gpu) -> Graphics {
    let best = Allowed::of(gpu, Offscreen::FORMAT).best();
    let shadows = if best.shadows == Shadows::Soft { Shadows::Soft } else { Shadows::Hard };
    Graphics { shadows, sheen: true, ..best }
}

/// A renderer that draws as [`lit`] says.
pub fn renderer(gpu: &Gpu) -> Renderer {
    Renderer::with(gpu, Offscreen::FORMAT, lit(gpu))
}

pub fn cube(min: [i32; 3], ext: [u16; 3], colour: [u8; 3]) -> Brick {
    let [r, g, b] = colour;
    Brick { min, ext, shape: 0xff, material: 0, colour: [r, g, b, 255] }
}

/// A brick of `material` at `intensity`, from 0 to 10 as its slider has
/// it, kept in the colour's alpha as the editor keeps it.
pub fn made_of(brick: Brick, material: u8, intensity: u8) -> Brick {
    let [r, g, b, _] = brick.colour;
    Brick { material, colour: [r, g, b, alpha(intensity)], ..brick }
}

/// The picture `renderer` draws of what it holds, from `camera`, as rows
/// of RGBA.
pub fn draw(gpu: &Gpu, renderer: &mut Renderer, camera: &Camera) -> Vec<u8> {
    let target = Offscreen::new(gpu, SIZE);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(gpu, &mut encoder, &target.view, SIZE, camera);
    gpu.queue.submit([encoder.finish()]);
    target.read(gpu).expect("the picture is read back")
}

pub fn pixel(picture: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = 4 * (y * SIZE.0 + x) as usize;
    [picture[at], picture[at + 1], picture[at + 2]]
}

/// The pixel a point of the world is seen at from `camera`.
pub fn seen_at(camera: &Camera, world: Vec3) -> (u32, u32) {
    let clip = camera.view_proj(SIZE.0 as f32 / SIZE.1 as f32) * world.extend(1.0);
    let (x, y) = (clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
    let seen = clip.w > 0.0 && (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y);
    assert!(seen, "{world} is out of view");
    ((x * SIZE.0 as f32) as u32, (y * SIZE.1 as f32) as u32)
}

/// The colour a point of the world is drawn in.
pub fn colour_at(picture: &[u8], camera: &Camera, world: Vec3) -> [u8; 3] {
    let (x, y) = seen_at(camera, world);
    pixel(picture, x, y)
}

pub fn brightness(rgb: [u8; 3]) -> u32 {
    rgb.iter().map(|&c| c as u32).sum()
}

/// How much redder than its other two channels a colour is.
pub fn redness(rgb: [u8; 3]) -> i32 {
    rgb[0] as i32 - (rgb[1] as i32 + rgb[2] as i32) / 2
}

/// Whether a colour is plainly red: its red well over each of the others.
pub fn reddish(rgb: [u8; 3]) -> bool {
    rgb[0] as u32 > rgb[1] as u32 + 60 && rgb[0] as u32 > rgb[2] as u32 + 60
}

/// How far apart two colours are: the most any channel differs by.
pub fn apart(a: [u8; 3], b: [u8; 3]) -> u8 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
}
