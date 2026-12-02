//! The editor's frame: the scene with the panel over it, drawn into any
//! picture.
//!
//! The window and hidden mode both draw through this, so a screenshot taken
//! with no window shows exactly what the window would. The window feeds it
//! the mouse and keys; hidden mode feeds it none.

use crate::editor::stage::Stage;
use crate::editor::Editor;
use crate::menus::controls::Controls;
use crate::panel::thumbs::Thumbs;
use crate::panel::Panel;
use crate::viewport::fly::Fly;
use crate::viewport::Viewport;
use brickwright_core::document::microbricks;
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
    pub graphics: crate::menus::graphics::GraphicsMenu,
    /// The help's window, which a ⓘ opens (see [`crate::menus::help`]).
    pub help: crate::menus::help::Help,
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
    /// milliseconds.
    pub frame_ms: f64,
    /// `frame_ms` as the panel shows it, and the seconds since it was
    /// brought up to date. It changes twice a second, so that while the
    /// camera moves the panel is the same from frame to frame and is not
    /// sent to the card again (see `sent`).
    shown_ms: (f64, f32),
    /// The panel's triangles as last sent to the card, and the screen they
    /// were sent for. Sending them costs a graphics card nothing, but
    /// Windows' software renderer 100 ns a byte, 17 ms a frame for the
    /// panel: so they are sent only when they changed.
    sent: (Vec<egui::ClippedPrimitive>, [u32; 2], f32),
}

/// Whether two lists of the panel's triangles are the same: the same
/// meshes in the same clips. A drawing call of egui's own is never the
/// same, as there is none to compare.
fn same(a: &[egui::ClippedPrimitive], b: &[egui::ClippedPrimitive]) -> bool {
    use egui::epaint::Primitive::Mesh;
    let alike = |a: &egui::ClippedPrimitive, b: &egui::ClippedPrimitive| {
        a.clip_rect == b.clip_rect && matches!((&a.primitive, &b.primitive), (Mesh(a), Mesh(b)) if a == b)
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b))
}

/// What a frame asks of whoever drew it.
pub struct Asked {
    pub drawn: Drawn,
    /// What egui wants done outside the picture: the cursor, copied text.
    pub platform: egui::PlatformOutput,
    /// When the next frame should be drawn if nothing happens first: at
    /// once (no time at all) while a key or a drag is held, after a while
    /// where egui has something due, such as a notice that goes after its
    /// few seconds, or never.
    pub next: Option<Duration>,
}

/// The picture a frame is drawn into, seen two ways. The scene's colours
/// are worked out in linear light, so it draws through an sRGB view, which
/// turns them into sRGB as they are stored. egui gives the panel's colours
/// in sRGB already and blends them as they are, so the panel draws through
/// a plain view of the same picture, and egui's shader leaves its colours
/// alone. Through an sRGB view the shader would turn each of the panel's
/// pixels into linear light first, with a power function, for the view to
/// turn it back, and blending would mix them in linear light, which egui's
/// colours are not chosen for. It is the setup egui is written for; on
/// Windows' software renderer it made no measurable difference to the time.
/// OpenGL can't see one picture two ways, so there the panel draws through
/// the sRGB view too (see rickwright_render::Gpu::panel_format).
/// https://docs.rs/egui-wgpu/0.37.0/egui_wgpu/fn.preferred_framebuffer_format.html
#[derive(Clone, Copy)]
pub struct Views<'a> {
    pub scene: &'a wgpu::TextureView,
    pub panel: &'a wgpu::TextureView,
}

