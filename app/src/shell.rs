//! The editor's frame: the scene with the panel over it, drawn into any
//! picture.
//!
//! The window and hidden mode both draw through this, so a screenshot taken
//! with no window shows exactly what the window would. The window feeds it
//! the mouse and keys; hidden mode feeds it none.

use crate::editor::Editor;
use crate::orbit::Orbit;
use crate::panel::Panel;
use crate::stage::Stage;
use crate::viewport::Viewport;
use brickwright_render::glam::Vec3;
use brickwright_render::{wgpu, Drawn, Gpu, Renderer};

pub struct Shell {
    pub editor: Editor,
    pub stage: Stage,
    pub panel: Panel,
    viewport: Viewport,
    /// The camera. `None` until there is something to frame it on.
    orbit: Option<Orbit>,
    /// Where the camera starts: the `--view` argument.
    view: [f32; 3],
    pub context: egui::Context,
    painter: egui_wgpu::Renderer,
    /// A running mean of the time from one frame to the next, in
    /// milliseconds, shown in the panel.
    pub frame_ms: f64,
}

/// What a frame asks of whoever drew it.
pub struct Asked {
    pub drawn: Drawn,
    /// What egui wants done outside the picture: the cursor, copied text.
    pub platform: egui::PlatformOutput,
    /// Whether another frame should follow at once: a drag or a key still
    /// held, or an animation of egui's own.
    pub again: bool,
}

impl Shell {
    /// A shell that draws pictures of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, editor: Editor, view: [f32; 3]) -> Shell {
        Shell {
            editor,
            stage: Stage::default(),
            panel: Panel::default(),
            viewport: Viewport::default(),
            orbit: None,
            view,
            context: egui::Context::default(),
            painter: egui_wgpu::Renderer::new(&gpu.device, format, Default::default()),
            frame_ms: 0.0,
        }
    }

    /// The camera, started where it takes in what is there. With nothing
    /// there, it looks at the origin from a room's distance.
    pub fn orbit(&mut self, gpu: &Gpu, renderer: &mut Renderer) -> &mut Orbit {
        self.stage.sync(&self.editor, gpu, renderer);
        let view = self.view;
        self.orbit.get_or_insert_with(|| match renderer.bounds() {
            Some((low, high)) => Orbit::framing(low, high, view),
            None => Orbit::framing(Vec3::splat(-40.0), Vec3::splat(40.0), view),
        })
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
        self.orbit(gpu, renderer);
        let orbit = self.orbit.as_mut().expect("made above");
        if !panel {
            let drawn = renderer.draw(gpu, encoder, target, size, &orbit.camera());
            return Asked { drawn, platform: Default::default(), again: false };
        }

        let (editor, stage, shown, viewport) =
            (&mut self.editor, &self.stage, &mut self.panel, &mut self.viewport);
        let (counts, frame_ms) = (stage.counts(), self.frame_ms);
        let output = self.context.run_ui(input, |ui| {
            egui::Panel::left("panel").resizable(false).default_size(300.0).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .show(ui, |ui| shown.show(ui, editor, counts, frame_ms));
            });
            // What the panel leaves of the window is the view.
            let rest = ui.available_rect_before_wrap();
            viewport.show(ui.ctx(), rest, editor, stage, orbit, shown, seconds.min(0.1));
        });
        // What the panel changed is shown in this same frame.
        self.stage.sync(&self.editor, gpu, renderer);
        let drawn = renderer.draw(gpu, encoder, target, size, &orbit.camera());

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
        let again =
            output.viewport_output.values().any(|viewport| viewport.repaint_delay.is_zero());
        Asked { drawn, platform: output.platform_output, again }
    }
}
