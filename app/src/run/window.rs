//! The window: the editor's frame on the screen, drawn when something
//! changes. The same code runs on the desktop and in a web page.
//!
//! A frame is drawn only in answer to an event: input, a resize, or the
//! panel asking for another (a drag still going, or an animation of its
//! own), or something in view that moves, as a hologram's bands do (see
//! [`crate::run::pace`]). A window nobody touches, with nothing moving in it,
//! draws nothing.

use crate::args::Options;
use crate::editor::Editor;
use crate::run::pace::{Pace, Way};
use crate::run::rest::{Freed, Rest};
use crate::run::shell::Shell;
use crate::text;
use brickwright_render::{wgpu, Gpu, Renderer};
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

/// How many frames `--smoke` draws before it closes the window.
const SMOKE_FRAMES: u32 = 60;

/// Opens the window and runs until it is closed. In a browser it returns at
/// once and the page keeps the window running.
pub fn run(options: Options, editor: Editor) -> Result<(), String> {
    let event_loop = EventLoop::<Wake>::with_user_event()
        .build()
        .map_err(|e| text::words!("run", "no_window_system", why = e))?;
    #[allow(unused_mut)]
    let mut app = App { options, editor: Some(editor), ready: event_loop.create_proxy(), live: None };
    #[cfg(not(target_arch = "wasm32"))]
    return event_loop.run_app(&mut app).map_err(|e| text::words!("run", "window_stopped", why = e));
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
        Ok(())
    }
}

/// What wakes the event loop from outside it. On the desktop it is sent
/// from the MCP server's thread, so it must be something any thread can
/// send: the opened window is not, on macOS, and is taken at once there.
pub enum Wake {
    /// In a browser, where opening the card is asynchronous: the window and
    /// the card are open, or could not be opened.
    #[cfg(target_arch = "wasm32")]
    Opened(Box<Result<Live, String>>),
    /// An MCP call is waiting.
    #[cfg(not(target_arch = "wasm32"))]
    Call,
}

/// A window icon from a PNG file's bytes. The files are part of the
/// program, so one that does not read is a fault in the build; the window
/// then simply has no icon.
#[cfg(not(target_arch = "wasm32"))]
fn icon(png: &[u8]) -> Option<winit::window::Icon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    winit::window::Icon::from_rgba(pixels, info.width, info.height).ok()
}

/// What the window draws with on the card: the device, the window's
/// surface, and the renderer. It is all that is made again when the card is
/// lost (see `Live::reopen`); everything else in [`Live`] is kept.
struct Card {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The format frames are drawn in: the surface's, as sRGB.
    format: wgpu::TextureFormat,
    gpu: Gpu,
    renderer: Renderer,
}

impl Card {
    /// Opens the fastest card that draws to `window`, and fits the
    /// window's surface to it.
    async fn open(window: &Arc<Window>, options: &Options) -> Result<Card, String> {
        let (gpu, surface) = Gpu::for_window(window.clone(), options.software())
            .await
            .map_err(|e| crate::run::shell::trouble(&e))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| text::words!("card", "no_config"))?;
        // The scene's colours are worked out in linear light and stored as
        // sRGB, so it draws through an sRGB view; the panel draws through a
        // plain view of the same frame (see `crate::run::shell::Views`). A
        // browser's canvas is plain itself, a desktop window's is sRGB.
        let format = config.format.add_srgb_suffix();
        // A card that can't see one picture two ways (OpenGL) is given
        // sRGB frames to begin with, and the panel draws through them too.
        if !gpu.views_both_ways() {
            config.format = format;
        }
        config.view_formats = vec![format, gpu.panel_format(format)];
        config.view_formats.dedup();
        config.present_mode =
            if options.vsync() { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync };
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu, format);
        crate::log("info", &text::words!("run", "card", card = gpu.name));
        Ok(Card { surface, config, format, gpu, renderer })
    }

    /// What was given up to draw at all is said, in the log and in the
    /// notices, where it stays.
    fn say_given_up(&self, notices: &mut crate::panel::notices::Notices) {
        for words in crate::run::shell::given_up(&self.gpu, &self.renderer) {
            crate::log("warn", &words);
            notices.warning(words);
        }
    }
}

