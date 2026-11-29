//! Ambient occlusion: the light from round the build darkened where
//! surfaces meet, in corners and under overhangs (see
//! `shaders/occlusion.wgsl`, which says how and where the method is from).
//!
//! It is worked out before the picture, so the picture's pass can darken
//! the light from round the build alone, and leave the sun's light and a
//! glowing brick's as they are. Darkening the finished picture afterwards
//! would darken those too, or need the two kinds of light kept apart in
//! two pictures. Three passes, at half the scene's size each way, a
//! quarter of its pixels:
//!
//! 1. The solid faces and the ground are drawn with their normals and their
//!    depth only. The picture's own depth is drawn later and at full size,
//!    with its samples, so this costs a second pass over the faces'
//!    corners, and a quarter of the pixels.
//!
//! 2. The occlusion is worked out from that depth and those normals.
//!
//! 3. Each pixel is averaged with its neighbours on the same surface.
//!
//! The picture's pass then reads it (`open_at` in `shaders/common.wgsl`),
//! blending the four texels round each pixel that are on the same surface.
//! Faces seen through are not in it, and do not read it.

use crate::pipelines::{layout, module, pipeline, texture_entry, Recipe, DEPTH, FACES};

/// The format of the faces' normals: half floats, which hold 0 and 1
/// exactly. In eight bits a level normal leaned by a 256th, and a level
/// floor came out shaded by a level of 255 everywhere.
const NORMALS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The format of the occlusion: one channel, 256 levels, which every
/// backend can draw into.
pub(crate) const OCCLUSION: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The occlusion's shader: what the scene's shaders share, one triangle
/// over the picture, and the method.
const SHADER: &str = concat!(
    include_str!("shaders/common.wgsl"),
    "\n",
    include_str!("shaders/screen.wgsl"),
    "\n",
    include_str!("shaders/occlusion.wgsl")
);

/// What is made once: the four pipelines and what two of them read.
pub(crate) struct Occlusion {
    faces: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    gtao: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    gtao_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
}

/// What is drawn into and read, made with the picture's size.
pub(crate) struct Maps {
    /// The depth it was worked out at, which the picture's pass reads too.
    pub depth: wgpu::TextureView,
    normals: wgpu::TextureView,
    unblurred: wgpu::TextureView,
    /// The occlusion as the picture's pass reads it.
    pub occlusion: wgpu::TextureView,
    gtao_group: wgpu::BindGroup,
    blur_group: wgpu::BindGroup,
}

impl Occlusion {
    /// The pipelines: the faces' as `faces` draws them, from the bricks'
    /// shader, and the ground's from `ground`, its shader; `globals` and
    /// `tile` are the layouts of what the faces' passes read.
    pub fn new(
        device: &wgpu::Device,
        faces: Recipe,
        ground: &wgpu::ShaderModule,
        globals: &wgpu::BindGroupLayout,
        tile: &wgpu::BindGroupLayout,
    ) -> Occlusion {
        let into_normals = Some(NORMALS.into());
        let depth = wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            // reversed depth: nearer is greater (see `Camera::view_proj`)
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let drawn = Recipe {
            label: "occlusion faces",
            groups: &[Some(globals), Some(tile)],
            vertex: "lit_vertex",
            instances: Some(FACES),
            fragment: Some(("normal_fragment", into_normals.clone().expect("a target"))),
            constants: &[],
            depth: Some(depth),
            samples: 1,
            ..faces
        };
        let faces_pipeline = pipeline(device, drawn.clone());
        let ground_pipeline = pipeline(
            device,
            Recipe {
                label: "occlusion ground",
                module: ground,
                groups: &[Some(globals)],
                vertex: "ground_vertex",
                instances: None,
                cull: None,
                fragment: Some(("ground_normal_fragment", NORMALS.into())),
                ..drawn
            },
        );
        let shader = module(device, "occlusion", SHADER);
        let unfiltered = wgpu::TextureSampleType::Float { filterable: false };
        let depth_entry = texture_entry(0, wgpu::TextureSampleType::Depth, false);
        let gtao_layout =
            layout(device, "occlusion gtao", &[depth_entry, texture_entry(1, unfiltered, false)]);
        let blur_layout =
            layout(device, "occlusion blur", &[depth_entry, texture_entry(2, unfiltered, false)]);
        let over = |label, layout, entry| {
            pipeline(
                device,
                Recipe {
                    label,
                    module: &shader,
                    groups: &[Some(globals), Some(layout)],
                    vertex: "occlusion_vertex",
                    instances: None,
                    cull: None,
                    fragment: Some((entry, OCCLUSION.into())),
                    constants: &[],
                    depth: None,
                    samples: 1,
                },
            )
        };
        let gtao = over("occlusion gtao", &gtao_layout, "gtao_fragment");
        let blur = over("occlusion blur", &blur_layout, "blur_fragment");
        Occlusion {
            faces: faces_pipeline,
            ground: ground_pipeline,
            gtao,
            blur,
            gtao_layout,
            blur_layout,
        }
    }

    /// What it draws into and reads, for a scene of `size` pixels: half
    /// that each way, rounded up.
    pub fn maps(&self, device: &wgpu::Device, size: (u32, u32)) -> Maps {
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = |label, format| crate::gpu::picture(device, label, half, format, 1, usage, &[]);
        let depth = view("occlusion depth", DEPTH);
        let normals = view("occlusion normals", NORMALS);
        let unblurred = view("occlusion unblurred", OCCLUSION);
        let occlusion = view("occlusion", OCCLUSION);
        let bind = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = |label, layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let gtao_group =
            group("occlusion gtao", &self.gtao_layout, &[bind(0, &depth), bind(1, &normals)]);
        let blur_group =
            group("occlusion blur", &self.blur_layout, &[bind(0, &depth), bind(2, &unblurred)]);
        Maps { depth, normals, unblurred, occlusion, gtao_group, blur_group }
    }

    /// Begins the pass that draws the normals and depth, ready for the
    /// solid faces to be drawn into it with [`Occlusion::faces`]'s
    /// pipeline, which it sets.
    pub fn depth_pass<'a>(
        &'a self,
        encoder: &'a mut wgpu::CommandEncoder,
        maps: &'a Maps,
    ) -> wgpu::RenderPass<'a> {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("occlusion depth"),
            color_attachments: &[Some(target(&maps.normals))],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &maps.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.faces);
        pass
    }

    /// Draws the ground into the pass [`Occlusion::depth_pass`] began,
    /// after the faces, whose globals are bound.
    pub fn ground(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.ground);
        pass.draw(0..3, 0..1);
    }

    /// Works the occlusion out from the depth and normals drawn, and blurs
    /// it, with the frame's globals in `globals`.
    pub fn work_out(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        maps: &Maps,
        globals: &wgpu::BindGroup,
    ) {
        let steps = [
            ("occlusion gtao", &self.gtao, &maps.gtao_group, &maps.unblurred),
            ("occlusion blur", &self.blur, &maps.blur_group, &maps.occlusion),
        ];
        for (label, pipeline, group, into) in steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(target(into))],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, globals, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// A picture drawn whole, cleared to white first: open everywhere.
fn target(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
            store: wgpu::StoreOp::Store,
        },
    }
}
