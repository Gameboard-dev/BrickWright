//! The ground's cost on Windows' software renderer, WARP, measured in the
//! processor time the frames take. It is a file of its own so that its
//! test is the only one in its process: the time measured is the process's,
//! which WARP's threads add to while they draw.

#![cfg(windows)]

mod common;

use brickwright_render::glam::Vec3;
use brickwright_render::{Camera, Graphics, Offscreen, Renderer};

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

/// With no shadows, a frame of the ground alone costs WARP a small part of
/// what it costs with shadows: the shadow map is not read. The ground read
/// it at every pixel whatever the setting, as the flag that said there were
/// no shadows was a number in the frame's globals, which skipped the read's
/// result but not the read, and a frame took WARP 127 ms at 1600 by 900.
/// With the read compiled out (the `shadows` override in `common.wgsl`),
/// a frame with no shadows takes a tenth of the time of one with them;
/// with the read left in, the two took the same. The measure is a ratio of
/// two frames of the same scene, so it holds on a slower or faster processor.
#[test]
fn the_ground_without_shadows_reads_no_shadow_map_in_software() {
    let gpu = common::software();
    let size = (1600, 900);
    let target = Offscreen::new(&gpu, size);
    let camera = Camera::orbit(Vec3::ZERO, 0.6, 0.5, 60.0);
    // The processor time of a frame of the ground, with shadows or without,
    // as the mean of many: Windows counts a process's time in steps of
    // about 16 ms.
    let frame = |shadows: bool| {
        let graphics = Graphics {
            samples: 1,
            shrink: 1,
            shadows,
            soft_shadows: false,
            occlusion: false,
            sheen: false,
        };
        let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
        let mut draw = || {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&gpu, &mut encoder, &target.view, size, &camera);
            let sent = gpu.queue.submit([encoder.finish()]);
            let wait = brickwright_render::wgpu::PollType::Wait {
                submission_index: Some(sent),
                timeout: None,
            };
            gpu.device.poll(wait).expect("the frame is finished");
        };
        // The first frame makes the renderer's pictures and draws the
        // shadow map, which the others do not.
        draw();
        let start = processor_ms();
        (0..FRAMES).for_each(|_| draw());
        (processor_ms() - start) / FRAMES as f64
    };
    let (without, with) = (frame(false), frame(true));
    println!("processor time a frame: {without:.1} ms without shadows, {with:.1} ms with");
    assert!(without < with / 3.0, "{without:.1} ms without shadows, {with:.1} ms with");
}

/// How many frames each measure is the mean of.
const FRAMES: u32 = 20;