/// Everything that exists once the window and the card are open.
pub struct Live {
    window: Arc<Window>,
    card: Card,
    shell: Shell,
    /// egui's side of the window's mouse and keys.
    input: egui_winit::State,
    options: Options,
    last_frame: Instant,
    /// The pace of frames while something in view moves, as a hologram's
    /// bands do, and the time they show it at.
    pace: Pace,
    /// How long the screen the window is on takes to refresh, in seconds.
    refresh: f64,
    /// When the next frame is due, if one is and is not drawn at once.
    due: Option<Instant>,
    /// How the window is seen, for resting in the background.
    rest: Rest,
    frames: u32,
    /// Set when the card was lost: nothing more is drawn with it, and on
    /// the desktop it is opened again (see `App::reopen`).
    lost: bool,
    /// Where MCP calls arrive, if the server was asked for.
    #[cfg(not(target_arch = "wasm32"))]
    calls: Option<std::sync::mpsc::Receiver<crate::mcp::Call>>,
}

impl Live {
    async fn open(window: Arc<Window>, options: Options, editor: Editor) -> Result<Live, String> {
        let card = Card::open(&window, &options).await?;
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut shell = Shell::new(&card.gpu, card.format, editor, options.view);
        shell.panel.rest = !options.no_rest;
        // A large form being resized must not hold the window still.
        #[cfg(not(target_arch = "wasm32"))]
        shell.stage.in_background();
        // The user's own keys and graphics, from their files, or on the
        // web page the browser's storage. The self-test reads none of the
        // user's.
        if !options.smoke() {
            shell.controls = crate::menus::controls::Controls::load();
            shell.panel.language = crate::language::Choice::load();
            let allowed = brickwright_render::Allowed::of(&card.gpu, card.format);
            shell.graphics = crate::menus::graphics::GraphicsMenu::load(allowed);
        }
        let scale = window.scale_factor() as f32;
        let input =
            egui_winit::State::new(shell.context.clone(), egui::ViewportId::ROOT, &window, Some(scale), None, None);
        let refresh = refresh(&window);
        card.say_given_up(&mut shell.panel.notices);
        Ok(Live {
            window,
            card,
            shell,
            input,
            options,
            last_frame: Instant::now(),
            pace: Pace::new(Instant::now()),
            refresh,
            due: None,
            rest: Rest::new(Instant::now()),
            frames: 0,
            lost: false,
            #[cfg(not(target_arch = "wasm32"))]
            calls: None,
        })
    }

    /// The card was lost: another is opened for the same window, and only
    /// what lived on the lost one is made again (see
    /// [`Shell::reopen`]). The editor, the panel with its notices and any
    /// task under way, the camera, egui's state, the window's input and
    /// the MCP server are all kept, so the window shows what it showed.
    #[cfg(not(target_arch = "wasm32"))]
    fn reopen(mut self) -> Result<Live, String> {
        // The old device and its surface go before the new are made: a
        // window has one surface at a time.
        drop(self.card);
        self.card = pollster::block_on(Card::open(&self.window, &self.options))?;
        self.shell.reopen(&self.card.gpu, self.card.format);
        // The new card may give up what the old did not.
        self.card.say_given_up(&mut self.shell.panel.notices);
        self.lost = false;
        Ok(self)
    }

    /// Fits the surface to the window's new size. A minimised window's size
    /// is 0, and its surface is left as it was: it keeps the last frame
    /// drawn, which the system shows as the window comes back until a new
    /// one is drawn. A size that has not changed changes nothing, unless
    /// `again` (the surface was lost).
    fn resize(&mut self, size: PhysicalSize<u32>, again: bool) {
        let fitted = (size.width.max(1), size.height.max(1));
        let zero = size.width == 0 || size.height == 0;
        if again || !zero && fitted != (self.card.config.width, self.card.config.height) {
            (self.card.config.width, self.card.config.height) = fitted;
            self.card.surface.configure(&self.card.gpu.device, &self.card.config);
        }
    }

    /// Answers every MCP call that is waiting. Returns whether one of them
    /// asked the editor to close.
    #[cfg(not(target_arch = "wasm32"))]
    fn answer_calls(&mut self) -> bool {
        use crate::mcp::{Answer, Outcome};
        let waiting: Vec<crate::mcp::Call> = self.calls.iter().flat_map(|calls| calls.try_iter()).collect();
        for call in waiting {
            let answer = match crate::mcp::call(&mut self.shell.editor, &call.tool, &call.arguments) {
                Outcome::Done(answer) => answer,
                Outcome::Screenshot { panel } => {
                    let size = (self.card.config.width, self.card.config.height);
                    self.shell
                        .picture(&self.card.gpu, &mut self.card.renderer, self.card.format, size, panel)
                        .map_or_else(Answer::Refused, Answer::Picture)
                },
                Outcome::Quit => {
                    call.answer_last(Answer::Text(text::words!("run", "closing")));
                    return true;
                },
            };
            let _ = call.answer.send(answer);
        }
        false
    }

