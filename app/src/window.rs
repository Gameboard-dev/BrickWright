//! The window: the scene, drawn when something changes, and the camera's
//! mouse and keys. The same code runs on the desktop and in a web page.

use crate::args::Options;
use crate::orbit::Orbit;
use brickwright_core::Brick;
use brickwright_render::glam::Vec3;
use brickwright_render::{wgpu, Gpu, Renderer};
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// The fly keys, and the way each moves the camera: right, forward, up.
const FLY: [(KeyCode, [f32; 3]); 6] = [
    (KeyCode::KeyD, [1.0, 0.0, 0.0]),
    (KeyCode::KeyA, [-1.0, 0.0, 0.0]),
    (KeyCode::KeyW, [0.0, 1.0, 0.0]),
    (KeyCode::KeyS, [0.0, -1.0, 0.0]),
    (KeyCode::KeyE, [0.0, 0.0, 1.0]),
    (KeyCode::KeyQ, [0.0, 0.0, -1.0]),
];

/// How many frames `--smoke` draws before it closes the window.
const SMOKE_FRAMES: u32 = 60;

/// Opens the window and runs until it is closed. In a browser it returns at
/// once and the page keeps the window running.
pub fn run(options: Options, bricks: Vec<Brick>) -> Result<(), String> {
    let event_loop = EventLoop::<Result<Live, String>>::with_user_event()
        .build()
        .map_err(|e| format!("the window system could not be started ({e})."))?;
    #[allow(unused_mut)]
    let mut app = App {
        options,
        bricks: Some(bricks),
        ready: event_loop.create_proxy(),
        live: None,
        held: Vec::new(),
        frames: 0,
        buttons: [false; 2],
        cursor: None,
        control: false,
    };
    #[cfg(not(target_arch = "wasm32"))]
    return event_loop
        .run_app(&mut app)
        .map_err(|e| format!("the window stopped with an error ({e})."));
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
        Ok(())
    }
}

/// Everything that exists once the window and the card are open.
pub struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The format frames are drawn in: the surface's, as sRGB.
    format: wgpu::TextureFormat,
    gpu: Gpu,
    renderer: Renderer,
    orbit: Orbit,
    summary: String,
    /// The scene's bricks, kept for Copy, which a web page does not have.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    bricks: Vec<Brick>,
    last_frame: Instant,
    /// A running mean of the time from one frame to the next, in
    /// milliseconds, while frames follow each other without pause.
    frame_ms: f64,
    titled: Instant,
}

impl Live {
    async fn open(
        window: Arc<Window>,
        options: Options,
        bricks: Vec<Brick>,
    ) -> Result<Live, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).map_err(|e| {
            format!("the window could not be drawn to ({e}); update the graphics driver.")
        })?;
        let gpu = Gpu::new(&instance, Some(&surface)).await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("the graphics card cannot draw to this window; update its driver.")?;
        // Colours are worked out in linear light and stored as sRGB. A
        // browser's canvas is not an sRGB format itself, so frames are drawn
        // through an sRGB view of it; on the desktop the two are the same.
        let format = config.format.add_srgb_suffix();
        config.view_formats = vec![format];
        config.present_mode = if options.vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        surface.configure(&gpu.device, &config);
        let mut renderer = Renderer::new(&gpu, format);
        let shown = crate::show(&gpu, &mut renderer, &bricks);
        let (low, high) = renderer.bounds().unwrap_or((Vec3::ZERO, Vec3::ONE));
        let now = Instant::now();
        Ok(Live {
            window,
            surface,
            config,
            format,
            gpu,
            renderer,
            orbit: Orbit::framing(low, high, options.view),
            summary: format!("{} bricks, {} faces", shown.bricks, shown.faces),
            bricks,
            last_frame: now,
            frame_ms: 0.0,
            titled: now,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        (self.config.width, self.config.height) = (size.width.max(1), size.height.max(1));
        self.surface.configure(&self.gpu.device, &self.config);
        self.window.request_redraw();
    }

    /// Draws one frame. `moving` says frames follow each other (a key is
    /// held or the camera spins), so the time between them is a frame time.
    fn frame(&mut self, moving: bool) {
        use wgpu::CurrentSurfaceTexture as Current;
        let texture = match self.surface.get_current_texture() {
            Current::Success(texture) | Current::Suboptimal(texture) => texture,
            // The window changed under the surface: fit it again and retry.
            Current::Outdated | Current::Lost => return self.resize(self.window.inner_size()),
            // Nothing to draw to just now (minimised, covered, slow): skip.
            _ => return,
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        });
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let size = (self.config.width, self.config.height);
        self.renderer.draw(&self.gpu, &mut encoder, &view, size, &self.orbit.camera());
        self.gpu.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.gpu.queue.present(texture);

        let now = Instant::now();
        let ms = (now - self.last_frame).as_secs_f64() * 1000.0;
        self.last_frame = now;
        if moving && ms < 500.0 {
            self.frame_ms =
                if self.frame_ms == 0.0 { ms } else { self.frame_ms * 0.95 + ms * 0.05 };
        }
        if (now - self.titled).as_secs_f64() > 0.5 {
            self.titled = now;
            self.window.set_title(&format!(
                "Brickwright | {} | {:.1} ms a frame while moving",
                self.summary, self.frame_ms
            ));
        }
    }
}

