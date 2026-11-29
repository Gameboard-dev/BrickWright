//! Hidden mode: no window. Draws a picture to a file, times frames, or
//! serves MCP until told to quit.

use crate::args::Options;
use crate::controls::Action;
use crate::editor::Editor;
use crate::mcp::{self, Answer, Outcome};
use crate::shell::Shell;
#[cfg(feature = "dev")]
use brickwright_render::{wgpu, Drawn};
use brickwright_render::{Gpu, Offscreen, Renderer};
use std::time::Instant;

pub fn run(options: &Options, editor: Editor) -> Result<(), String> {
    if options.screenshot.is_none() && options.bench().is_none() && !options.claude {
        return Ok(());
    }
    let gpu = pollster::block_on(Gpu::hidden(options.software()))?;
    let mut renderer = Renderer::new(&gpu, Offscreen::FORMAT);

    let mut shell = Shell::new(&gpu, Offscreen::FORMAT, editor, options.view);
    // What was given up to draw at all is logged, and shown in pictures
    // as the window shows it.
    for words in crate::shell::given_up(&gpu, &renderer) {
        crate::log("warn", &words);
        shell.panel.notices.warning(words);
    }
    shell.panel.rulers = options.shows("rulers");
    // Held keys: the arrows, the rings or box of faces, and the axes to
    // flip along, which the flip key shows held.
    let keys = [("arrows", Action::Arrows), ("rings", Action::Rings), ("flip", Action::Flip)];
    for (what, action) in keys {
        if options.shows(what) {
            shell.held.push(shell.controls.bind(action).key);
        }
    }
    shell.panel.controls = options.shows("controls");
    shell.panel.graphics = options.shows("graphics");
    if options.shows("help") {
        shell.help.open_at("Editor/Grids", Some("Work on"));
    }
    shell.panel.grid.1 = options.shows("grid");
    shell.panel.debug = options.shows("grids");
    // The slice tool on the selected form, pointed at the middle of the
    // view; and to choose the part to cut, clicked there once.
    let choose = options.shows("slice-choose");
    if choose || options.shows("slice") {
        shell.panel.slicing = true;
        shell.pointing = (true, choose);
    }
    if options.shows("console") {
        shell.panel.console.open();
    }
    let start = Instant::now();
    shell.camera(&gpu, &mut renderer);
    let (bricks, faces) = shell.stage.counts();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    crate::log(
        "info",
        &format!(
            "{bricks} bricks, {faces} faces to draw, built and sent in {ms:.0} ms; card: {}",
            gpu.name
        ),
    );

    if let Some(path) = &options.screenshot {
        let png =
            shell.picture(&gpu, &mut renderer, Offscreen::FORMAT, options.size, options.panel)?;
        std::fs::write(path, png).map_err(|e| {
            format!("the screenshot {} could not be written ({e}). Give --screenshot a path in a folder that exists and can be written to.", path.display())
        })?;
        println!("screenshot: {}", path.display());
    }
    #[cfg(feature = "dev")]
    if let Some(frames) = options.bench() {
        bench(&gpu, &mut renderer, &mut shell, options.size, frames, options.panel)?;
    }
    if options.claude {
        // Port 0 takes any free port, and the line printed says which.
        let (port, calls) = mcp::serve(options.port, options.no_secret, || ())?;
        println!("mcp: http://127.0.0.1:{port}/mcp");
        for call in calls {
            let answer = match mcp::call(&mut shell.editor, &call.tool, &call.arguments) {
                Outcome::Done(answer) => answer,
                // Nobody moves a hidden editor's camera, so each picture
                // takes in everything there is.
                Outcome::Screenshot { panel } => shell
                    .fit()
                    .picture(&gpu, &mut renderer, Offscreen::FORMAT, options.size, panel)
                    .map_or_else(Answer::Refused, Answer::Picture),
                Outcome::Quit => {
                    let _ = call.answer.send(Answer::Text("Closing.".into()));
                    // Long enough for the answer to leave before the program does.
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    break;
                }
            };
            let _ = call.answer.send(answer);
        }
    }
    Ok(())
}

/// Times `frames` frames of the scene, and with `panel` the panel over it
/// as the window draws it, while the camera turns once round the scene. Each frame is waited for: the time is the processor's work to
/// issue the frame plus the card's to finish it, with no screen's pace in it.
#[cfg(feature = "dev")]
fn bench(
    gpu: &Gpu,
    renderer: &mut Renderer,
    shell: &mut Shell,
    size: (u32, u32),
    frames: u32,
    panel: bool,
) -> Result<(), String> {
    let target = Offscreen::new(gpu, size);
    let mut frame = |shell: &mut Shell| -> Result<(f64, Drawn), String> {
        let start = Instant::now();
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let asked = shell.frame(
            gpu,
            renderer,
            &mut encoder,
            crate::shell::Views { scene: &target.view, panel: &target.plain },
            size,
            // The window's size, as a window gives it: without it egui
            // lays the panel out on a screen 10000 points tall.
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(size.0 as f32, size.1 as f32),
                )),
                ..Default::default()
            },
            0.0,
            panel,
        );
        let sent = gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::Wait { submission_index: Some(sent), timeout: None })
            .map_err(|e| format!("the card did not finish a frame ({e}); update its driver."))?;
        Ok((start.elapsed().as_secs_f64() * 1000.0, asked.drawn))
    };
    // The first frames make the shadow map and warm the driver.
    for _ in 0..3 {
        frame(shell)?;
    }
    let mut times = Vec::with_capacity(frames as usize);
    let mut most = Drawn::default();
    for _ in 0..frames {
        shell.turn(std::f32::consts::TAU / frames as f32);
        let (ms, drawn) = frame(shell)?;
        times.push(ms);
        if drawn.faces > most.faces {
            most = drawn;
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |part: f64| times[((times.len() - 1) as f64 * part) as usize];
    println!(
        "bench: {frames} frames at {}x{}: median {:.2} ms, 99th percentile {:.2} ms, slowest {:.2} ms",
        size.0,
        size.1,
        at(0.5),
        at(0.99),
        at(1.0)
    );
    println!(
        "bench: the fullest frame drew {} faces in {} tiles with {} draw calls",
        most.faces, most.tiles, most.draws
    );
    Ok(())
}
