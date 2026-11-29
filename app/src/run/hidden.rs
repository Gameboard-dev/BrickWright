//! Hidden mode: no window. Draws a picture to a file, times frames, or
//! serves MCP until told to quit.

use crate::args::Options;
use crate::editor::Editor;
use crate::mcp::{self, Answer, Outcome};
use crate::menus::controls::Action;
use crate::run::shell::Shell;
use crate::text;
#[cfg(feature = "dev")]
use brickwright_render::{wgpu, Drawn};
use brickwright_render::{Gpu, Offscreen, Renderer};
use std::time::Instant;

pub fn run(options: &Options, editor: Editor) -> Result<(), String> {
    let measures = options.bench().is_some() || options.rest_test();
    if options.screenshot.is_none() && !measures && !options.claude {
        return Ok(());
    }
    let gpu = pollster::block_on(Gpu::hidden(options.software())).map_err(|e| crate::run::shell::trouble(&e))?;
    let mut renderer = Renderer::new(&gpu, Offscreen::FORMAT);
    // What moves is drawn at a set time, so that a picture is the same
    // each time it is drawn.
    renderer.time = options.time();

    let mut shell = Shell::new(&gpu, Offscreen::FORMAT, editor, options.view);
    if let Some(pairs) = options.graphics() {
        shell.graphics.take_pairs(pairs)?;
    }
    // What was given up to draw at all is logged, and shown in pictures
    // as the window shows it.
    for words in crate::run::shell::given_up(&gpu, &renderer) {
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
    let ms = format!("{:.0}", start.elapsed().as_secs_f64() * 1000.0);
    let built = text::words!("run", "built", bricks = bricks, faces = faces, ms = ms, card = gpu.name);
    crate::log("info", &built);
    // What went wrong on the card is said; a lost card ends hidden mode,
    // which has nothing else to draw with.
    crate::run::shell::faults(&gpu, &mut shell.panel.notices)?;

    if let Some(path) = &options.screenshot {
        let png = shell.picture(&gpu, &mut renderer, Offscreen::FORMAT, options.size, options.panel)?;
        crate::run::shell::faults(&gpu, &mut shell.panel.notices)?;
        let file = path.display();
        std::fs::write(path, png).map_err(|e| text::words!("run", "unwritten_screenshot", file = file, why = e))?;
        println!("{}", text::words!("run", "screenshot", file = file));
    }
    #[cfg(feature = "dev")]
    if let Some(frames) = options.bench() {
        bench(&gpu, &mut renderer, &mut shell, options.size, frames, options.panel)?;
    }
    #[cfg(feature = "dev")]
    if options.rest_test() {
        rest_test(&gpu, &mut renderer, &mut shell, options.size, options.panel)?;
    }
    if options.claude {
        // Port 0 takes any free port, and the line printed says which.
        let (port, calls) = mcp::serve(options.port, options.no_secret, || ())?;
        println!("{}", text::words!("run", "mcp", port = port));
        for call in calls {
            let answer = match mcp::call(&mut shell.editor, &call.tool, &call.arguments) {
                Outcome::Done(answer) => answer,
                // Nobody moves a hidden editor's camera, so each picture
                // takes in everything there is.
                Outcome::Screenshot { panel } => {
                    let picture = shell.fit().picture(&gpu, &mut renderer, Offscreen::FORMAT, options.size, panel);
                    // A picture drawn by a lost card is no picture.
                    let heard = crate::run::shell::faults(&gpu, &mut shell.panel.notices);
                    picture.and_then(|png| heard.map(|()| png)).map_or_else(Answer::Refused, Answer::Picture)
                },
                Outcome::Quit => {
                    let _ = call.answer.send(Answer::Text(text::words!("run", "closing")));
                    // Long enough for the answer to leave before the program does.
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    break;
                },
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
    // The first frames make the shadow map and warm the driver.
    for _ in 0..3 {
        timed_frame(gpu, renderer, shell, &target, panel)?;
    }
    let mut times = Vec::with_capacity(frames as usize);
    let mut most = Drawn::default();
    for _ in 0..frames {
        shell.turn(std::f32::consts::TAU / frames as f32);
        let (ms, drawn) = timed_frame(gpu, renderer, shell, &target, panel)?;
        times.push(ms);
        if drawn.faces > most.faces {
            most = drawn;
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |part: f64| format!("{:.2}", times[((times.len() - 1) as f64 * part) as usize]);
    let timed = text::words!(
        "run",
        "bench",
        frames = frames,
        width = size.0,
        height = size.1,
        median = at(0.5),
        high = at(0.99),
        slowest = at(1.0)
    );
    println!("{timed}");
    let fullest = text::words!("run", "bench_fullest", faces = most.faces, tiles = most.tiles, draws = most.draws);
    println!("{fullest}");
    Ok(())
}

/// Draws one frame into `target`, as the window draws it, and waits for the
/// card to finish it: how long that took in milliseconds, and what it drew.
#[cfg(feature = "dev")]
fn timed_frame(
    gpu: &Gpu,
    renderer: &mut Renderer,
    shell: &mut Shell,
    target: &Offscreen,
    panel: bool,
) -> Result<(f64, Drawn), String> {
    let start = Instant::now();
    let size = target.size;
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let asked = shell.frame(
        gpu,
        renderer,
        &mut encoder,
        crate::run::shell::Views { scene: &target.view, panel: &target.plain },
        size,
        // The window's size, as a window gives it: without it egui lays
        // the panel out on a screen 10000 points tall.
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0 as f32, size.1 as f32))),
            ..Default::default()
        },
        0.0,
        panel,
    );
    let sent = gpu.queue.submit([encoder.finish()]);
    gpu.device
        .poll(wgpu::PollType::Wait { submission_index: Some(sent), timeout: None })
        .map_err(|e| text::words!("card", "unfinished_frame", why = e))?;
    Ok((start.elapsed().as_secs_f64() * 1000.0, asked.drawn))
}

/// How long `--rest-test` holds each state, in seconds: long enough for
/// Windows' counters of graphics memory to be read in it.
#[cfg(feature = "dev")]
const REST_HOLD: u64 = 5;

/// Measures resting in the background (see [`crate::run::rest`]) with no window,
/// through the code the window rests with: draws a frame as the window
/// does, then holds each state for [`REST_HOLD`] seconds, saying when it
/// begins so that the process's graphics memory can be read meanwhile, and
/// after each rest times the first frame, which makes again what was let go.
#[cfg(feature = "dev")]
fn rest_test(
    gpu: &Gpu,
    renderer: &mut Renderer,
    shell: &mut Shell,
    size: (u32, u32),
    panel: bool,
) -> Result<(), String> {
    let target = Offscreen::new(gpu, size);
    for _ in 0..3 {
        timed_frame(gpu, renderer, shell, &target, panel)?;
    }
    let (awake, _) = timed_frame(gpu, renderer, shell, &target, panel)?;
    let hold = |state: &str| {
        // What was let go is given back to the system once the card is done.
        let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        let (pid, seconds) = (std::process::id(), REST_HOLD);
        println!("{}", text::words!("run", "rest_state", state = state, seconds = seconds, pid = pid));
        std::thread::sleep(std::time::Duration::from_secs(REST_HOLD));
    };
    hold("awake");
    for (state, bricks) in [("inactive", false), ("minimised", true)] {
        shell.rest(gpu, renderer, bricks);
        hold(state);
        let (ms, _) = timed_frame(gpu, renderer, shell, &target, panel)?;
        let (ms, awake) = (format!("{ms:.1}"), format!("{awake:.1}"));
        println!("{}", text::words!("run", "rest_back", state = state, ms = ms, awake = awake));
    }
    Ok(())
}