    /// Draws one frame to the window. Returns when the next should follow
    /// if nothing happens first (see [`crate::run::shell::Asked::next`]).
    fn frame(&mut self, event_loop: &ActiveEventLoop) -> Option<Duration> {
        // What went wrong on the card since the last frame is said. A card
        // that was lost draws nothing more.
        if self.lost {
            return None;
        }
        if let Err(why) = crate::run::shell::faults(&self.card.gpu, &mut self.shell.panel.notices) {
            crate::log("error", &why);
            self.lost = true;
            return None;
        }
        let now = Instant::now();
        let seconds = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        // A frame at every refresh where the card waits for the screen;
        // otherwise on a timer, at the screen's rate on a card, and slower
        // on the processor (see `SOFTWARE_RATE`).
        let vsync = self.shell.graphics.vsync && self.options.vsync();
        (self.pace.way, self.pace.period) = match (self.card.gpu.software(), vsync) {
            (false, true) => (Way::Screen, self.refresh),
            (false, false) => (Way::Timer, self.refresh),
            (true, _) => {
                let refreshes = (SOFTWARE_RATE * self.refresh).recip().round().max(1.0);
                (Way::Timer, self.refresh * refreshes)
            },
        };
        self.card.renderer.time = self.pace.time_at(now);
        let spinning = self.options.spin() || self.options.smoke();
        if spinning {
            self.shell.turn(0.3 * seconds.min(0.1));
        }
        use wgpu::CurrentSurfaceTexture as Current;
        let texture = match self.card.surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            // The window changed under the surface: fit it again and retry.
            Current::Outdated | Current::Lost => {
                self.resize(self.window.inner_size(), true);
                return Some(Duration::ZERO);
            },
            // Nothing to draw to just now (minimised, covered, slow): skip.
            _ => return None,
        };
        let view = |format| {
            texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() })
        };
        let (scene, panel) = (view(self.card.format), view(self.card.gpu.panel_format(self.card.format)));
        let size = (self.card.config.width, self.card.config.height);
        // Copy and paste are the view's keys, for forms, unless a box is
        // being typed in: then they are that box's, for its words.
        self.input.set_clipboard_shortcuts(self.shell.context.egui_wants_keyboard_input());
        let input = self.input.take_egui_input(&self.window);
        let mut encoder = self.card.gpu.device.create_command_encoder(&Default::default());
        let asked = self.shell.frame(
            &self.card.gpu,
            &mut self.card.renderer,
            &mut encoder,
            crate::run::shell::Views { scene: &scene, panel: &panel },
            size,
            input,
            seconds,
            true,
        );
        // With the event loop, so that a pointer of the editor's own
        // picture can be made (see `tools::cut::pointer`).
        self.input.handle_platform_output_with_event_loop(&self.window, event_loop, asked.platform);
        // Waiting for the screen, as the Graphics menu says, unless the
        // program was told not to.
        let mode = match vsync {
            true => wgpu::PresentMode::AutoVsync,
            false => wgpu::PresentMode::AutoNoVsync,
        };
        if mode != self.card.config.present_mode {
            self.card.config.present_mode = mode;
            self.card.surface.configure(&self.card.gpu.device, &self.card.config);
        }
        self.card.gpu.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.card.gpu.queue.present(texture);
        self.frames += 1;
        let now = Instant::now();
        self.rest.drew(now);
        if spinning {
            return Some(Duration::ZERO);
        }
        // A window at rest draws on time for nothing: only a frame wanted at
        // once, as a build finishing in the background wants, is drawn.
        if !self.rest.timed(self.shell.panel.rest) {
            return asked.next.filter(|next| next.is_zero());
        }
        // Something in view moves: the next frame is due at the pace's
        // next step, or sooner if the panel wants one sooner.
        match asked.drawn.moving() {
            true => {
                let step = self.pace.wait(now);
                Some(asked.next.map_or(step, |next| next.min(step)))
            },
            false => asked.next,
        }
    }

    /// Lets go of what resting says is due by now, and says when to look
    /// again: the earlier of that and the next frame due.
    fn rest(&mut self, now: Instant) -> Option<Instant> {
        let on = self.shell.panel.rest;
        if let Some(freed) = self.rest.due(on, now) {
            self.shell.rest(&self.card.gpu, &mut self.card.renderer, freed == Freed::Bricks);
        }
        [self.due, self.rest.next(on)].into_iter().flatten().min()
    }
}

