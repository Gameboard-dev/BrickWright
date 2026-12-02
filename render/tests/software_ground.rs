//! The ground's cost on Windows' software renderer, WARP, measured in the
//! processor time the frames take. It is a file of its own so that its
//! test is the only one in its process: the time measured is the process's,
//! which WARP's threads add to while they draw.

#![cfg(windows)]

mod common;

use brickwright_render::glam::Vec3;
use brickwright_render::{Camera, Graphics, Offscreen, Renderer, Shadows};

/// The processor time this process has taken so far, in milliseconds: its
/// time in the kernel and out of it, on every thread.
/// https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes
#[allow(unsafe_code)]
fn processor_ms() -> f64 {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(
            process: isize,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }
    let mut t = [FileTime::default(); 4];
    let [a, b, c, d] = &mut t;
    // SAFETY: the four pointers are to live, distinct values of the layout
    // the call writes, and the handle is the process's own pseudo handle.
    let done = unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) };
    assert_ne!(done, 0, "the process's times are read");
    // Each time counts 100 ns steps.
    let ticks = |t: FileTime| (t.high as u64) << 32 | t.low as u64;
    (ticks(t[2]) + ticks(t[3])) as f64 / 10_000.0
}

/// Shadows cost a frame of the ground alone on Windows' software renderer,
/// WARP, a part of what the frame costs without them. Read through a
/// comparison sampler (`textureSampleCompareLevel`), the shadow map made a
/// frame at 1600 by 900 take WARP about 15 times as long, some 150 ms; read
/// with `textureLoad` and compared in the shader (`lit_share` in
/// `common.wgsl`), it adds about half. The measure is a ratio of two frames
/// of the same scene, so it holds on a slower or faster processor, and each
/// side is the least of a few measures, so that a moment when the
/// processor was busy with something else does not decide it.
#[test]
fn shadows_cost_the_ground_little_in_software() {
    let gpu = common::software();
    let size = (1600, 900);
    let target = Offscreen::new(&gpu, size);
    let camera = Camera::orbit(Vec3::ZERO, 0.6, 0.5, 60.0);
    // The processor time of a frame of the ground, with shadows or without,
    // as the mean of many: Windows counts a process's time in steps of
    // about 16 ms.
    let frame = |shadows: bool| {
        let shadows = if shadows { Shadows::Hard } else { Shadows::None };
        let graphics = Graphics { samples: 1, scale: 100, shadows, occlusion: false, sheen: false };
        let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
        let mut draw = || {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&gpu, &mut encoder, &target.view, size, &camera);
            let sent = gpu.queue.submit([encoder.finish()]);
            let wait = brickwright_render::wgpu::PollType::Wait { submission_index: Some(sent), timeout: None };
            gpu.device.poll(wait).expect("the frame is finished");
        };
        // The first frame makes the renderer's pictures and draws the
        // shadow map, which the others do not.
        draw();
        let mut least = f64::INFINITY;
        for _ in 0..MEASURES {
            let start = processor_ms();
            (0..FRAMES).for_each(|_| draw());
            least = least.min((processor_ms() - start) / FRAMES as f64);
        }
        least
    };
    let (without, with) = (frame(false), frame(true));
    println!("processor time a frame: {without:.1} ms without shadows, {with:.1} ms with");
    assert!(with < 4.0 * without, "{without:.1} ms without shadows, {with:.1} ms with");
}

/// How many times each side is measured.
const MEASURES: u32 = 3;

/// How many frames each measure is the mean of.
const FRAMES: u32 = 20;
