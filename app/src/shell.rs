//! The editor's frame: the scene with the panel over it, drawn into any
//! picture.
//!
//! The window and hidden mode both draw through this, so a screenshot taken
//! with no window shows exactly what the window would. The window feeds it
//! the mouse and keys; hidden mode feeds it none.

use crate::controls::Controls;
use crate::editor::Editor;
use crate::fly::Fly;
use crate::panel::Panel;
use crate::stage::Stage;
use crate::thumbs::Thumbs;
use crate::viewport::Viewport;
use brickwright_render::glam::{Quat, Vec3};
use brickwright_render::{wgpu, Drawn, Gpu, Renderer};
use std::time::Duration;

pub struct Shell {
    pub editor: Editor,
    pub stage: Stage,
    pub panel: Panel,
    /// Which key does what. The usual keys, unless whoever made the shell
    /// puts the user's own here.
    pub controls: Controls,
    /// How the picture is drawn, which the Graphics menu changes.
    pub graphics: crate::graphics::GraphicsMenu,
    viewport: Viewport,
    /// What draws the pictures of the panel's list of forms, while any is
    /// still to be drawn.
    thumbs: Option<Thumbs>,
    /// The camera. `None` until there is something to frame it on.
    fly: Option<Fly>,
    /// Where the camera starts: the `--view` argument.
    view: [f32; 3],
    pub context: egui::Context,
    painter: egui_wgpu::Renderer,
    /// The keys a picture drawn with no window shows as held: those of
    /// the arrows and of the gyroscope.
    pub held: Vec<egui::Key>,
    /// Whether a picture drawn with no window points at the middle of the
    /// view, and whether it then clicks there once.
    pub pointing: (bool, bool),
    /// A running mean of the time from one frame to the next, in
    /// milliseconds, shown in the panel.
    pub frame_ms: f64,
}

/// What a frame asks of whoever drew it.
pub struct Asked {
    pub drawn: Drawn,
    /// What egui wants done outside the picture: the cursor, copied text.
    pub platform: egui::PlatformOutput,
    /// When the next frame should be drawn if nothing happens first: at
    /// once (no time at all) while a key or a drag is held, after a while
    /// where egui has something due, such as a tooltip that shows once the
    /// pointer has rested, or never.
    pub next: Option<Duration>,
}

