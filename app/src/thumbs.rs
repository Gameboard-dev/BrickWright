//! Small pictures of the forms, one of each as it is when it is added: what
//! the panel's list shows, and what is dragged from it into the view.
//!
//! A picture is drawn the first time its place in the list is seen, so
//! starting the editor draws only the row that shows. It is drawn by the
//! same renderer code as the scene, so it shows the bricks the form really
//! makes. The renderer that draws the pictures is their own: the scene's
//! holds the scene, and is made for the window's format, which need not be
//! the one egui takes pictures in.

use crate::editor::Editor;
use crate::fly::Fly;
use crate::panel::Panel;
use crate::stage::Stage;
use brickwright_core::document::Document;
use brickwright_core::form::Form;
use brickwright_render::{wgpu, Gpu, Renderer};

/// How many pixels a picture is along each side: twice the points it is
/// shown at, so that it is sharp on a dense screen too.
const SIDE: u32 = 2 * crate::ui::THUMB as u32;

/// Where the camera stands, as `--view` gives it: round to the right of the
/// front, a little above, and as far off as takes the whole form in.
const VIEW: [f32; 3] = [-60.0, 25.0, 1.0];

/// The forms looked down on from higher up, each with how many degrees
/// above the ground: a cone seen from low down is a triangle, and shows
/// that it is round only from above.
const TILTS: [(&str, f32); 1] = [("cone", 45.0)];

/// The format a picture is drawn in: sRGB bytes, which egui shows as they
/// are.
const DRAWN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// What is behind the form in its picture: the dark grey of the panel, as
/// the amounts of light that the card clears to.
const BEHIND: wgpu::Color = wgpu::Color { r: 0.024, g: 0.024, b: 0.027, a: 1.0 };

/// What draws the pictures. It is kept only while a form is without one.
pub struct Thumbs {
    renderer: Renderer,
    /// One document and one stage for them all: given the next form, the
    /// stage takes the last away.
    editor: Editor,
    stage: Stage,
}

impl Thumbs {
    /// Draws the pictures the panel's list found wanting in the last
    /// frame, and lets go of what draws them once every form has its own.
    pub fn supply(
        thumbs: &mut Option<Thumbs>,
        gpu: &Gpu,
        painter: &mut egui_wgpu::Renderer,
        panel: &mut Panel,
    ) {
        for index in std::mem::take(&mut panel.wanted) {
            let key = Form::KEYS[index];
            let form = Form::new(key).expect("a form's key");
            let picture = thumbs.get_or_insert_with(|| Thumbs::new(gpu)).draw(gpu, painter, form);
            panel.thumbs[index] = Some(picture);
        }
        if panel.thumbs.iter().all(Option::is_some) {
            *thumbs = None;
        }
    }

    fn new(gpu: &Gpu) -> Thumbs {
        let mut renderer = Renderer::new(gpu, DRAWN);
        (renderer.ground, renderer.sky) = (false, BEHIND);
        Thumbs { renderer, editor: Editor::default(), stage: Stage::default() }
    }

    /// Draws the picture of a form, and gives it to egui's `painter` to
    /// show.
    fn draw(
        &mut self,
        gpu: &Gpu,
        painter: &mut egui_wgpu::Renderer,
        form: Form,
    ) -> egui::TextureId {
        // egui takes a picture as bytes already made ready for the screen,
        // and the renderer makes them so only when it draws into an sRGB
        // picture. So the one texture is seen both ways: drawn into as
        // sRGB, and handed to egui as plain bytes.
        // https://docs.rs/wgpu/latest/wgpu/struct.TextureDescriptor.html#structfield.view_formats
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("thumb"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[DRAWN],
        });
        let drawn = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(DRAWN),
            ..Default::default()
        });
        let tilt = TILTS.iter().find(|(key, _)| *key == form.key()).map_or(VIEW[1], |tilt| tilt.1);
        self.editor.document = Document::of(form);
        self.stage.sync(&self.editor, gpu, &mut self.renderer);
        let (low, high) = self.renderer.bounds().expect("a form has bricks");
        let camera = Fly::framing(low, high, [VIEW[0], tilt, VIEW[2]]).camera();
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.renderer.draw(gpu, &mut encoder, &drawn, (SIDE, SIDE), &camera);
        // Sent at once: the camera is written to the card when the frame
        // is, so two pictures in one go would share the last one's.
        gpu.queue.submit([encoder.finish()]);
        let shown = texture.create_view(&Default::default());
        painter.register_native_texture(&gpu.device, &shown, wgpu::FilterMode::Linear)
    }
}
