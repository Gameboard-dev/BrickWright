//! What the renderer makes once and keeps: the pipelines, the layouts
//! of what they are given, and the shadow map. Every pipeline is made by
//! one function, [`pipeline`], from a [`Recipe`] of what sets it apart.

use crate::Gpu;

pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The shadow map's side, in texels. On a scene 1,300 microbricks across
/// (a landscape 1000 by 800, corner to corner) a texel is a third of a
/// microbrick, so a shadow's edge is not visibly stepped.
const SHADOW_SIZE: u32 = 4096;
/// The bytes of one mark (see [`crate::Mark`]).
const MARK_BYTES: u64 = 48;

/// Where each field of a uniform the shaders read starts, counted in
/// numbers (f32) from its start: the renderer writes the uniforms number
/// by number, and these say where. Each field is a `vec4<f32>` (4 numbers)
/// or a `mat4x4<f32>` (16), so no field has padding before it. A test
/// reads the shaders' structs and checks these against them.
pub(crate) mod at {
    /// The frame's globals: `Globals` in `shaders/common.wgsl`.
    pub mod globals {
        pub const VIEW_PROJ: usize = 0;
        pub const SUN_PROJ: usize = 16;
        pub const TO_SUN: usize = 32;
        pub const FROM_CLIP: usize = 36;
        pub const EYE: usize = 52;
        pub const GRID: usize = 56;
        pub const LOOK: usize = 60;
        pub const SKY: usize = 64;
        /// How many numbers they are.
        pub const ALL: usize = 68;
    }

    /// One tile's: `Tile` in `shaders/brick.wgsl`.
    pub mod tile {
        pub const MODEL: usize = 0;
        pub const GLOW: usize = 16;
        pub const ORIGIN: usize = 20;
        pub const PLANES: usize = 24;
        pub const SHADE_LOW: usize = 28;
        pub const SHADE_HIGH: usize = 32;
        pub const ROWS: usize = 36;
        /// How many numbers they are.
        pub const ALL: usize = 40;
    }
}

/// The bytes of one tile's uniform (see [`at::tile`]).
pub(crate) const TILE_BYTES: u64 = 4 * at::tile::ALL as u64;

pub(crate) struct Pipelines {
    /// The format of the pictures drawn.
    pub format: wgpu::TextureFormat,
    /// How many samples a pixel has, as [`crate::Graphics::samples`] says.
    pub samples: u32,
    /// Draws the picture: faces lit by the sun and the sky.
    pub lit: wgpu::RenderPipeline,
    /// Draws the faces seen through over the picture: those turned away
    /// from the camera, then those turned towards it.
    pub see_through: [wgpu::RenderPipeline; 2],
    /// Draws the shadow map: the same faces from the sun, depth only.
    pub shadow: wgpu::RenderPipeline,
    /// The camera's and the sun's matrices, written every frame.
    pub globals: wgpu::Buffer,
    pub globals_group: wgpu::BindGroup,
    /// The layout of one tile's matrix, picked by offset from a shared buffer.
    pub tile_layout: wgpu::BindGroupLayout,
    pub shadow_view: wgpu::TextureView,
    /// What the lit faces and the ground read in group 2 beside the frame's
    /// globals and their tile: the shadow map, and in the place of the
    /// ambient occlusion and its depth one texel each, which a frame
    /// without occlusion and the faces seen through are given (see
    /// [`Pipelines::lighting_group`] for a frame with it).
    pub shadow_group: wgpu::BindGroup,
    /// What the shadow map is made with again (see
    /// [`Pipelines::make_shadow_map`]), and its side as made.
    shadow_layout: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    shadow_made: u32,
    /// The one texel of occlusion and of its depth in `shadow_group`.
    no_occlusion: [wgpu::TextureView; 2],
    /// Ambient occlusion's pipelines, where it is drawn.
    pub occlusion: Option<crate::occlusion::Occlusion>,
    /// Draw the ground plane: from above, and from beneath, where it is
    /// seen through and writes no depth.
    pub ground: [wgpu::RenderPipeline; 2],
    /// Draws the marks: lines and dots over the scene (see
    /// `shaders/marks.wgsl`).
    pub marks: wgpu::RenderPipeline,
    /// Copies one picture into another: the picture back after the passes
    /// that read it, and a smaller scene stretched over the picture.
    pub post: crate::post::Post,
    /// What metal faces mirror of the picture.
    pub ssr: crate::ssr::Ssr,
}