/// About how many frames a second are drawn on the processor while
/// something moves: a whole number of the screen's refreshes apart, so that
/// each frame is shown for as long as the one before. A frame of a hologram
/// sphere with the panel at 1600 by 900 took WARP 16 ms, and drawing 15 a
/// second kept 2.4 of the processor's threads busy, 15% of a 16-thread
/// processor. Every refresh of a 60 Hz screen would take four times that.
const SOFTWARE_RATE: f64 = 15.0;

/// How long the screen the window is on takes to refresh, in seconds: 60
/// times a second where the system doesn't say, as in a browser.
fn refresh(window: &Window) -> f64 {
    let millihertz = window.current_monitor().and_then(|screen| screen.refresh_rate_millihertz());
    1000.0 / millihertz.filter(|&mhz| mhz >= 1000).unwrap_or(60_000) as f64
}

struct App {
    options: Options,
    /// The editor, until the window takes it.
    editor: Option<Editor>,
    /// How the opened window reaches the event loop: at once on the
    /// desktop, later in a browser, where opening the card is asynchronous.
    ready: EventLoopProxy<Wake>,
    live: Option<Live>,
}

impl App {
    /// The window and the card are open, or could not be opened: the MCP
    /// server is started if it was asked for, and the first frame drawn.
    fn opened(&mut self, event_loop: &ActiveEventLoop, opened: Result<Live, String>) {
        match opened {
            #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
            Ok(mut live) => {
                #[cfg(not(target_arch = "wasm32"))]
                if live.options.claude {
                    let ready = self.ready.clone();
                    match crate::mcp::serve(live.options.port, live.options.no_secret, move || {
                        drop(ready.send_event(Wake::Call))
                    }) {
                        Ok((port, calls)) => {
                            println!("{}", text::words!("run", "mcp", port = port));
                            live.calls = Some(calls);
                        },
                        Err(why) => crate::log("error", &why),
                    }
                }
                live.window.request_redraw();
                #[cfg(not(target_arch = "wasm32"))]
                let (smoke, window) = (live.options.smoke(), live.window.clone());
                self.live = Some(live);
                // A window not yet shown is never asked to redraw, so
                // its first frame is drawn here, and then it is shown
                // with that frame in it. The self-test's never is.
                #[cfg(not(target_arch = "wasm32"))]
                if !smoke {
                    self.draw(event_loop);
                    window.set_visible(true);
                }
            },
            Err(why) => {
                crate::log("error", &why);
                event_loop.exit();
            },
        }
    }

