//! The faces seen through (Glass, Translucent Plastic and Hologram), blended
//! in any order: weighted blended order-independent transparency, by Morgan
//! McGuire and Louis Bavoil ([Weighted Blended Order-Independent
//! Transparency](https://jcgt.org/published/0002/02/09/), JCGT 2013).
//!
//! Laying each face over the picture by its opacity is right only from the
//! back forwards, and the faces of one tile come in the order of its buffer.
//! Here every face seen through is drawn into two pictures of their own
//! instead, with additions and products, which come out the same in any
//! order:
//!
//! - the **sum**: in its colour, each face's colour times its opacity times
//!   its weight, added; in its alpha, the product of one less each face's
//!   opacity, which is how much of what is behind them all still shows;
//!
//! - the **weights**: each face's opacity times its weight, added.
//!
//! Then one pass over the screen lays their average colour, the sum's
//! colour over the weights, over the picture, as opaque as one less the
//! sum's alpha. Where one face covers a pixel, that is the face laid over
//! the picture as before, whatever its weight. Where several do, the
//! weights say which of them shows the most (see `weight` in
//! `shaders/scene/brick.wgsl`).
//!
//! Both pictures are blended with one blend state, the colour added and the
//! alpha multiplied, so no card needs to blend two pictures differently in
//! one pass (wgpu's `INDEPENDENT_BLEND`, which some OpenGL lacks). Both
//! formats are ones WebGPU promises every card can draw into, blend and
//! average with 4 samples a pixel (see [`crate::Gpu::samples`] for more).

use crate::scene::pipelines::{depth, layout, module, pipeline, texture_entry, Recipe};

/// The sum's format: half floats, as the paper's, so that weights of many
/// sizes add without the colour being rounded away.
pub(crate) const SUM: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The weights' format.
pub(crate) const WEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// One shader for the pass over the screen; the faces are drawn by the
/// bricks' shader.
const SHADER: &str =
    concat!(include_str!("../shaders/screen.wgsl"), "\n", include_str!("../shaders/effects/transparency.wgsl"));

/// The colour added and the alpha multiplied, for both pictures: the
/// weights have no alpha, so they are only added.
const ADD_AND_MULTIPLY: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

/// What is made once: the pipelines and the layout of what the pass over
/// the screen reads.
pub(crate) struct Transparency {
    /// Draws the faces seen through into the sum and the weights.
    pub faces: wgpu::RenderPipeline,
    /// Lays the sum and the weights over the picture.
    over: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    samples: u32,
}

/// The sum and the weights of one frame's size, made while a face seen
/// through is in view and let go when none has been for a while, as the
/// reflections' pictures are (see `Renderer::draw`).
pub(crate) struct Layers {
    /// What the faces are drawn into: with several samples a pixel where
    /// the picture has them.
    drawn: [wgpu::TextureView; 2],
    /// Where the samples are averaged into, with one sample a pixel; none
    /// where `drawn` has one already.
    averaged: Option<[wgpu::TextureView; 2]>,
    /// What the pass over the screen reads.
    group: wgpu::BindGroup,
}

impl Transparency {
    /// The pipelines, for faces drawn as `faces` draws solid ones, and the
    /// pass over a picture of `format`, both with `faces`' samples.
    pub fn new(device: &wgpu::Device, faces: Recipe, format: wgpu::TextureFormat) -> Transparency {
        let target = |format| wgpu::ColorTargetState {
            format,
            blend: Some(ADD_AND_MULTIPLY),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let samples = faces.samples;
        // Tested against the solid faces' depth, so what is in front hides
        // them, and writing none, so that they hide nothing behind them.
        // Every side is drawn, the sides turned away from the eye too: they
        // are the inside of a form's far wall, seen through its near one.
        let faces = pipeline(
            device,
            Recipe {
                label: "see through",
                cull: None,
                fragment: Some(("see_through_fragment", target(SUM))),
                second_target: Some(target(WEIGHTS)),
                // reversed depth: nearer is greater (see `Camera::view_proj`)
                depth: Some(depth(wgpu::CompareFunction::Greater, false)),
                ..faces
            },
        );
        let shader = module(device, "through", SHADER);
        let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
        let layout =
            layout(device, "through", &[texture_entry(0, unfiltered, false), texture_entry(1, unfiltered, false)]);
        // Over the picture in the pass that draws the marks, which has the
        // depth: tested against nothing, and writing none.
        let over = pipeline(
            device,
            Recipe {
                label: "through over",
                module: &shader,
                groups: &[Some(&layout)],
                vertex: "through_vertex",
                instances: None,
                cull: None,
                fragment: Some((
                    "through_fragment",
                    wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    },
                )),
                second_target: None,
                constants: &[],
                depth: Some(depth(wgpu::CompareFunction::Always, false)),
                samples,
            },
        );
        Transparency { faces, over, layout, samples }
    }

    /// The sum and the weights for a picture of `size` pixels.
    pub fn layers(&self, device: &wgpu::Device, size: (u32, u32)) -> Layers {
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let read = drawn | wgpu::TextureUsages::TEXTURE_BINDING;
        let picture =
            |label, format, samples, usage| crate::card::picture(device, label, size, format, samples, usage, &[]);
        let (drawn, averaged) = match self.samples {
            1 => ([picture("sum", SUM, 1, read), picture("weights", WEIGHTS, 1, read)], None),
            n => (
                [picture("sum samples", SUM, n, drawn), picture("weights samples", WEIGHTS, n, drawn)],
                Some([picture("sum", SUM, 1, read), picture("weights", WEIGHTS, 1, read)]),
            ),
        };
        let [sum, weights] = averaged.as_ref().unwrap_or(&drawn);
        let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("through"),
            layout: &self.layout,
            entries: &[view(0, sum), view(1, weights)],
        });
        Layers { drawn, averaged, group }
    }

    /// The pass the faces seen through are drawn in, into `layers`, tested
    /// against `depth`, the solid faces' depth, which it keeps for the
    /// passes after.
    pub fn pass<'e>(
        &self,
        encoder: &'e mut wgpu::CommandEncoder,
        layers: &Layers,
        depth: &wgpu::TextureView,
    ) -> wgpu::RenderPass<'e> {
        // Nothing yet: no colour and no weight, and all of what is behind
        // showing.
        let clears = [wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, wgpu::Color::TRANSPARENT];
        let attachment = |i: usize| {
            Some(wgpu::RenderPassColorAttachment {
                view: &layers.drawn[i],
                depth_slice: None,
                resolve_target: layers.averaged.as_ref().map(|averaged| &averaged[i]),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clears[i]),
                    store: match layers.averaged {
                        Some(_) => wgpu::StoreOp::Discard,
                        None => wgpu::StoreOp::Store,
                    },
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("see through"),
            color_attachments: &[attachment(0), attachment(1)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.faces);
        pass
    }

    /// Lays `layers` over the pass's picture, `size` pixels, within `rect`
    /// (x, y, width and height) only: a pixel outside it has no face seen
    /// through, and each pixel costs a software renderer time.
    pub fn over(&self, pass: &mut wgpu::RenderPass, layers: &Layers, [x, y, w, h]: [u32; 4], size: (u32, u32)) {
        if w == 0 || h == 0 {
            return;
        }
        pass.set_pipeline(&self.over);
        pass.set_bind_group(0, &layers.group, &[]);
        pass.set_scissor_rect(x, y, w, h);
        pass.draw(0..3, 0..1);
        pass.set_scissor_rect(0, 0, size.0, size.1);
    }
}