impl Shell {
    /// A shell that draws pictures of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, editor: Editor, view: [f32; 3]) -> Shell {
        Shell {
            editor,
            stage: Stage::default(),
            panel: Panel::default(),
            controls: Controls::default(),
            help: crate::menus::help::Help::default(),
            graphics: crate::menus::graphics::GraphicsMenu::new(brickwright_render::Allowed::of(gpu, format)),
            viewport: Viewport::default(),
            thumbs: None,
            fly: None,
            view,
            context: egui::Context::default(),
            painter: painter(gpu, format),
            held: Vec::new(),
            pointing: (false, false),
            frame_ms: 0.0,
            shown_ms: (0.0, 0.0),
            sent: (Vec::new(), [0, 0], 0.0),
        }
    }

    /// The card was lost, and `gpu` is the one opened in its place, for
    /// pictures of `format`. What was on the lost card is made again on
    /// this one: egui's painter, with every texture it had, and the forms'
    /// bricks, which the next frame gives the new renderer. Everything
    /// else is kept: the editor, the camera, the panel with its open menus,
    /// notices and any task under way, and egui's own state, so the next
    /// frame shows what the last one did.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn reopen(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) {
        self.painter = painter(gpu, format);
        self.sent = (Vec::new(), [0, 0], 0.0);
        // egui sends a texture to the painter once, as it is made or
        // changed, and keeps no copy of it, apart from the letters' atlas.
        // The atlas is sent whole again (none exists before the first
        // frame); the help's pictures and the forms' are made again as
        // they are next shown.
        if self.context.cumulative_pass_nr() > 0 {
            use egui::epaint::{ImageDelta, TextureAtlas};
            let letters = self.context.fonts(|fonts| fonts.image());
            let delta = ImageDelta::full(letters, TextureAtlas::texture_options());
            self.context.tex_manager().write().set(egui::TextureId::default(), delta);
        }
        self.help.forget_pictures();
        self.thumbs = None;
        self.panel.thumbs.fill(None);
        self.stage.forget();
        self.graphics.allow(brickwright_render::Allowed::of(gpu, format));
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
                ([0, 1, 2].map(|a| low[a] + placed.at[a]), [0, 1, 2].map(|a| high[a] + placed.at[a]))
            },
        };
        // The box round its corners as the grid stands.
        let corner = |c: usize| {
            let on_grid = [0, 1, 2].map(|a| microbricks(if c >> a & 1 == 1 { high[a] } else { low[a] }));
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
        let round = if out.truncate().length() >= 0.01 { out.y.atan2(out.x) } else { -90f32.to_radians() };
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
            let views = Views { scene: &target.view, panel: &target.plain };
            self.frame(gpu, renderer, &mut encoder, views, size, input, 0.0, panel);
            gpu.queue.submit([encoder.finish()]);
        }
        let pixels = target.read(gpu).map_err(|e| unread(&e))?;
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, size.0, size.1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let written = encoder.write_header().and_then(|mut writer| writer.write_image_data(&pixels));
        written.map_err(|e| crate::text::words!("card", "png", why = e))?;
        Ok(png)
    }

    /// Lets go of what the card holds to draw (see [`crate::run::rest`]): with
    /// `bricks`, the forms' bricks too, which the next frame gives again.
    pub fn rest(&mut self, gpu: &Gpu, renderer: &mut Renderer, bricks: bool) {
        renderer.rest(gpu, bricks);
        if bricks {
            self.stage.forget();
        }
    }

    /// Draws one frame into `target`, a picture of `size` pixels: the
    /// panel is laid out and its changes made, the renderer is brought up
    /// to date, the scene is drawn, and the panel over it. `input` is the
    /// mouse and keys since the last frame, and `seconds` the time since
    /// it. With `panel` off, only the scene is drawn.
    #[expect(
        clippy::too_many_arguments,
        reason = "each is held by a different owner, the window or a hidden run, and borrowed apart; a struct of them would be built only to be taken apart here"
    )]
    pub fn frame(
        &mut self,
        gpu: &Gpu,
        renderer: &mut Renderer,
        encoder: &mut wgpu::CommandEncoder,
        target: Views,
        size: (u32, u32),
        input: egui::RawInput,
        seconds: f32,
        panel: bool,
    ) -> Asked {
        if seconds < 0.5 {
            let ms = seconds as f64 * 1000.0;
            self.frame_ms = if self.frame_ms == 0.0 { ms } else { self.frame_ms * 0.95 + ms * 0.05 };
        }
        self.shown_ms.1 += seconds;
        if self.shown_ms.1 >= 0.5 {
            self.shown_ms = (self.frame_ms, 0.0);
        }
        self.camera(gpu, renderer);
        let (cell, shown) = self.panel.grid;
        renderer.grid = if shown { cell as f32 } else { 0.0 };
        let fly = self.fly.as_mut().expect("made above");
        if !panel {
            let drawn = renderer.draw(gpu, encoder, target.scene, size, &fly.camera());
            return Asked { drawn, platform: Default::default(), next: None };
        }

        Thumbs::supply(&mut self.thumbs, gpu, &mut self.painter, &mut self.panel, &self.editor.previews);
        let (editor, stage, shown, viewport) = (&mut self.editor, &self.stage, &mut self.panel, &mut self.viewport);
        let controls = &mut self.controls;
        let graphics = &mut self.graphics;
        let help = &mut self.help;
        let (bricks, frame_ms) = (stage.counts().0, self.shown_ms.0);
        let mut flying = false;
        let mut output = self.context.run_ui(input, |ui| {
            // Before anything is drawn, so the words drawn name the keys
            // as they are now.
            controls.publish(ui.ctx());
            egui::Panel::left("panel").resizable(false).default_size(300.0).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| shown.show(ui, editor, bricks, frame_ms));
            });
            // What the panel leaves of the window is the view.
            let rest = ui.available_rect_before_wrap();
            // While the controls menu or the console is open the keys are
            // its own: the next one pressed may be a control's new key.
            let keys = !shown.busy();
            let seconds = seconds.min(0.1);
            flying = viewport.show(ui.ctx(), rest, editor, stage, fly, shown, controls, keys, seconds);
            if shown.graphics {
                graphics.show(ui.ctx(), &mut shown.graphics);
            }
            help.show(ui.ctx());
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
        #[cfg(not(target_arch = "wasm32"))]
        self.stage.take_built(std::mem::take(&mut self.panel.built));
        self.stage.sync(&self.editor, gpu, renderer);
        let camera = fly.camera();
        if std::mem::take(&mut self.panel.fit) {
            self.view = self.corner();
            self.fit();
        }
        renderer.marks = std::mem::take(&mut self.viewport.marks);
        let drawn = renderer.draw(gpu, encoder, target.scene, size, &camera);

        let shapes = self.context.tessellate(output.shapes, output.pixels_per_point);
        let screen =
            egui_wgpu::ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: output.pixels_per_point };
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.painter.update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }
        let for_screen = (screen.size_in_pixels, screen.pixels_per_point);
        if for_screen != (self.sent.1, self.sent.2) || !same(&shapes, &self.sent.0) {
            self.painter.update_buffers(&gpu.device, &gpu.queue, encoder, &shapes, &screen);
            self.sent = (shapes.clone(), for_screen.0, for_screen.1);
        }
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("panel"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.panel,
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
        // Something in view that moves, as a hologram's bands do, wants
        // frames too: the window paces those (see `crate::run::pace`).
        let next = if now { Some(Duration::ZERO) } else { due };
        Asked { drawn, platform: output.platform_output, next }
    }
}

