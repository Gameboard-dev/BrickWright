//! What metal faces mirror of the picture: screen-space reflections (see
//! `shaders/ssr.wgsl`, which says how and where the method is from).
//!
//! Only a frame with a face of a reflecting material in view draws this
//! (see `brickwright_core::brick::Look::reflects`), and only those faces:
//! every other face is dropped at its corners. Such a frame draws its
//! picture into a texture of its own first (see `post.rs`), with its depth
//! kept as a texture too, so nothing is drawn twice to find what a ray
//! meets. Then:
//!
//! 1. The rays are followed at half the picture's size each way, a quarter
//!    of its pixels, into the traced picture.
//!
//! 2. The picture is copied into the target, and the metal faces are drawn
//!    over it at full size, each pixel reading the four traced pixels
//!    nearest it, blended.
//!
//! Neither pass has a depth buffer of its own. Each pixel compares its
//! depth with the picture's, read as a texture: a texture can be read while
//! it is the depth buffer of the pass only where the depth buffer is read
//! only, which OpenGL can't do (wgpu's `READ_ONLY_DEPTH_STENCIL`).
//!
//! On the software renderer each ray takes at most a third as many steps:
//! each pixel there costs the processor time.

use crate::pipelines::{layout, pipeline, texture_entry, Recipe};

/// The format of the traced reflections: one every backend can draw into
/// and filter, the web's and OpenGL's too.
const TRACED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The most steps a ray takes across the picture on a graphics card, and on
/// the processor.
const STEPS: f64 = 48.0;
const SOFTWARE_STEPS: f64 = 16.0;

/// What is made once: the two pipelines and what they read.
pub(crate) struct Ssr {
    trace: wgpu::RenderPipeline,
    pub shade: wgpu::RenderPipeline,
    trace_layout: wgpu::BindGroupLayout,
    shade_layout: wgpu::BindGroupLayout,
}

/// What is drawn into and read, made with the picture and its depth.
pub(crate) struct Traced {
    view: wgpu::TextureView,
    trace_group: wgpu::BindGroup,
    pub shade_group: wgpu::BindGroup,
}

impl Ssr {
    /// The pipelines, made as `faces` makes the bricks' lit faces, from
    /// its shader, which must be the bricks' shader with `ssr.wgsl` and the
    /// depth file for its sample count; and from its target, its samples
    /// and the layouts of what it reads, which these read too.
    pub fn new(device: &wgpu::Device, faces: Recipe, software: bool) -> Ssr {
        let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
        let depth = texture_entry(1, wgpu::TextureSampleType::Depth, faces.samples > 1);
        let trace_layout =
            layout(device, "reflections trace", &[texture_entry(0, unfiltered, false), depth]);
        let shade_layout =
            layout(device, "reflections shade", &[depth, texture_entry(2, unfiltered, false)]);
        // The faces' own constants (whether shadows are read), and the
        // steps a ray takes.
        let steps = if software { SOFTWARE_STEPS } else { STEPS };
        let constants: Vec<_> = faces.constants.iter().copied().chain([("steps", steps)]).collect();
        let target = faces.fragment.clone().expect("the faces are drawn in colour").1;
        let groups = |own| [faces.groups[0], faces.groups[1], faces.groups[2], Some(own)];
        let (trace_groups, shade_groups) = (groups(&trace_layout), groups(&shade_layout));
        // Neither pass has a depth buffer: each pixel tests its own depth
        // against the picture's (see the top of this file).
        let reflecting =
            Recipe { vertex: "reflecting_vertex", constants: &constants, depth: None, ..faces };
        let trace = pipeline(
            device,
            Recipe {
                label: "reflections trace",
                groups: &trace_groups,
                fragment: Some(("trace_fragment", TRACED_FORMAT.into())),
                samples: 1,
                ..reflecting.clone()
            },
        );
        let shade = pipeline(
            device,
            Recipe {
                label: "reflections shade",
                groups: &shade_groups,
                fragment: Some(("metal_fragment", target)),
                ..reflecting
            },
        );
        Ssr { trace, shade, trace_layout, shade_layout }
    }

    /// What reflections are traced into, for a picture of `size` pixels in
    /// `picture`, with its depth in `depth`.
    pub fn traced(
        &self,
        device: &wgpu::Device,
        picture: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: (u32, u32),
    ) -> Traced {
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = crate::gpu::picture(device, "reflections", half, TRACED_FORMAT, 1, usage, &[]);
        let bind = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = |label, layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let depth = || bind(1, wgpu::BindingResource::TextureView(depth));
        let trace_group = group(
            "reflections trace",
            &self.trace_layout,
            &[bind(0, wgpu::BindingResource::TextureView(picture)), depth()],
        );
        let shade_group = group(
            "reflections shade",
            &self.shade_layout,
            &[depth(), bind(2, wgpu::BindingResource::TextureView(&view))],
        );
        Traced { view, trace_group, shade_group }
    }

    /// Begins the pass that traces the reflections into `traced`, ready for
    /// the reflecting faces to be drawn into it.
    pub fn trace_pass<'a>(
        &'a self,
        encoder: &'a mut wgpu::CommandEncoder,
        traced: &'a Traced,
        shadow: &'a wgpu::BindGroup,
    ) -> wgpu::RenderPass<'a> {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reflections trace"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &traced.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.trace);
        pass.set_bind_group(2, shadow, &[]);
        pass.set_bind_group(3, &traced.trace_group, &[]);
        pass
    }
}
