//! Hidden mode: no window. Draws a picture to a file, or times frames.

use crate::args::Options;
use crate::editor::Editor;
use crate::shell::Shell;
use brickwright_render::{wgpu, Drawn, Gpu, Offscreen, Renderer};
use std::time::Instant;

pub fn run(options: &Options, editor: Editor) -> Result<(), String> {
    if options.screenshot.is_none() && options.bench.is_none() {
        return Ok(());
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let gpu = pollster::block_on(Gpu::new(&instance, None))?;
    let mut renderer = Renderer::new(&gpu, Offscreen::FORMAT);
    let mut shell = Shell::new(&gpu, Offscreen::FORMAT, editor, options.view);
    let start = Instant::now();
    shell.orbit(&gpu, &mut renderer);
    let (bricks, faces) = shell.stage.counts();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    crate::log(
        "info",
        &format!(
            "{bricks} bricks, {faces} faces to draw, built and sent in {ms:.0} ms; card: {}",
            gpu.name
        ),
    );
    let target = Offscreen::new(&gpu, options.size);
    let (width, height) = (options.size.0 as f32, options.size.1 as f32);

    // One frame, waited for: the time is the processor's work to issue the
    // frame plus the card's to finish it, with no screen's pace in it.
    let frame = |shell: &mut Shell,
                 renderer: &mut Renderer,
                 panel: bool|
     -> Result<(f64, Drawn), String> {
        let start = Instant::now();
        // No mouse and no keys: only how large the picture is.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let asked =
            shell.frame(&gpu, renderer, &mut encoder, &target.view, target.size, input, 0.0, panel);
        let sent = gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::Wait { submission_index: Some(sent), timeout: None })
            .map_err(|e| format!("the card did not finish a frame ({e}); update its driver."))?;
        Ok((start.elapsed().as_secs_f64() * 1000.0, asked.drawn))
    };

    if let Some(path) = &options.screenshot {
        // egui lays a panel out over two frames: the first measures it.
        for _ in 0..3 {
            frame(&mut shell, &mut renderer, options.panel)?;
        }
        let pixels = target.read(&gpu)?;
        write_png(path, target.size, &pixels)?;
        println!("screenshot: {}", path.display());
    }
    if let Some(frames) = options.bench {
        // The first frames make the shadow map and warm the driver.
        for _ in 0..3 {
            frame(&mut shell, &mut renderer, false)?;
        }
        let mut times = Vec::with_capacity(frames as usize);
        let mut most = Drawn::default();
        for _ in 0..frames {
            shell.orbit(&gpu, &mut renderer).turn += std::f32::consts::TAU / frames as f32;
            let (ms, drawn) = frame(&mut shell, &mut renderer, false)?;
            times.push(ms);
            if drawn.faces > most.faces {
                most = drawn;
            }
        }
        times.sort_by(f64::total_cmp);
        let at = |part: f64| times[((times.len() - 1) as f64 * part) as usize];
        println!(
            "bench: {frames} frames at {}x{}: median {:.2} ms, 99th percentile {:.2} ms, slowest {:.2} ms",
            target.size.0,
            target.size.1,
            at(0.5),
            at(0.99),
            at(1.0)
        );
        println!(
            "bench: the fullest frame drew {} faces in {} tiles with {} draw calls",
            most.faces, most.tiles, most.draws
        );
    }
    Ok(())
}

fn write_png(path: &std::path::Path, size: (u32, u32), rgba: &[u8]) -> Result<(), String> {
    let failed = |why: String| {
        format!(
            "the screenshot {} could not be written: {why}. Give --screenshot a path in a folder that exists and can be written to.",
            path.display()
        )
    };
    let file = std::fs::File::create(path).map_err(|e| failed(e.to_string()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| failed(e.to_string()))?;
    writer.write_image_data(rgba).map_err(|e| failed(e.to_string()))
}
