//! The renderer's frames: what it draws with each graphics setting and on
//! each card, and what a frame costs. These tests need a graphics card.

mod common;

use brickwright_core::brick;
use brickwright_core::brick::faces::{seen, Seen};
use brickwright_core::form::{Form, UNPAINTED};
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::wgpu;
use brickwright_render::{line, Allowed, Camera, Fault, Gpu, Graphics, Offscreen, Renderer, Slice};
use common::*;

/// A picture of a red cube in the middle of the view, drawn as `graphics`
/// says.
fn red_cube(gpu: &Gpu, graphics: Graphics) -> Vec<u8> {
    let mut renderer = Renderer::with(gpu, Offscreen::FORMAT, graphics);
    let brick = cube([-5; 3], [10; 3], [220, 20, 20]);
    renderer.set_bricks(gpu, 0, &[brick], &Seen::every_side(&[brick]), Mat4::IDENTITY);
    draw(gpu, &mut renderer, &Camera::orbit(Vec3::ZERO, 0.5, 0.4, 40.0))
}

/// The middle pixel: red where the cube is.
fn middle(picture: &[u8]) -> [u8; 3] {
    pixel(picture, SIZE.0 / 2, SIZE.1 / 2)
}

/// Drawn with `samples` samples a pixel and the scene `shrink` times
/// smaller, with shadows.
fn graphics(samples: u32, shrink: u32) -> Graphics {
    Graphics { samples, shrink, shadows: true, soft_shadows: false, occlusion: false, sheen: false }
}

/// A card that cannot smooth edges draws with one sample a pixel, into
/// the target itself: the picture is the same away from the edges.
#[test]
fn one_sample_a_pixel_draws_the_same_picture() {
    let gpu = gpu();
    let (smooth, plain) = (red_cube(&gpu, graphics(4, 1)), red_cube(&gpu, graphics(1, 1)));
    let (smooth, plain) = (middle(&smooth), middle(&plain));
    assert!(reddish(smooth) && reddish(plain), "{smooth:?} {plain:?}");
    assert!(apart(smooth, plain) <= 2, "{smooth:?} against {plain:?}");
}

/// On Windows, a computer whose card cannot draw draws on the processor
/// with Windows' own software renderer, and the picture is still drawn.
#[cfg(windows)]
#[test]
fn the_software_renderer_draws_the_picture() {
    let gpu = software();
    assert!(gpu.software(), "{} is the processor", gpu.name);
    // As a computer with no card draws: one sample a pixel. The scene
    // drawn smaller and stretched is drawn too, as the menu offers it.
    let renderer = Renderer::new(&gpu, Offscreen::FORMAT);
    let best = Graphics { samples: 1, shrink: 1, shadows: false, soft_shadows: false, occlusion: false, sheen: false };
    assert_eq!(renderer.graphics(), best, "no shadows on DirectX 12 yet");
    assert!(reddish(middle(&red_cube(&gpu, graphics(1, 2)))), "{}", gpu.name);
}

/// Every sample count the Graphics menu offers can be drawn with, in a
/// window's format and a picture's. Windows' software renderer once
/// offered 8, which its card can do but the device had not been opened
/// for, and the program stopped at the first frame. Every material's
/// passes are drawn too, with a mark over them, from above and from
/// beneath the ground, and a scene drawn smaller and stretched.
#[test]
fn every_sample_count_offered_can_be_drawn() {
    let mut cards = vec![gpu()];
    #[cfg(windows)]
    cards.push(software());
    // A brick of every material, so that every pass a material has is
    // drawn: the reflections, and the faces seen through after them.
    let bricks: Vec<Brick> = (0..brick::MATERIALS as u8)
        .map(|material| Brick {
            min: [material as i32 * 4 - 12, -2, -2],
            ext: [3, 4, 4],
            shape: 0xff,
            material,
            colour: [200, 120, 40, 127],
        })
        .collect();
    let seen = seen(&bricks);
    for gpu in &cards {
        for format in [wgpu::TextureFormat::Bgra8UnormSrgb, Offscreen::FORMAT] {
            let counts = Allowed::of(gpu, format).samples;
            for (samples, shrink) in counts.iter().map(|&n| (n, 1)).chain([(1, 2)]) {
                for pitch in [0.4, -0.4] {
                    let graphics =
                        Graphics { samples, shrink, shadows: false, soft_shadows: false, occlusion: true, sheen: true };
                    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
                    let mut renderer = Renderer::with(gpu, format, graphics);
                    renderer.set_bricks(gpu, 0, &bricks, &seen, Mat4::IDENTITY);
                    renderer.marks.push(line(Vec3::ZERO, Vec3::X * 9.0, 2.0, [255, 0, 0]));
                    let target = Offscreen::of(gpu, format, SIZE);
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    let camera = Camera::orbit(Vec3::ZERO, 0.5, pitch, 40.0);
                    renderer.draw(gpu, &mut encoder, &target.view, SIZE, &camera);
                    gpu.queue.submit([encoder.finish()]);
                    let error = pollster::block_on(scope.pop());
                    let at = format!("{} {format:?} {samples} {shrink} {pitch}", gpu.name);
                    assert!(error.is_none(), "{at}: {error:?}");
                }
            }
        }
    }
}

