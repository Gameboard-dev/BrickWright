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

/// The layouts the bricks' pipelines read, which these share.
pub(crate) struct Shared<'a> {
    pub globals: &'a wgpu::BindGroupLayout,
    pub tile: &'a wgpu::BindGroupLayout,
    pub shadow: &'a wgpu::BindGroupLayout,
    /// Whether bricks cast shadows: the `shadows` override of
    /// `common.wgsl`, as the bricks' pipelines have it.
    pub shadows: bool,
}

impl Ssr {
    /// The pipelines for pictures of `format` with `samples` samples a
    /// pixel, from `source`: the bricks' shader with `ssr.wgsl` and the
    /// depth file for that many samples.
    pub fn new(
        device: &wgpu::Device,
        source: &'static str,
        format: wgpu::TextureFormat,
        samples: u32,
        software: bool,
        shared: Shared,
    ) -> Ssr {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("reflections"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let depth = entry(1, texture(wgpu::TextureSampleType::Depth, samples > 1));
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
        let trace_layout =
            layout("reflections trace", &[entry(0, texture(unfiltered, false)), depth]);
        let shade_layout =
            layout("reflections shade", &[depth, entry(2, texture(unfiltered, false))]);
        let steps = if software { SOFTWARE_STEPS } else { STEPS };
        let pipeline = |label, group: &wgpu::BindGroupLayout, fragment, target, samples| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[
                    Some(shared.globals),
                    Some(shared.tile),
                    Some(shared.shadow),
                    Some(group),
                ],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("reflecting_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 16,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("steps", steps), ("shadows", shared.shadows as u8 as f64)],
                        ..Default::default()
                    },
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let trace =
            pipeline("reflections trace", &trace_layout, "trace_fragment", TRACED_FORMAT.into(), 1);
        let shade =
            pipeline("reflections shade", &shade_layout, "metal_fragment", format.into(), samples);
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
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("reflections"),
                size: wgpu::Extent3d {
                    width: size.0.div_ceil(2),
                    height: size.1.div_ceil(2),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TRACED_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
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