impl Shell {
    /// A shell that draws pictures of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, editor: Editor, view: [f32; 3]) -> Shell {
        Shell {
            editor,
            stage: Stage::default(),
            panel: Panel::default(),
            controls: Controls::default(),
            graphics: crate::graphics::GraphicsMenu::new(brickwright_render::Allowed::of(
                gpu, format,
            )),
            viewport: Viewport::default(),
            thumbs: None,
            fly: None,
            view,
            context: egui::Context::default(),
            painter: egui_wgpu::Renderer::new(&gpu.device, format, Default::default()),
            held: Vec::new(),
            pointing: (false, false),
            frame_ms: 0.0,
        }
    }

    /// The box in the world of what is being worked on: the selected form,
    /// or its whole grid where whole grids are worked on.
    fn subject(&self) -> Option<(Vec3, Vec3)> {
        let placed = self.editor.selected()?;
        let grid = self.editor.document.grid(placed.grid)?;
        let (low, high) = match self.panel.whole {
            true => self.editor.document.grid_bounds(grid.id)?,
            false => {
                let (low, high) = placed.bounds();
                (
                    [0, 1, 2].map(|a| low[a] + placed.at[a]),
                    [0, 1, 2].map(|a| high[a] + placed.at[a]),
                )
            }
        };
        // The box round its corners as the grid stands.
        let corner = |c: usize| {
            let on_grid = [0, 1, 2].map(|a| if c >> a & 1 == 1 { high[a] } else { low[a] } as f32);
            Vec3::from(grid.in_world(on_grid))
        };
        let ends = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        Some((0..8).map(corner).fold(ends, |(low, high), at| (low.min(at), high.max(at))))
    }

    /// The camera, started where it takes in what is being worked on, or
    /// everything there is if no form is selected. With nothing there, it
    /// looks at the origin from a room's distance.
    pub fn camera(&mut self, gpu: &Gpu, renderer: &mut Renderer) -> &mut Fly {
        // A graphics setting changed in the menu is drawn with from here on.
        if std::mem::take(&mut self.graphics.changed) {
            renderer.set_graphics(gpu, self.graphics.chosen);
        }
        self.stage.sync(&self.editor, gpu, renderer);
        let view = self.view;
        let all = Some((Vec3::splat(-40.0), Vec3::splat(40.0)));
        let (low, high) = self.subject().or(renderer.bounds()).or(all).expect("a box");
        self.fly.get_or_insert_with(|| Fly::framing(low, high, view))
    }

    /// Where the camera is put back to: looking down on what is being
    /// worked on from its front right corner, along the diagonal that is
    /// at the same angle to x, y and z of its grid, about 35 degrees down
    /// for a level grid. The front is the side at low y of its grid, from
    /// where x runs to the right: the side an arch's opening is seen
    /// through.
    fn corner(&self) -> [f32; 3] {
        let placed = self.editor.selected();
        let grid = placed.and_then(|placed| self.editor.document.grid(placed.grid));
        let turn = grid.map_or(Quat::IDENTITY, |grid| Quat::from_array(grid.turn));
        let out = turn * Vec3::new(1.0, -1.0, 1.0).normalize();
        // Straight up or down from it, the camera has no way round.
        let round =
            if out.truncate().length() >= 0.01 { out.y.atan2(out.x) } else { -90f32.to_radians() };
        [round.to_degrees(), out.z.clamp(-1.0, 1.0).asin().to_degrees(), 1.0]
    }

    /// Puts the camera back where it takes in what is being worked on. It
    /// is placed at the next frame.
    pub fn fit(&mut self) -> &mut Shell {
        self.fly = None;
        self
    }

    /// Turns the camera round the scene by an angle, in radians.
    pub fn turn(&mut self, by: f32) {
        if let Some(fly) = &mut self.fly {
            fly.swing(by);
        }
    }

    /// A picture of the editor as a PNG's bytes, drawn with no window and
    /// no mouse: for `--screenshot` and for the MCP screenshot tool.
    /// `format` is the format this shell was made for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn picture(
        &mut self,
        gpu: &Gpu,
        renderer: &mut Renderer,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        panel: bool,
    ) -> Result<Vec<u8>, String> {
        let target = brickwright_render::Offscreen::of(gpu, format, size);
        // The keys a picture is to show as held go down in its first frame
        // and stay down.
        let key = |key: &egui::Key| egui::Event::Key {
            key: *key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let mut events: Vec<egui::Event> = self.held.iter().map(key).collect();
        // Nobody points in a picture, so while grids are looked into, or
        // where it is asked for, the middle of the picture is pointed at.
        // A click there, if one is asked for, is in the second frame, once
        // the view knows the pointer is over it; the third shows what the
        // click did.
        let middle = egui::pos2(size.0 as f32 / 2.0, size.1 as f32 / 2.0);
        if self.panel.debug || self.pointing.0 {
            events.push(egui::Event::PointerMoved(middle));
        }
        let button = |pressed| egui::Event::PointerButton {
            pos: middle,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut clicks = match self.pointing.1 {
            true => vec![button(true), button(false)],
            false => Vec::new(),
        };
        // egui lays a panel out over two frames: the first measures it.
        for frame in 0..3 {
            if frame == 1 {
                events = std::mem::take(&mut clicks);
            }
            let input = egui::RawInput {
                // A second between frames, so that a key shown as held has
                // been held long enough to be a hold and not a tap.
                time: Some(frame as f64),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(size.0 as f32, size.1 as f32),
                )),
                events: std::mem::take(&mut events),
                ..Default::default()
            };
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.frame(gpu, renderer, &mut encoder, &target.view, size, input, 0.0, panel);
            gpu.queue.submit([encoder.finish()]);
        }
        let pixels = target.read(gpu)?;
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, size.0, size.1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let written =
            encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels));
        written.map_err(|e| format!("the picture could not be made into a PNG ({e})."))?;
        Ok(png)
    }

    /// Draws one frame into `target`, a picture of `size` pixels: the
    /// panel is laid out and its changes made, the renderer is brought up
    /// to date, the scene is drawn, and the panel over it. `input` is the
    /// mouse and keys since the last frame, and `seconds` the time since
    /// it. With `panel` off, only the scene is drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        gpu: &Gpu,
        renderer: &mut Renderer,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        input: egui::RawInput,
        seconds: f32,
        panel: bool,
    ) -> Asked {
        if seconds < 0.5 {
            let ms = seconds as f64 * 1000.0;
            self.frame_ms =
                if self.frame_ms == 0.0 { ms } else { self.frame_ms * 0.95 + ms * 0.05 };
        }
        self.camera(gpu, renderer);
        let (cell, shown) = self.panel.grid;
        renderer.grid = if shown { cell as f32 } else { 0.0 };
        let fly = self.fly.as_mut().expect("made above");
        if !panel {
            let drawn = renderer.draw(gpu, encoder, target, size, &fly.camera());
            return Asked { drawn, platform: Default::default(), next: None };
        }

        Thumbs::supply(
            &mut self.thumbs,
            gpu,
            &mut self.painter,
            &mut self.panel,
            &self.editor.previews,
        );
        let (editor, stage, shown, viewport) =
            (&mut self.editor, &self.stage, &mut self.panel, &mut self.viewport);
        let controls = &mut self.controls;
        let graphics = &mut self.graphics;
        let (counts, frame_ms) = (stage.counts(), self.frame_ms);
        let mut flying = false;
        let mut output = self.context.run_ui(input, |ui| {
            egui::Panel::left("panel").resizable(false).default_size(300.0).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| shown.show(ui, editor, counts, frame_ms));
            });
            // What the panel leaves of the window is the view.
            let rest = ui.available_rect_before_wrap();
            // While the controls menu or the console is open the keys are
            // its own: the next one pressed may be a control's new key.
            let keys = !shown.busy();
            let seconds = seconds.min(0.1);
            flying =
                viewport.show(ui.ctx(), rest, editor, stage, fly, shown, controls, keys, seconds);
            if shown.graphics {
                graphics.show(ui.ctx(), &mut shown.graphics);
            }
            if shown.controls {
                controls.show(ui.ctx(), &mut shown.controls);
            }
            shown.commands(ui.ctx(), rest, editor, controls);
            // A form that is taking long to build has its bar.
            #[cfg(not(target_arch = "wasm32"))]
            if let Some((share, began)) = stage.building() {
                crate::task::bar(ui.ctx(), rest, &crate::text::panel("building"), share, began);
            }
        });
        // What the panel changed is shown in this same frame.
        self.stage.glowing = std::mem::take(&mut self.viewport.glowing);
        self.stage.sliced = self.viewport.sliced.take();
        self.stage.carried = self.viewport.carried.take();
        self.stage.sync(&self.editor, gpu, renderer);
        let camera = fly.camera();
        if std::mem::take(&mut self.panel.fit) {
            self.view = self.corner();
            self.fit();
        }
        renderer.marks = std::mem::take(&mut self.viewport.marks);
        let drawn = renderer.draw(gpu, encoder, target, size, &camera);

        let shapes = self.context.tessellate(output.shapes, output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: output.pixels_per_point,
        };
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.painter.update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }
        self.painter.update_buffers(&gpu.device, &gpu.queue, encoder, &shapes, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("panel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.painter.render(&mut pass.forget_lifetime(), &shapes, &screen);
        }
        for id in &output.textures_delta.free {
            self.painter.free_texture(id);
        }
        // Every change of the panel's textures has been made on the card.
        output.textures_delta.clear();
        // A camera to be fitted again is fitted in the next frame. A camera
        // flying must be drawn again at once: a key held down sends no
        // events, and frames drawn only on events would stop and start.
        // A form being built in the background is shown by the frame
        // after it is done, so frames are drawn until then.
        let now = self.fly.is_none() || flying || self.stage.busy();
        let due = output.viewport_output.values().map(|viewport| viewport.repaint_delay).min();
        // egui says "never" as the longest time there is.
        let due = due.filter(|delay| *delay < Duration::from_secs(3600));
        let next = if now { Some(Duration::ZERO) } else { due };
        Asked { drawn, platform: output.platform_output, next }
    }
}

/// What the program gave up to draw at all, in words for the notices and
/// the log: a backend other than the usual, drawing on the processor, and
/// edges left unsmoothed.
pub fn given_up(gpu: &Gpu, renderer: &Renderer) -> Vec<String> {
    use brickwright_render::Fallback;
    let mut words: Vec<String> = gpu
        .fallbacks
        .iter()
        .map(|fallback| match fallback {
            Fallback::DirectX => crate::text::notice("directx"),
            Fallback::Software => crate::text::notice("software"),
        })
        .collect();
    // Drawing in software says it all: the DirectX notice is not needed too.
    if gpu.fallbacks.contains(&Fallback::Software) {
        words.retain(|w| *w != crate::text::notice("directx"));
    }
    // Drawing in software leaves edges jagged too, and says so already.
    if !renderer.smooth() && !gpu.fallbacks.contains(&Fallback::Software) {
        words.push(crate::text::notice("unsmoothed"));
    }
    words
}
