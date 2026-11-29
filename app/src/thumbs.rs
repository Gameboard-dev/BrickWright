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
use crate::previews::Previews;
use crate::stage::Stage;
use brickwright_core::document::Document;
use brickwright_core::form::Form;
use brickwright_render::{wgpu, Gpu, Renderer};

/// How many pixels a picture is along each side: twice the points it is
/// shown at, so that it is sharp on a dense screen too.
const SIDE: u32 = 2 * crate::ui::THUMB as u32;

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
        previews: &Previews,
    ) {
        for index in std::mem::take(&mut panel.wanted) {
            let key = Form::KEYS[index];
            let form = previews.form(key).expect("a form's key");
            let thumbs = thumbs.get_or_insert_with(|| Thumbs::new(gpu));
            let picture =
                thumbs.draw(gpu, painter, form, |low, high| previews.view(key, low, high));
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
        view: impl Fn([f32; 3], [f32; 3]) -> [f32; 2],
    ) -> egui::TextureId {
        // egui takes a picture as bytes already made ready for the screen,
        // and the renderer makes them so only when it draws into an sRGB
        // picture. So the one texture is seen both ways: drawn into as
        // sRGB, and handed to egui as plain bytes.
        // https://docs.rs/wgpu/latest/wgpu/struct.TextureDescriptor.html#structfield.view_formats
        // A card that can't see a texture both ways (OpenGL) draws into an
        // sRGB texture of its own, whose bytes are then copied across: a
        // copy between formats that differ only in sRGB leaves them as
        // they are.
        let both = gpu.views_both_ways();
        let size = wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 };
        let make = |format, usage, view_formats: &[wgpu::TextureFormat]| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("thumb"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        use wgpu::TextureUsages as Usage;
        let shown_usage = Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING | Usage::COPY_DST;
        let texture =
            make(wgpu::TextureFormat::Rgba8Unorm, shown_usage, if both { &[DRAWN] } else { &[] });
        let apart = (!both).then(|| make(DRAWN, Usage::RENDER_ATTACHMENT | Usage::COPY_SRC, &[]));
        let drawn = match &apart {
            Some(apart) => apart.create_view(&Default::default()),
            None => texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(DRAWN),
                ..Default::default()
            }),
        };
        // Framed on the corners of its bricks: on its box, a round form
        // such as a vase would leave the box's empty corners round it. The
        // way it is seen is from its box, which the renderer's bounds are
        // not: they are its tiles', on a lattice of their own.
        let placed = Document::of(form);
        let stands = placed.forms()[0];
        let (low, high) = stands.bounds();
        let corner = |v: [i32; 3]| brickwright_render::glam::Vec3::from(v.map(|c| c as f32));
        let corners = |low: [i32; 3], high: [i32; 3]| {
            (0..8).map(move |c| {
                corner(std::array::from_fn(|a| if c >> a & 1 == 1 { high[a] } else { low[a] }))
            })
        };
        let mut points: Vec<_> =
            stands.bricks().iter().flat_map(|b| corners(b.min, b.max())).collect();
        // A form whose bricks are all on grids of their own, as a pyramid
        // on a triangle, is framed on its box.
        if points.is_empty() {
            points.extend(corners(low, high));
        }
        let angles = view(corner(low).to_array(), corner(high).to_array());
        let camera = Fly::fitting(&points, angles).camera();
        self.editor.document = placed;
        self.stage.sync(&self.editor, gpu, &mut self.renderer);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.renderer.draw(gpu, &mut encoder, &drawn, (SIDE, SIDE), &camera);
        if let Some(apart) = &apart {
            encoder.copy_texture_to_texture(apart.as_image_copy(), texture.as_image_copy(), size);
        }
        // Sent at once: the camera is written to the card when the frame
        // is, so two pictures in one go would share the last one's.
        gpu.queue.submit([encoder.finish()]);
        let shown = texture.create_view(&Default::default());
        painter.register_native_texture(&gpu.device, &shown, wgpu::FilterMode::Linear)
    }
}