/// The bytes of the frame's globals (see [`at::globals`]).
const GLOBALS_BYTES: u64 = 4 * at::globals::ALL as u64;

/// Shader files joined into one when the program is built, after the file
/// of what the scene's shaders share: WGSL has no way for one file to name
/// another, and WGSL finds a function wherever in the module it is.
macro_rules! joined {
    ($($file:literal),+) => {
        concat!(include_str!("shaders/common.wgsl") $(, "\n", include_str!($file))+)
    };
}

/// The bricks' shader: each material's look, and the faces that use them.
pub(crate) const BRICK: &str = joined!("shaders/materials.wgsl", "shaders/brick.wgsl");
/// The same with the screen-space reflections (see `ssr.rs`), reading the
/// picture's depth drawn with one sample a pixel, or with several.
const REFLECTIONS_ONE: &str = joined!(
    "shaders/materials.wgsl",
    "shaders/brick.wgsl",
    "shaders/depth_one.wgsl",
    "shaders/ssr.wgsl"
);
const REFLECTIONS_SAMPLES: &str = joined!(
    "shaders/materials.wgsl",
    "shaders/brick.wgsl",
    "shaders/depth_samples.wgsl",
    "shaders/ssr.wgsl"
);
const GROUND: &str = joined!("shaders/screen.wgsl", "shaders/ground.wgsl");
const MARKS: &str = joined!("shaders/marks.wgsl");

/// What the faces' pipelines are given: one instance a face, four u32
/// that `shaders/brick.wgsl` reads its corners from (see `tiles.rs`).
pub(crate) const FACES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 16,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
};

/// What sets one pipeline apart from the others; [`pipeline`] makes it.
#[derive(Clone)]
pub(crate) struct Recipe<'a> {
    pub label: &'a str,
    pub module: &'a wgpu::ShaderModule,
    /// The layouts of what it reads, by group: `None` for a group it reads
    /// nothing from.
    pub groups: &'a [Option<&'a wgpu::BindGroupLayout>],
    pub vertex: &'a str,
    /// What one instance is, for what is drawn as instances of four
    /// corners in a strip: faces and marks. `None` draws one triangle over
    /// the picture, with no instances.
    pub instances: Option<wgpu::VertexBufferLayout<'a>>,
    /// The side of a face left out: the back, or with the faces seen
    /// through, either.
    pub cull: Option<wgpu::Face>,
    /// The fragment entry point and what it draws into; none for depth
    /// alone, as the shadow map is drawn.
    pub fragment: Option<(&'a str, wgpu::ColorTargetState)>,
    /// The fragment stage's override constants.
    pub constants: &'a [(&'a str, f64)],
    pub depth: Option<wgpu::DepthStencilState>,
    pub samples: u32,
}

/// The pipeline a recipe says.
pub(crate) fn pipeline(device: &wgpu::Device, recipe: Recipe) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(recipe.label),
        bind_group_layouts: recipe.groups,
        immediate_size: 0,
    });
    let instances = [recipe.instances.clone()];
    let strip = recipe.instances.is_some();
    let buffers = if strip { &instances[..] } else { &[] };
    let targets = recipe.fragment.as_ref().map(|(_, target)| [Some(target.clone())]);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(recipe.label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: recipe.module,
            entry_point: Some(recipe.vertex),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: match strip {
                true => wgpu::PrimitiveTopology::TriangleStrip,
                false => wgpu::PrimitiveTopology::TriangleList,
            },
            cull_mode: recipe.cull,
            ..Default::default()
        },
        depth_stencil: recipe.depth,
        multisample: wgpu::MultisampleState { count: recipe.samples, ..Default::default() },
        fragment: recipe.fragment.as_ref().zip(targets.as_ref()).map(|((entry, _), targets)| {
            wgpu::FragmentState {
                module: recipe.module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: recipe.constants,
                    ..Default::default()
                },
                targets,
            }
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A shader module from WGSL source.
pub(crate) fn module(
    device: &wgpu::Device,
    label: &str,
    source: &'static str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// A bind group layout of `entries`.
pub(crate) fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
}

/// A 2D texture read by the fragment stage, at `binding`.
pub(crate) fn texture_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    multisampled: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        },
        count: None,
    }
}