struct App {
    options: Options,
    /// The scene, until the window takes it.
    bricks: Option<Vec<Brick>>,
    /// How the opened window reaches the event loop: at once on the
    /// desktop, later in a browser, where opening the card is asynchronous.
    ready: EventLoopProxy<Result<Live, String>>,
    live: Option<Live>,
    held: Vec<KeyCode>,
    /// Frames drawn so far.
    frames: u32,
    /// Whether the left and right mouse buttons are down.
    buttons: [bool; 2],
    cursor: Option<(f64, f64)>,
    /// Whether a Ctrl key is down.
    control: bool,
}

impl App {
    fn moving(&self) -> bool {
        self.options.spin || self.options.smoke || !self.held.is_empty()
    }

    /// Draws a frame, and asks for the next one while the camera is moving.
    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let moving = self.moving();
        let Some(live) = &mut self.live else { return };
        // Held keys and the spin move the camera by the time since the last
        // frame, so the speed does not depend on the frame rate.
        let seconds = live.last_frame.elapsed().as_secs_f32().min(0.1);
        for (_, [right, forward, up]) in FLY.iter().filter(|(key, _)| self.held.contains(key)) {
            let step = 0.6 * seconds;
            live.orbit.move_by(right * step, forward * step, up * step);
        }
        if self.options.spin || self.options.smoke {
            live.orbit.turn += 0.3 * seconds;
        }
        live.frame(moving);
        self.frames += 1;
        if self.options.smoke && self.frames == SMOKE_FRAMES {
            println!("smoke: {SMOKE_FRAMES} frames, {:.2} ms a frame", live.frame_ms);
            event_loop.exit();
        } else if moving {
            live.window.request_redraw();
        }
    }
}

impl ApplicationHandler<Result<Live, String>> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(bricks) = self.bricks.take() else {
            return;
        };
        let attributes = Window::default_attributes()
            .with_title("Brickwright")
            .with_visible(!self.options.smoke);
        // On the desktop the window has the size asked for. In a page the
        // canvas is added to the body and takes the size the page's style
        // gives it, so that it follows the browser's window.
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = {
            let (width, height) = self.options.size;
            attributes.with_inner_size(PhysicalSize::new(width, height))
        };
        #[cfg(target_arch = "wasm32")]
        let attributes =
            winit::platform::web::WindowAttributesExtWebSys::with_append(attributes, true);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                crate::log("error", &format!("the window could not be opened ({e})."));
                return event_loop.exit();
            }
        };
        let open = Live::open(window, self.options.clone(), bricks);
        let ready = self.ready.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ready.send_event(pollster::block_on(open));
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let _ = ready.send_event(open.await);
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, opened: Result<Live, String>) {
        match opened {
            Ok(live) => {
                live.window.request_redraw();
                self.live = Some(live);
            }
            Err(why) => {
                crate::log("error", &why);
                event_loop.exit();
            }
        }
    }

    /// The self-test's window is not shown, and a window that is not shown
    /// is never asked to redraw, so its frames are drawn from here.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.options.smoke {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
            self.draw(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = &mut self.live else { return };
        match event {
            WindowEvent::CloseRequested => return event_loop.exit(),
            WindowEvent::Resized(size) => return live.resize(size),
            WindowEvent::RedrawRequested => return self.draw(event_loop),
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => self.buttons[0] = down,
                    MouseButton::Right => self.buttons[1] = down,
                    _ => {}
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x, position.y);
                let (dx, dy) =
                    self.cursor.map_or((0.0, 0.0), |(px, py)| ((x - px) as f32, (y - py) as f32));
                self.cursor = Some((x, y));
                match self.buttons {
                    [true, _] => live.orbit.turn_by(dx, dy),
                    // Sliding the scene with the cursor moves the target the other way.
                    [_, true] => {
                        let scale = 1.0 / live.config.height as f32;
                        live.orbit.move_by(-dx * scale, 0.0, 0.0);
                        live.orbit.move_by(0.0, dy * scale, 0.0);
                    }
                    _ => return,
                }
            }
            WindowEvent::MouseWheel { delta, .. } => live.orbit.zoom_by(match delta {
                MouseScrollDelta::LineDelta(_, lines) => lines,
                MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / 50.0,
            }),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.control = modifiers.state().control_key();
                return;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                // Ctrl+C: the scene to the clipboard as a prefab. Not in a
                // web page, which can put no file there.
                #[cfg(not(target_arch = "wasm32"))]
                if self.control && key == KeyCode::KeyC && event.state == ElementState::Pressed {
                    let said = crate::export::clipboard::copy(&live.bricks);
                    let (level, said) = match &said {
                        Ok(said) => ("info", said),
                        Err(why) => ("error", why),
                    };
                    crate::log(level, said);
                    live.window.set_title(&format!("Brickwright | {said}"));
                    return;
                }
                if !FLY.iter().any(|(fly, _)| *fly == key) {
                    return;
                }
                self.held.retain(|held| *held != key);
                if event.state == ElementState::Pressed {
                    self.held.push(key);
                }
            }
            // Focus lost with a key down would leave it held for ever.
            WindowEvent::Focused(false) => self.held.clear(),
            _ => return,
        }
        // Whatever reached here changed the picture: draw it. Nothing else
        // asks for a frame, so a still window costs nothing.
        live.window.request_redraw();
    }
}