/// What draws the panel on the card, for pictures of `format`.
fn painter(gpu: &Gpu, format: wgpu::TextureFormat) -> egui_wgpu::Renderer {
    egui_wgpu::Renderer::new(
        &gpu.device,
        gpu.panel_format(format),
        // egui reads its textures with `textureLoad` and blends the four
        // texels itself, where a card's sampler would. On a card the two
        // cost the same; Windows' software renderer took 80 ns a pixel to
        // sample, 40 ms a frame for the panel.
        egui_wgpu::RendererOptions { predictable_texture_filtering: true, ..Default::default() },
    )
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
            Fallback::OpenGl => crate::text::notice("opengl"),
            Fallback::Software => crate::text::notice("software"),
        })
        .collect();
    // Drawing in software says it all: the DirectX notice is not needed too.
    if gpu.software() {
        words.retain(|w| *w != crate::text::notice("directx"));
    }
    // Drawing in software leaves edges jagged too, and says so already.
    if !renderer.smooth() && !gpu.software() {
        words.push(crate::text::notice("unsmoothed"));
    }
    words
}

/// Says what has gone wrong on the card since this was last asked (see
/// [`brickwright_render::Faults`]): in the log, and where there is
/// something to do about it, in the notices too. A refused call is logged
/// only, since it is a fault in the program. A lost card is given back as
/// the error, every time it is asked, for the caller to act on: the window
/// opens the card again, and hidden mode, which has nothing else to draw
/// with, stops or refuses its pictures.
pub fn faults(gpu: &Gpu, notices: &mut crate::panel::notices::Notices) -> Result<(), String> {
    use crate::text::words;
    use brickwright_render::Fault;
    for fault in gpu.faults.take() {
        match fault {
            Fault::Lost(_) => {},
            Fault::OutOfMemory => {
                let said = words!("card", "out_of_memory");
                crate::log("error", &said);
                notices.warning(said);
            },
            Fault::Error(why) => crate::log("error", &words!("card", "refused_call", why = why)),
        }
    }
    gpu.faults.lost().map_or(Ok(()), |why| Err(words!("card", "lost", why = why)))
}