/// A depth test against `compare`, writing depth or not.
fn depth(compare: wgpu::CompareFunction, writes: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(writes),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

impl Pipelines {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, graphics: crate::Graphics) -> Pipelines {
        let samples = graphics.samples;
        let device = &gpu.device;
        let shader = module(device, "brick", BRICK);
        let uniform = |binding, has_dynamic_offset| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset,
                min_binding_size: None,
            },
            count: None,
        };
        let globals_layout = layout(device, "globals", &[uniform(0, false)]);
        // The faces read their tile's slice, so it is seen by both stages.
        let tile_layout = layout(device, "tile", &[uniform(0, true)]);
        let shadow_layout = layout(
            device,
            "lighting",
            &[
                texture_entry(0, wgpu::TextureSampleType::Depth, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture_entry(2, wgpu::TextureSampleType::Float { filterable: false }, false),
                texture_entry(3, wgpu::TextureSampleType::Depth, false),
            ],
        );
        let scene = [Some(&globals_layout), Some(&tile_layout), Some(&shadow_layout)];

        // What is drawn over the picture and seen through in part: its
        // colour is mixed with what is there by how opaque it is. Ordinary
        // blending, which every card has, so nothing seen through needs a
        // fallback.
        let blended = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        // The overrides that `common.wgsl` reads, for every fragment shader
        // made with that file, fixed here: `shadows`, so that with no
        // shadows the shadow map's read is compiled out of the shader;
        // `soft_shadows`, so that without them the shadow map is read as
        // it was; `sheen`, plastic's sheen, which only a graphics card
        // draws; and `occlusion`, so that without it nothing reads the
        // occlusion.
        let constants = [
            ("shadows", graphics.shadows as u8 as f64),
            ("soft_shadows", graphics.soft_shadows as u8 as f64),
            ("sheen", !gpu.software() as u8 as f64),
            ("occlusion", graphics.occlusion as u8 as f64),
        ];
        // The faces' pipelines draw the same instances with the same strip;
        // they differ in the entry points, the depth test, the sides of a
        // face culled, and the targets.
        let faces = Recipe {
            label: "lit",
            module: &shader,
            groups: &scene,
            vertex: "lit_vertex",
            instances: Some(FACES),
            cull: Some(wgpu::Face::Back),
            fragment: Some(("lit_fragment", format.into())),
            constants: &constants,
            // reversed depth: nearer is greater (see `Camera::view_proj`)
            depth: Some(depth(wgpu::CompareFunction::Greater, true)),
            samples,
        };
        let lit = pipeline(device, faces.clone());
        let shadow = pipeline(
            device,
            Recipe {
                label: "shadow",
                groups: &scene[..2],
                vertex: "shadow_vertex",
                fragment: None,
                depth: Some(wgpu::DepthStencilState {
                    // Pushes the map's depths back in proportion to a
                    // face's slope to the sun, so a lit face does not
                    // shadow itself in stripes.
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
                    ..depth(wgpu::CompareFunction::Less, true)
                }),
                samples: 1,
                ..faces.clone()
            },
        );

        // The ground: one triangle over the screen, with no instances and
        // no tile. It is tested against the bricks' depths and writes its
        // own, but from beneath, where it is seen through, none. It reads no
        // tile, but its layout has the bricks' groups all the same. wgpu
        // does not bind a group again for a pipeline of another layout that
        // expects the group already bound at that number; but its DirectX 12
        // backend places each group after those before it, so with no group
        // 1 the ground looked for its shadow map where the bricks keep their
        // tile buffer, and drawn after a brick it read that buffer as its
        // shadow map (see `docs/renderer.md`).
        let ground_shader = module(device, "ground", GROUND);
        let ground = [true, false].map(|writes| {
            pipeline(
                device,
                Recipe {
                    label: "ground",
                    module: &ground_shader,
                    groups: &scene,
                    vertex: "ground_vertex",
                    instances: None,
                    cull: None,
                    fragment: Some(("ground_fragment", blended.clone())),
                    depth: Some(depth(wgpu::CompareFunction::Greater, writes)),
                    ..faces.clone()
                },
            )
        });

        // Faces seen through, drawn after every solid face: tested against
        // the solid faces' depth, so what is in front hides them, and
        // writing none, so that they hide nothing behind them. One
        // pipeline draws the faces turned away from the camera (their
        // fronts culled), the other those turned towards it (see
        // `Renderer::draw_seen_through` for the order).
        let see_through = [wgpu::Face::Front, wgpu::Face::Back].map(|culled| {
            pipeline(
                device,
                Recipe {
                    label: "see through",
                    cull: Some(culled),
                    fragment: Some(("see_through_fragment", blended.clone())),
                    depth: Some(depth(wgpu::CompareFunction::Greater, false)),
                    ..faces.clone()
                },
            )
        });
        // The marks: lines and dots over the scene, tested against the
        // bricks' depths and writing none of their own, so that one mark
        // never hides another.
        let marks_shader = module(device, "marks", MARKS);
        let marks = pipeline(
            device,
            Recipe {
                label: "marks",
                module: &marks_shader,
                groups: &scene[..1],
                vertex: "mark_vertex",
                instances: Some(wgpu::VertexBufferLayout {
                    array_stride: MARK_BYTES,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4
                    ],
                }),
                cull: None,
                fragment: Some(("mark_fragment", blended)),
                depth: Some(depth(wgpu::CompareFunction::Greater, false)),
                ..faces.clone()
            },
        );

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
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow map"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        // In the occlusion's place where there is none: one texel each.
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let texel =
            |label, format| crate::gpu::picture(device, label, (1, 1), format, 1, usage, &[]);
        let no_occlusion = [
            texel("no occlusion", crate::occlusion::OCCLUSION),
            texel("no occlusion depth", DEPTH),
        ];
        let side = Pipelines::shadow_side(graphics);
        let (shadow_view, shadow_group) =
            shadow_map(device, &shadow_layout, &shadow_sampler, side, &no_occlusion);
        let occlusion = graphics.occlusion.then(|| {
            crate::occlusion::Occlusion::new(
                device,
                faces.clone(),
                &ground_shader,
                &globals_layout,
                &tile_layout,
            )
        });
        let reflections = if samples > 1 { REFLECTIONS_SAMPLES } else { REFLECTIONS_ONE };
        let ssr = crate::ssr::Ssr::new(
            device,
            Recipe { module: &module(device, "reflections", reflections), ..faces },
            gpu.software(),
        );
        Pipelines {
            format,
            samples,
            lit,
            see_through,
            shadow,
            ground,
            marks,
            globals,
            globals_group,
            tile_layout,
            shadow_view,
            shadow_group,
            shadow_layout,
            shadow_sampler,
            shadow_made: side,
            no_occlusion,
            occlusion,
            post: crate::post::Post::new(device, format, samples, graphics.shrink),
            ssr,
        }
    }

    /// The shadow map's side, in texels, for `graphics`. Without shadows
    /// the map is never drawn or read, but its group must still be bound:
    /// one texel, where the map would take 64 MiB.
    pub fn shadow_side(graphics: crate::Graphics) -> u32 {
        if graphics.shadows {
            SHADOW_SIZE
        } else {
            1
        }
    }

    /// Makes the shadow map `side` texels square, unless it is already: one
    /// texel lets the full map go while the window rests (see
    /// `Renderer::rest`), and the full side makes it again.
    pub fn make_shadow_map(&mut self, device: &wgpu::Device, side: u32) {
        if side != self.shadow_made {
            (self.shadow_view, self.shadow_group) = shadow_map(
                device,
                &self.shadow_layout,
                &self.shadow_sampler,
                side,
                &self.no_occlusion,
            );
            self.shadow_made = side;
        }
    }

    /// What the lit faces and the ground read in group 2 when the scene
    /// has ambient occlusion: the shadow map, and `maps`' occlusion. Made
    /// again with the maps, which are let go whenever the shadow map is
    /// made again (see `Renderer::rest` and `Renderer::set_graphics`).
    pub fn lighting_group(
        &self,
        device: &wgpu::Device,
        maps: &crate::occlusion::Maps,
    ) -> wgpu::BindGroup {
        let views = [&self.shadow_view, &maps.occlusion, &maps.depth];
        lighting_group(device, &self.shadow_layout, views, &self.shadow_sampler)
    }
}

