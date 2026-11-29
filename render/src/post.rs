//! The picture of the bricks drawn into a texture of its own, for the
//! passes that are drawn from it afterwards (the reflections, see
//! `ssr.rs`), and copied into the target (see `shaders/post.wgsl`).
//!
//! A frame with nothing of the kind in view draws its picture straight into
//! the target and pays for none of this.

/// What is made once: the copy's pipeline and the layout of what it reads.
pub(crate) struct Post {
    copy: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// The picture, remade when its size changes.
pub(crate) struct Pictures {
    /// The picture of the bricks, before anything is drawn from it.
    pub picture: wgpu::TextureView,
    /// What the copy reads.
    group: wgpu::BindGroup,
}

impl Post {
    /// The pipeline, for pictures of `format` with `samples` samples a
    /// pixel: the copy is drawn with them, so that what is drawn over it in
    /// the same pass is smoothed.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Post {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let copy = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post copy"),
            layout: Some(&pipeline_layout),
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
                entry_point: Some("copy_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Post { copy, layout }
    }

    /// What a picture of `size` pixels in `format` is drawn into and read
    /// from.
    pub fn pictures(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        (width, height): (u32, u32),
    ) -> Pictures {
        let picture = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("picture"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&picture),
            }],
        });
        Pictures { picture, group }
    }

    /// Copies `pictures.picture` into the pass's target as it is.
    pub fn copy(&self, pass: &mut wgpu::RenderPass, pictures: &Pictures) {
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &pictures.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