/// A scene drawn smaller covers the whole picture when it is stretched,
/// however the picture's sides divide: it is the same picture, coarser.
#[test]
fn a_smaller_scene_stretched_is_the_same_picture() {
    let gpu = gpu();
    let (whole, stretched) = (red_cube(&gpu, graphics(1, 1)), red_cube(&gpu, graphics(1, 2)));
    assert!(reddish(middle(&stretched)));
    // Away from the cube's edges, every pixel is as it was: the sky in
    // the corners, the cube in the middle.
    for (x, y) in [(2, 2), (SIZE.0 - 3, SIZE.1 - 3), (SIZE.0 / 2, SIZE.1 / 2)] {
        let (a, b) = (pixel(&whole, x, y), pixel(&stretched, x, y));
        assert!(apart(a, b) <= 3, "{x},{y}: {a:?} {b:?}");
    }
}

/// A set that glows, is cut or is put on another layer keeps its shadow,
/// though the shadow map is not drawn again for those; a set that moves
/// takes its shadow with it, as the map is drawn again for that.
#[test]
fn the_shadow_map_follows_the_bricks_and_not_their_glow() {
    let gpu = gpu();
    let floor = cube([-60, -60, 0], [120, 120, 1], [255, 255, 255]);
    let slab = cube([-10, -10, 30], [20, 20, 2], [255, 0, 0]);
    let mut renderer = renderer(&gpu);
    renderer.set_bricks(&gpu, 0, &[floor], &Seen::every_side(&[floor]), Mat4::IDENTITY);
    renderer.set_bricks(&gpu, 1, &[slab], &Seen::every_side(&[slab]), Mat4::IDENTITY);
    let camera = Camera::orbit(Vec3::ZERO, 0.3, 1.2, 160.0);
    let first = draw(&gpu, &mut renderer, &camera);
    renderer.set_glow(1, 1.0);
    renderer.set_layer(1, 2);
    renderer.set_slice(1, Slice { planes: [Some(0.0), None, None], ..Slice::default() });
    let changed = draw(&gpu, &mut renderer, &camera);
    // The floor is drawn as it was, its shadow and all; only the slab and
    // the line round it differ.
    let sun = brickwright_render::Sun::default().to_sun;
    let shadow = Vec3::new(0.0, 0.0, 1.0) - sun * (30.0 / sun.z) * Vec3::new(1.0, 1.0, 0.0);
    let open = Vec3::new(40.0, -40.0, 1.0);
    let at = |picture: &[u8], world| brightness(colour_at(picture, &camera, world));
    for world in [shadow, open] {
        assert_eq!(at(&first, world), at(&changed, world), "{world}");
    }
    assert!(at(&changed, shadow) * 100 < at(&changed, open) * 87, "the shadow is kept");
    // Moved far off, the slab shadows that spot no more.
    renderer.set_model(1, Mat4::from_translation(Vec3::new(500.0, 0.0, 0.0)));
    let moved = draw(&gpu, &mut renderer, &camera);
    assert!(at(&moved, shadow) * 100 > at(&moved, open) * 95, "the shadow went with it");
}