/// A shadow map `side` texels square and the group that binds it, with
/// `no_occlusion` in the occlusion's place.
fn shadow_map(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    side: u32,
    [open, open_depth]: &[wgpu::TextureView; 2],
) -> (wgpu::TextureView, wgpu::BindGroup) {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let view = crate::gpu::picture(device, "shadow map", (side, side), DEPTH, 1, usage, &[]);
    let group = lighting_group(device, layout, [&view, open, open_depth], sampler);
    (view, group)
}

/// What the lit faces and the ground read in group 2: the shadow map with
/// its sampler, then the occlusion and the depth it was worked out at.
fn lighting_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [shadow, occlusion, depth]: [&wgpu::TextureView; 3],
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view = |binding, view| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lighting"),
        layout,
        entries: &[
            view(0, shadow),
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            view(2, occlusion),
            view(3, depth),
        ],
    })
}
#[cfg(test)]
mod tests {
    /// The shader names each material by the number core gives it.
    #[test]
    fn the_shader_numbers_the_materials_as_core_does() {
        use brickwright_core::brick::*;
        let shader = super::BRICK;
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

    /// Where the renderer writes each field of a uniform is where the
    /// shader's struct has it: the fields of `Globals` and `Tile`, in order,
    /// each a vec4 or a mat4x4 of f32, against the offsets in [`super::at`].
    #[test]
    fn the_uniforms_are_written_where_the_shaders_read_them() {
        use super::at::{globals, tile};
        let fields = |source: &str, name: &str| -> Vec<(String, usize)> {
            let start = source.find(&format!("struct {name} {{")).expect("the struct");
            let body = &source[start..source[start..].find('}').unwrap() + start];
            let mut at = 0;
            let mut out = Vec::new();
            for line in body.lines().skip(1).map(str::trim) {
                let Some((field, kind)) = line.split_once(':') else { continue };
                if field.starts_with("//") {
                    continue;
                }
                out.push((field.trim().to_uppercase(), at));
                at += match kind.trim().trim_end_matches(',') {
                    "mat4x4<f32>" => 16,
                    "vec4<f32>" => 4,
                    other => panic!("{name}.{field} is a {other}: a vec4 or mat4x4 of f32 only"),
                };
            }
            out.push(("ALL".into(), at));
            out
        };
        let named = |pairs: &[(&str, usize)]| -> Vec<(String, usize)> {
            pairs.iter().map(|&(name, at)| (name.to_string(), at)).collect()
        };
        assert_eq!(
            fields(include_str!("shaders/common.wgsl"), "Globals"),
            named(&[
                ("VIEW_PROJ", globals::VIEW_PROJ),
                ("SUN_PROJ", globals::SUN_PROJ),
                ("TO_SUN", globals::TO_SUN),
                ("FROM_CLIP", globals::FROM_CLIP),
                ("EYE", globals::EYE),
                ("GRID", globals::GRID),
                ("LOOK", globals::LOOK),
                ("SKY", globals::SKY),
                ("ALL", globals::ALL),
            ])
        );
        assert_eq!(
            fields(include_str!("shaders/brick.wgsl"), "Tile"),
            named(&[
                ("MODEL", tile::MODEL),
                ("GLOW", tile::GLOW),
                ("ORIGIN", tile::ORIGIN),
                ("PLANES", tile::PLANES),
                ("SHADE_LOW", tile::SHADE_LOW),
                ("SHADE_HIGH", tile::SHADE_HIGH),
                ("ROWS", tile::ROWS),
                ("ALL", tile::ALL),
            ])
        );
    }

    /// The reflections' shader draws the faces of the materials core's
    /// table says reflect.
    #[test]
    fn the_shader_reflects_the_materials_core_says_reflect() {
        let reflecting = brickwright_core::brick::having(|look| look.reflects);
        let line = format!("const REFLECTING = {reflecting}u;");
        assert!(include_str!("shaders/ssr.wgsl").contains(&line), "ssr.wgsl lacks `{line}`");
    }
}