/// Why no card could be opened, in words, with what to do about it.
pub fn trouble(error: &brickwright_render::GpuError) -> String {
    use crate::text::words;
    use brickwright_render::GpuError;
    let why = match error {
        GpuError::Surface(e) => words!("card", "surface", why = e),
        GpuError::NoCard(e) => words!("card", "no_card", why = e),
        GpuError::Refused { card, error } => words!("card", "refused", card = card, why = error),
        GpuError::OnlyProcessor { card } => words!("card", "only_processor", card = card),
    };
    words!("card", "trouble", why = why)
}

/// Why a picture could not be read back from the card, in words.
pub fn unread(error: &brickwright_render::ReadError) -> String {
    use brickwright_render::ReadError;
    match error {
        ReadError::Unfinished(e) => crate::text::words!("card", "unfinished_picture", why = e),
        ReadError::Unmapped(e) => crate::text::words!("card", "unmapped", why = e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{Mesh, Primitive};

    fn square(colour: egui::Color32) -> egui::ClippedPrimitive {
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(egui::Rect::from_min_size(egui::pos2(1.0, 2.0), egui::vec2(3.0, 4.0)), colour);
        let clip_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0));
        egui::ClippedPrimitive { clip_rect, primitive: Primitive::Mesh(mesh) }
    }

    /// The panel is sent to the card again whenever anything in it
    /// changed, and only then.
    #[test]
    fn the_panel_is_sent_again_only_when_it_changed() {
        let red = vec![square(egui::Color32::RED)];
        assert!(same(&red, &red.clone()));
        assert!(!same(&red, &[square(egui::Color32::BLUE)]), "a colour changed");
        let mut moved = red.clone();
        moved[0].clip_rect = moved[0].clip_rect.translate(egui::vec2(1.0, 0.0));
        assert!(!same(&red, &moved), "a clip changed");
        assert!(!same(&red, &[]), "a mesh went");
        assert!(!same(&red, &[square(egui::Color32::RED), square(egui::Color32::RED)]));
    }

    /// A card that was lost is opened again under the same shell, and the
    /// shell shows what it showed: the camera where it was moved to, the
    /// panel with a menu open and its notices, and a picture the same to
    /// the byte as the one drawn on the lost card, so the panel's letters
    /// and the forms' pictures in its list reached the new card. A lost
    /// card can't be brought about in a test; a second card opened in its
    /// place, with the first let go, is what the window does once it is.
    #[test]
    fn a_reopened_card_shows_what_was_shown() {
        use brickwright_core::document::Document;
        use brickwright_core::form::Form;
        use brickwright_render::Offscreen;
        let open = || pollster::block_on(Gpu::hidden(false)).expect("a card, or the software renderer");
        let (format, size) = (Offscreen::FORMAT, (800, 600));
        let gpu = open();
        let mut renderer = Renderer::new(&gpu, format);
        let editor = Editor::new(Document::of(Form::new("cube").expect("a form")), Vec::new());
        let mut shell = Shell::new(&gpu, format, editor, [35.0, 30.0, 1.0]);
        shell.panel.graphics = true;
        shell.panel.notices.warning("kept");
        // The first picture makes the camera and the forms' pictures.
        shell.picture(&gpu, &mut renderer, format, size, true).expect("a picture");
        shell.turn(0.7);
        let camera = shell.fly.expect("made by the first picture").camera();
        let before = shell.picture(&gpu, &mut renderer, format, size, true).expect("a picture");

        drop((renderer, gpu));
        let gpu = open();
        let mut renderer = Renderer::new(&gpu, format);
        shell.reopen(&gpu, format);
        let after = shell.picture(&gpu, &mut renderer, format, size, true).expect("a picture");
        assert_eq!(shell.fly.map(|fly| fly.camera()), Some(camera), "the camera is where it was");
        assert!(shell.panel.graphics, "the menu is still open");
        assert_eq!(shell.panel.notices.words(), ["kept"]);
        assert!(before == after, "the picture on the new card is the one on the old");
    }
}
