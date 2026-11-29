//! What the renderer makes once and keeps: the two pipelines, the layouts
//! of what they are given, and the shadow map.

use crate::Gpu;

pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The shadow map's side, in texels. On a scene 1,300 microbricks across
/// (a landscape 1000 by 800, corner to corner) a texel is a third of a
/// microbrick, so a shadow's edge is not visibly stepped.
const SHADOW_SIZE: u32 = 4096;
/// The bytes of one mark (see [`crate::Mark`]).
const MARK_BYTES: u64 = 48;

/// The bytes of one tile's matrix, then its glow, its low corner, and the
/// slice its set is shown with (see `shaders/brick.wgsl`'s `Tile`).
pub(crate) const TILE_BYTES: u64 = 160;

pub(crate) struct Pipelines {
    /// The format of the pictures drawn.
    pub format: wgpu::TextureFormat,
    /// How many samples a pixel has: [`SAMPLES`], or one.
    pub samples: u32,
    /// Stretches a scene drawn `shrink` times smaller than the picture
    /// over it (see `shaders/upscale.wgsl`), and the layout of the scene it
    /// is given.
    pub upscale: wgpu::RenderPipeline,
    pub upscale_layout: wgpu::BindGroupLayout,
    /// Draws the picture: faces lit by the sun and the sky.
    pub lit: wgpu::RenderPipeline,
    /// Draws the faces seen through over the picture: those turned away
    /// from the camera, then those turned towards it.
    pub glass: [wgpu::RenderPipeline; 2],
    /// Draws the shadow map: the same faces from the sun, depth only.
    pub shadow: wgpu::RenderPipeline,
    /// The camera's and the sun's matrices, written every frame.
    pub globals: wgpu::Buffer,
    pub globals_group: wgpu::BindGroup,
    /// The layout of one tile's matrix, picked by offset from a shared buffer.
    pub tile_layout: wgpu::BindGroupLayout,
    pub shadow_view: wgpu::TextureView,
    pub shadow_group: wgpu::BindGroup,
    /// Draw the ground plane: from above, and from beneath, where it is
    /// seen through and writes no depth.
    pub ground: [wgpu::RenderPipeline; 2],
    /// Draws the marks: lines and dots over the scene (see
    /// `shaders/marks.wgsl`).
    pub marks: wgpu::RenderPipeline,
}

/// How many numbers the frame's globals are (see `Globals` in
/// `shaders/common.wgsl`), and their size on the card.
pub const GLOBALS: usize = 60;
const GLOBALS_BYTES: u64 = 4 * GLOBALS as u64;