/// The median time of `frames` frames of what `renderer` holds, at
/// `size`, while the camera turns round it, each frame drawn after
/// `change` and waited for: the processor's work to issue it and the
/// card's to finish it, in milliseconds.
fn median_frame(
    gpu: &Gpu,
    renderer: &mut Renderer,
    size: (u32, u32),
    frames: usize,
    mut change: impl FnMut(&mut Renderer, usize),
) -> f64 {
    let target = Offscreen::new(gpu, size);
    let (low, high) = renderer.bounds().expect("bricks");
    let reach = (high - low).length().max(20.0);
    let mut times: Vec<f64> = (0..frames)
        .map(|frame| {
            change(renderer, frame);
            let camera = Camera::orbit((low + high) / 2.0, frame as f32 * 0.05, 0.5, 1.6 * reach);
            let start = std::time::Instant::now();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(gpu, &mut encoder, &target.view, size, &camera);
            let sent = gpu.queue.submit([encoder.finish()]);
            let wait = wgpu::PollType::Wait { submission_index: Some(sent), timeout: None };
            gpu.device.poll(wait).expect("the frame is finished");
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// How long a frame takes in Windows' software renderer, at the usual
/// window's size, for one cube, a large sphere and a large ring, with the
/// scene at full size and at half, and with shadows off and on. A
/// measurement, run by hand: `cargo test --release -p brickwright-render
/// --test renderer software_frames -- --ignored --nocapture`. It fails
/// above 40 ms a frame, far over what it takes (7 to 15 ms at full size
/// here, 4 to 8 at half), to catch a change that makes software drawing as
/// slow again as it was (50 ms for one cube with four samples, 134 ms with
/// a filtered stretch, and 162 ms for a sphere whose shadows were read
/// through a comparison sampler).
#[cfg(windows)]
#[test]
#[ignore]
fn software_frames_are_quick() {
    let gpu = software();
    let mut sphere = Form::new("sphere").unwrap();
    (0..3).for_each(|axis| sphere.set(axis, 160));
    let mut ring = Form::new("circle").unwrap();
    ring.set(0, 200);
    let scenes = [("cube", Form::new("cube").unwrap()), ("sphere", sphere), ("ring", ring)];
    let runs = scenes.iter().flat_map(|s| [(s, 1), (s, 2)]).flat_map(|run| [(run, false), (run, true)]);
    for (((name, form), shrink), shadows) in runs {
        let bricks = form.bricks(UNPAINTED);
        let graphics = Graphics { samples: 1, shrink, shadows, soft_shadows: false, occlusion: false, sheen: false };
        let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
        renderer.set_bricks(&gpu, 0, &bricks, &seen(&bricks), Mat4::IDENTITY);
        let median = median_frame(&gpu, &mut renderer, (1600, 900), 40, |_, _| {});
        let shadows = if shadows { "with shadows" } else { "without" };
        println!("{name}, 1/{shrink}, {shadows}: {} bricks, median {median:.1} ms a frame", bricks.len());
        assert!(median < 40.0, "{name}: {median:.1} ms a frame in software");
    }
}

/// What a frame costs when a set's glow or slice changes, as the editor
/// changes them when a form is pointed at or cut, against a frame where
/// nothing changes. A measurement, run by hand: `cargo test --release -p
/// brickwright-render --test renderer changing_glow -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn changing_glow_or_slice_costs() {
    let mut sphere = Form::new("sphere").unwrap();
    (0..3).for_each(|axis| sphere.set(axis, 400));
    let bricks = sphere.bricks(UNPAINTED);
    let seen = seen(&bricks);
    let mut cards = vec![("card", gpu())];
    #[cfg(windows)]
    cards.push(("software", software()));
    for (name, gpu) in &cards {
        let mut renderer = Renderer::new(gpu, Offscreen::FORMAT);
        renderer.set_bricks(gpu, 0, &bricks, &seen, Mat4::IDENTITY);
        let (size, frames) = ((1600, 900), if gpu.software() { 30 } else { 200 });
        let still = median_frame(gpu, &mut renderer, size, frames, |_, _| {});
        let glow = median_frame(gpu, &mut renderer, size, frames, |renderer, frame| {
            renderer.set_glow(0, (frame % 2) as f32 * 0.5)
        });
        let slice = median_frame(gpu, &mut renderer, size, frames, |renderer, frame| {
            let planes = [Some(frame as f32 % 100.0), None, None];
            renderer.set_slice(0, Slice { planes, ..Slice::default() })
        });
        println!(
            "{name}: {} bricks, still {still:.2} ms, glow changed {glow:.2} ms, \
             slice changed {slice:.2} ms",
            bricks.len()
        );
    }
}

/// A call the card refuses, made outside any error scope, is kept among
/// the card's faults. wgpu's own handler would panic on it, and with it
/// the editor.
#[test]
fn a_refused_call_is_kept_and_does_not_panic() {
    let gpu = gpu();
    // A buffer that is both read back and drawn from, which WebGPU forbids.
    let _ = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("refused"),
        size: 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::VERTEX,
        mapped_at_creation: false,
    });
    let faults = gpu.faults.take();
    assert!(matches!(faults.as_slice(), [Fault::Error(_)]), "{faults:?}");
    assert_eq!(gpu.faults.lost(), None);
}

/// A lost card is said, and stays lost, and bricks given and a frame drawn
/// with it afterwards do not panic. Destroying the device is how a test
/// loses one.
#[test]
fn a_lost_card_is_said_and_drawing_with_it_does_not_panic() {
    let gpu = gpu();
    let mut renderer = renderer(&gpu);
    gpu.device.destroy();
    let brick = cube([-5; 3], [10; 3], [220, 20, 20]);
    renderer.set_bricks(&gpu, 0, &[brick], &Seen::every_side(&[brick]), Mat4::IDENTITY);
    let target = Offscreen::new(&gpu, SIZE);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&gpu, &mut encoder, &target.view, SIZE, &Camera::orbit(Vec3::ZERO, 0.5, 0.4, 40.0));
    gpu.queue.submit([encoder.finish()]);
    let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    assert!(gpu.faults.lost().is_some_and(|why| why.starts_with("Destroyed")), "{:?}", gpu.faults.lost());
}
