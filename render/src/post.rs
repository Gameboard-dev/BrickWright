//! What is drawn from the finished picture of the bricks, and so only after
//! it: the halo round glowing bricks (see `shaders/post.wgsl`).
//!
//! A frame with nothing of the kind in view draws its picture straight into
//! the target and pays for none of this. A frame with a glowing brick in
//! view draws the picture into a texture of its own first, so that it can
//! be read: the halo is gathered from it into a picture a quarter the size
//! each way, blurred there, where it costs a sixteenth as much, and the
//! picture is then copied into the target with the halo over it.

/// The format of the halo's pictures: one every backend can draw into and
/// filter, the web's and OpenGL's too.
const HALO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// How many times smaller each way than the picture the halo is blurred.
const HALO_SHRINK: u32 = 4;

/// What is made once: the pipelines and their layouts.
pub(crate) struct Post {
    /// Gathers the glowing light into the small picture, and blurs it
    /// across and down.
    gather: wgpu::RenderPipeline,
    blur: [wgpu::RenderPipeline; 2],
    /// Copies the picture into the target with the halo over it, or
    /// without one: a frame with no halo reads none, since a filtered read
    /// of a picture costs the software renderer about 120 ms a frame.
    finish: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    read_layout: wgpu::BindGroupLayout,
    finish_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// What is drawn into and read, remade when the picture's size changes.
pub(crate) struct Pictures {
    /// The picture of the bricks, before anything is drawn from it.
    pub picture: wgpu::TextureView,
    /// The halo, gathered into the first and blurred into the second and
    /// back.
    halo: [wgpu::TextureView; 2],
    /// What each step reads: the picture, the first halo, the second.
    reads: [wgpu::BindGroup; 3],
    finish_group: wgpu::BindGroup,
}

impl Post {
    /// The pipelines, for pictures of `format` with `samples` samples a
    /// pixel: the copy into the target is drawn with them, so that what is
    /// drawn over it in the same pass is smoothed.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Post {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let read_layout = layout("post read", &[texture(0), sampler_entry]);
        let finish_layout = layout("post finish", &[texture(0), sampler_entry, texture(2)]);
        let pipeline = |label, group: &wgpu::BindGroupLayout, entry, target, samples, across| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("post_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: across,
                        ..Default::default()
                    },
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let small = |label, entry, across| {
            pipeline(label, &read_layout, entry, HALO_FORMAT.into(), 1, across)
        };
        let gather = small("halo gather", "gather_fragment", &[]);
        let blur = [[("across", 1.0)], [("across", 0.0)]];
        let blur = blur.each_ref().map(|across| small("halo blur", "blur_fragment", across));
        let finish =
            pipeline("post finish", &finish_layout, "finish_fragment", format.into(), samples, &[]);
        let copy =
            pipeline("post copy", &read_layout, "copy_fragment", format.into(), samples, &[]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Post { gather, blur, finish, copy, read_layout, finish_layout, sampler }
    }

    /// What a picture of `size` pixels in `format` is drawn into and read
    /// from.
    pub fn pictures(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> Pictures {
        let view = |label, format, (width, height): (u32, u32)| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let picture = view("picture", format, size);
        let small = (size.0.div_ceil(HALO_SHRINK), size.1.div_ceil(HALO_SHRINK));
        let halo = [view("halo", HALO_FORMAT, small), view("halo", HALO_FORMAT, small)];
        let group = |layout, views: &[&wgpu::TextureView]| {
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ];
            if let Some(halo) = views.get(1) {
                entries.push(wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(halo),
                });
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout,
                entries: &entries,
            })
        };
        let reads = [&picture, &halo[0], &halo[1]].map(|read| group(&self.read_layout, &[read]));
        let finish_group = group(&self.finish_layout, &[&picture, &halo[0]]);
        Pictures { picture, halo, reads, finish_group }
    }

    /// Draws the halo of the glowing faces in `pictures.picture`.
    pub fn halo(&self, encoder: &mut wgpu::CommandEncoder, pictures: &Pictures) {
        let mut step = |label, into: &wgpu::TextureView, pipeline, group| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        let [gather, first, second] = &pictures.reads;
        step("halo gather", &pictures.halo[0], &self.gather, gather);
        step("halo across", &pictures.halo[1], &self.blur[0], first);
        step("halo down", &pictures.halo[0], &self.blur[1], second);
    }

    /// Copies `pictures.picture` into the pass's target, with the halo drawn
    /// by [`Post::halo`] over it, or as it is.
    pub fn finish(&self, pass: &mut wgpu::RenderPass, pictures: &Pictures, halo: bool) {
        match halo {
            true => {
                pass.set_pipeline(&self.finish);
                pass.set_bind_group(0, &pictures.finish_group, &[]);
            }
            false => {
                pass.set_pipeline(&self.copy);
                pass.set_bind_group(0, &pictures.reads[0], &[]);
            }
        }
        pass.draw(0..3, 0..1);
    }
}