impl Pipelines {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, graphics: crate::Graphics) -> Pipelines {
        let samples = graphics.samples;
        let device = &gpu.device;
        // Each shader is its own file, with the file of what they share put
        // before it: WGSL has no way for one file to name another.
        let module = |label, source: &str| {
            let whole = concat!(include_str!("shaders/common.wgsl"), "\n").to_string() + source;
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(whole.into()),
            })
        };
        // The bricks' shader is followed by the looks of the materials it
        // draws, which use its pieces.
        let bricks = concat!(
            include_str!("shaders/brick.wgsl"),
            "\n",
            include_str!("shaders/materials.wgsl")
        );
        let shader = module("brick", bricks);
        let ground_shader = module("ground", include_str!("shaders/ground.wgsl"));
        let uniform = |binding, visibility, has_dynamic_offset| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let globals_layout = layout("globals", &[uniform(0, both, false)]);
        // The faces read their tile's slice, so it is seen by both stages.
        let tile_layout = layout("tile", &[uniform(0, both, true)]);
        let shadow_layout = layout(
            "shadow map",
            &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        );

        // The faces' pipelines draw the same instances with the same strip;
        // they differ in the entry points, the depth test, the sides of a
        // face culled, and the targets.
        let pipeline = |label,
                        groups: &[Option<&wgpu::BindGroupLayout>],
                        vertex,
                        fragment: Option<wgpu::FragmentState>,
                        (depth_compare, depth_writes),
                        cull_mode,
                        bias,
                        samples| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 16,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull_mode: Some(cull_mode),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(depth_writes),
                    depth_compare: Some(depth_compare),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment,
                multiview_mask: None,
                cache: None,
            })
        };
        let lit = pipeline(
            "lit",
            &[Some(&globals_layout), Some(&tile_layout), Some(&shadow_layout)],
            "lit_vertex",
            Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("lit_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            // reversed depth: nearer is greater (see `Camera::view_proj`)
            (wgpu::CompareFunction::Greater, true),
            wgpu::Face::Back,
            Default::default(),
            samples,
        );
        let shadow = pipeline(
            "shadow",
            &[Some(&globals_layout), Some(&tile_layout)],
            "shadow_vertex",
            None,
            (wgpu::CompareFunction::Less, true),
            wgpu::Face::Back,
            // Pushes the map's depths back in proportion to a face's slope
            // to the sun, so a lit face does not shadow itself in stripes.
            wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            1,
        );

        // What is drawn over the picture and seen through in part: its
        // colour is mixed with what is there by how opaque it is. Ordinary
        // blending, which every card has, so nothing seen through needs a
        // fallback.
        let blended = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        // Faces seen through, drawn after every solid face: tested against
        // the solid faces' depth, so what is in front hides them, and
        // writing none, so that they hide nothing behind them. One
        // pipeline draws the faces turned away from the camera (their
        // fronts culled), the other those turned towards it (see
        // `Renderer::draw` for the order).
        let glass = [wgpu::Face::Front, wgpu::Face::Back].map(|culled| {
            pipeline(
                "glass",
                &[Some(&globals_layout), Some(&tile_layout), Some(&shadow_layout)],
                "lit_vertex",
                Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("glass_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(blended.clone())],
                }),
                (wgpu::CompareFunction::Greater, false),
                culled,
                Default::default(),
                samples,
            )
        });

        // The ground: one triangle over the screen, with no instances and
        // no tile. It is tested against the bricks' depths and writes its
        // own.
        let ground_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[Some(&globals_layout), None, Some(&shadow_layout)],
            immediate_size: 0,
        });
        let ground = [true, false].map(|writes| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ground"),
                layout: Some(&ground_layout),
                vertex: wgpu::VertexState {
                    module: &ground_shader,
                    entry_point: Some("ground_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(writes),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &ground_shader,
                    entry_point: Some("ground_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(blended.clone())],
                }),
                multiview_mask: None,
                cache: None,
            })
        });

        // The marks: lines and dots over the scene, tested against the
        // bricks' depths and writing none of their own, so that one mark
        // never hides another.
        let marks_shader = module("marks", include_str!("shaders/marks.wgsl"));
        let marks_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("marks"),
            bind_group_layouts: &[Some(&globals_layout)],
            immediate_size: 0,
        });
        let marks = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: Some(&marks_layout),
            vertex: wgpu::VertexState {
                module: &marks_shader,
                entry_point: Some("mark_vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: MARK_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &marks_shader,
                entry_point: Some("mark_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(blended)],
            }),
            multiview_mask: None,
            cache: None,
        });

        // The upscale: the smaller scene, read pixel by pixel, and one
        // triangle over the picture. Its shader is made alone: it has no
        // use for the scene's globals, whose bindings its own would meet.
        let upscale_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("upscale"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/upscale.wgsl").into()),
        });
        let upscale_layout = layout(
            "upscale",
            &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        );
        let upscale_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("upscale"),
                bind_group_layouts: &[Some(&upscale_layout)],
                immediate_size: 0,
            });
        let upscale = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("upscale"),
            layout: Some(&upscale_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &upscale_shader,
                entry_point: Some("upscale_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &upscale_shader,
                entry_point: Some("upscale_fragment"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("shrink", graphics.shrink as f64)],
                    ..Default::default()
                },
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: GLOBALS_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map"),
                size: wgpu::Extent3d {
                    width: SHADOW_SIZE,
                    height: SHADOW_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow map"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow map"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Pipelines {
            format,
            samples,
            upscale,
            upscale_layout,
            lit,
            glass,
            shadow,
            ground,
            marks,
            globals,
            globals_group,
            tile_layout,
            shadow_view,
            shadow_group,
        }
    }
}

#[cfg(test)]
mod tests {
    /// The shader names each material by the number core gives it.
    #[test]
    fn the_shader_numbers_the_materials_as_core_does() {
        use brickwright_core::brick::*;
        let shader = include_str!("shaders/brick.wgsl");
        let named = [
            ("PLASTIC", PLASTIC),
            ("GLASS", GLASS),
            ("TRANSLUCENT_PLASTIC", TRANSLUCENT_PLASTIC),
            ("GLOW", GLOW),
            ("METALLIC", METALLIC),
            ("HOLOGRAM", HOLOGRAM),
        ];
        assert_eq!(named.len(), MATERIALS);
        for (name, number) in named {
            let line = format!("const MATERIAL_{name} = {number}u;");
            assert!(shader.contains(&line), "brick.wgsl lacks `{line}`");
        }
    }
}