    /// The card was lost: it is opened again for the same window, keeping
    /// all that is not on the card (see `Live::reopen`), and a notice says
    /// what happened. If no card opens, the program ends with the reason,
    /// as it does when none opens at first. A browser opens a card only
    /// asynchronously, so a page is left as it is, its log saying why.
    #[cfg(not(target_arch = "wasm32"))]
    fn reopen(&mut self, event_loop: &ActiveEventLoop) {
        let Some(live) = self.live.take() else { return };
        match live.reopen() {
            Ok(mut live) => {
                live.shell.panel.notices.warning(text::words!("card", "reopened"));
                live.window.request_redraw();
                self.live = Some(live);
            },
            Err(why) => {
                crate::log("error", &why);
                event_loop.exit();
            },
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(live) = &mut self.live else { return };
        if live.options.smoke() && live.frames >= SMOKE_FRAMES {
            return;
        }
        // A minimised window at rest draws nothing.
        live.due = None;
        if !live.rest.draws(live.shell.panel.rest) {
            return;
        }
        let next = live.frame(event_loop);
        #[cfg(not(target_arch = "wasm32"))]
        if live.lost {
            return self.reopen(event_loop);
        }
        if live.options.smoke() && live.frames == SMOKE_FRAMES {
            let ms = format!("{:.2}", live.shell.frame_ms);
            println!("{}", text::words!("run", "smoke", frames = SMOKE_FRAMES, ms = ms));
            return event_loop.exit();
        }
        // The loop sleeps until something happens, or until the next frame
        // is due (see `about_to_wait`): a tooltip appears a moment after the
        // pointer comes to rest, when nothing else is happening.
        match next {
            Some(wait) if wait.is_zero() => live.window.request_redraw(),
            Some(wait) => live.due = Some(Instant::now() + wait),
            None => {},
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(editor) = self.editor.take() else { return };
        // On the desktop the window is shown once its first frame is
        // drawn (see `user_event`). Opening the card takes most of a
        // second, nearly all of it in the driver, and a window shown
        // before then is blank: white where the system paints it and
        // black where the card has yet to. Nothing can be drawn into it
        // sooner, a loading screen included, since drawing is the card's.
        #[cfg(not(target_arch = "wasm32"))]
        let shown = false;
        #[cfg(target_arch = "wasm32")]
        let shown = true;
        let attributes = Window::default_attributes().with_title("Brickwright").with_visible(shown);
        // The icon, at the size a title bar shows and at the larger size a
        // taskbar does. A page's icon is the page's own (`app/web/icon.svg`).
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = attributes.with_window_icon(icon(include_bytes!("../../assets/icon-32.png")));
        #[cfg(windows)]
        let attributes = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(
            attributes,
            icon(include_bytes!("../../assets/icon-256.png")),
        );
        // On the desktop the window has the size asked for. In a page the
        // canvas is added to the body and takes the size the page's style
        // gives it, so that it follows the browser's window.
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = {
            let (width, height) = self.options.size;
            attributes.with_inner_size(PhysicalSize::new(width, height))
        };
        #[cfg(target_arch = "wasm32")]
        let attributes = winit::platform::web::WindowAttributesExtWebSys::with_append(attributes, true);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                crate::log("error", &text::words!("run", "no_window", why = e));
                return event_loop.exit();
            },
        };
        let open = Live::open(window, self.options.clone(), editor);
        // On the desktop the card is opened here and now; a browser answers
        // later, and the event loop is woken with the window then.
        #[cfg(not(target_arch = "wasm32"))]
        self.opened(event_loop, pollster::block_on(open));
        #[cfg(target_arch = "wasm32")]
        {
            let ready = self.ready.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = ready.send_event(Wake::Opened(Box::new(open.await)));
            });
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, wake: Wake) {
        match wake {
            #[cfg(target_arch = "wasm32")]
            Wake::Opened(opened) => self.opened(event_loop, *opened),
            #[cfg(not(target_arch = "wasm32"))]
            Wake::Call => {
                let Some(live) = &mut self.live else { return };
                if live.answer_calls() {
                    event_loop.exit();
                }
                live.window.request_redraw();
            },
        }
    }

    /// The time a frame was due at has come: it is drawn. The loop also
    /// wakes for resting (see `about_to_wait`), which draws nothing.
    fn new_events(&mut self, _: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let (winit::event::StartCause::ResumeTimeReached { .. }, Some(live)) = (cause, &mut self.live) {
            if live.due.is_some_and(|due| due <= Instant::now()) {
                live.due = None;
                live.window.request_redraw();
            }
        }
    }

    /// The self-test's window is not shown, and a window that is not shown
    /// is never asked to redraw, so its frames are drawn from here.
    /// Otherwise, before the loop sleeps, what resting says is due is let
    /// go, and the loop sleeps until the next frame is due or resting has
    /// more to let go, whichever is first.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.options.smoke() {
            event_loop.set_control_flow(ControlFlow::Poll);
            return self.draw(event_loop);
        }
        let Some(live) = &mut self.live else { return };
        let wake = live.rest(Instant::now());
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = &mut self.live else { return };
        match &event {
            WindowEvent::CloseRequested => return event_loop.exit(),
            WindowEvent::RedrawRequested => return self.draw(event_loop),
            WindowEvent::Resized(size) => {
                live.rest.sized(size.width == 0 || size.height == 0, Instant::now());
                live.resize(*size, false);
            },
            WindowEvent::Focused(focused) => live.rest.focused(*focused, Instant::now()),
            WindowEvent::Occluded(hidden) => live.rest.hidden(*hidden, Instant::now()),
            // Taken to another screen, which may refresh at another rate.
            WindowEvent::Moved(_) => live.refresh = refresh(&live.window),
            // A prefab or a world dropped on the window is opened.
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(file) if crate::export::open::takes(file) => {
                live.shell.panel.open(file);
            },
            _ => {},
        }
        // Every other event goes to egui, which the panel and the view both
        // read their input from, and is a reason to draw a frame.
        let _ = live.input.on_window_event(&live.window, &event);
        live.window.request_redraw();
    }
}
