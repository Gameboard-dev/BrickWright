//! The renderer: brick sets kept on the card, and the frame drawn from them.
//!
//! A **set** is the bricks of one grid with the matrix that places the grid
//! in the world. Its faces stay on the card as one buffer per tile until the
//! set is given again, so a still scene uploads nothing, and moving or
//! turning a set changes one matrix per tile and no faces.
//!
//! A frame is two passes over the same tiles with the same vertex code: the
//! shadow map from the sun (only when the scene changed), then the picture
//! from the camera. Each pass skips the tiles outside its view and, in every
//! tile, the sides that face away.

use crate::camera::out_of_view;
use crate::pipelines::{Pipelines, DEPTH, GLOBALS, SAMPLES, TILE_BYTES};
use crate::tiles::{tiles, GROUPS};
use crate::{Camera, Gpu, Sun};
use brickwright_core::Brick;
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;
use wgpu::util::DeviceExt;

/// The sky, in linear light.
const SKY: wgpu::Color = wgpu::Color { r: 0.42, g: 0.60, b: 0.85, a: 1.0 };

/// A line or a dot drawn over the scene, a number of pixels wide whatever
/// its distance: a ruler's line, a dot to drag. What of it is behind a
/// brick is not drawn, which the card finds (see `shaders/marks.wgsl`). The numbers are the
/// shader's `Mark`, in its order.
pub type Mark = [f32; 12];

/// A line from `from` to `to` in the world, `width` pixels wide, of a
/// colour as a screen shows it.
pub fn line(from: Vec3, to: Vec3, width: f32, colour: [u8; 3]) -> Mark {
    // The picture is worked out in linear light.
    // https://en.wikipedia.org/wiki/SRGB#Transfer_function_(%22gamma%22)
    let [r, g, b] = colour.map(|c| (c as f32 / 255.0).powf(2.2));
    [from.x, from.y, from.z, width / 2.0, to.x, to.y, to.z, 0.0, r, g, b, 1.0]
}

/// A dot at a point of the world, `width` pixels across, shaded as a ball
/// that is seen through a little.
pub fn ball(at: Vec3, width: f32, colour: [u8; 3], opaque: f32) -> Mark {
    let mut mark = line(at, at, width, colour);
    (mark[7], mark[11]) = (1.0, opaque);
    mark
}

/// What one frame drew, for reports and measurements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub tiles: u32,
    pub draws: u32,
    pub faces: u64,
}

struct Tile {
    faces: wgpu::Buffer,
    starts: [u32; GROUPS + 1],
    /// The tile's low corner and the box round its bricks, on the set's grid.
    origin: Vec3,
    low: Vec3,
    high: Vec3,
}

/// A set as it is being cut: lines where planes cross it, and a box of it
/// darkened. Both are in the set's own frame, the frame its bricks are
/// given in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slice {
    /// Where a plane across each of x, y and z stands, if one does: a
    /// line is drawn round the set's surface there, red across x, green
    /// across y and blue across z, as the axes are coloured.
    pub planes: [Option<f32>; 3],
    /// A box whose part of the set is darkened: what a cut would take.
    pub shade: Option<(Vec3, Vec3)>,
    /// Every place a plane across one axis could be put, drawn as rows of
    /// black lines round the surface.
    pub rows: Option<Rows>,
}

/// The places a plane across `axis` can be put: a side from `low`, `size`
/// long, shared into `parts` equal parts, with a plane at each share
/// between its ends, put on the nearest whole microbrick. At `low` plus
/// `size` times `i` over `parts`, rounded, for `i` from 1 to `parts` less
/// one; the shader works them out the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rows {
    pub axis: usize,
    pub low: f32,
    pub size: f32,
    pub parts: u32,
}

/// Where a plane that is not there is said to stand: far past any set.
const NO_PLANE: f32 = 1.0e9;

struct Set {
    model: Mat4,
    /// How much the set glows white, from 0 to 1.
    glow: f32,
    /// Which of two surfaces in one plane is drawn in front: the set of
    /// the higher layer.
    layer: f32,
    slice: Slice,
    tiles: Vec<Tile>,
}

/// What the picture is drawn into before it is averaged into the target:
/// colour and depth with [`SAMPLES`] samples a pixel, or with one sample
/// depth alone, the colour being drawn into the target itself; remade when
/// the size
/// changes.
struct Targets {
    size: (u32, u32),
    /// The samples, averaged into the target; none with one sample a pixel.
    colour: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

/// The tiles' matrices on the card: one slot per tile, in the order
/// [`Renderer::each_tile`] walks them.
struct Slots {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    capacity: usize,
}

pub struct Renderer {
    fixed: Pipelines,
    /// The distance between two tiles' matrices in [`Slots`]: the card's
    /// alignment for a uniform picked by offset.
    stride: u64,
    slots: Option<Slots>,
    targets: Option<Targets>,
    sets: BTreeMap<u32, Set>,
    pub sun: Sun,
    /// Whether tiles out of view and sides facing away are skipped. Always
    /// on; the tests turn it off to check that skipping changes no pixel.
    pub skip_unseen: bool,
    /// Set when the sets changed: the slots and the shadow map are remade
    /// at the next frame.
    stale: bool,
    /// What is behind everything: the sky's colour, unless another is
    /// given, as amounts of light.
    pub sky: wgpu::Color,
    /// Whether the ground is drawn: the level plane z = 0.
    pub ground: bool,
    /// The size of the cells of the grid drawn on the ground, in
    /// microbricks. Zero draws none.
    pub grid: f32,
    /// The marks of the next frame. Drawing a frame takes them: whoever
    /// wants marks gives them afresh for each.
    pub marks: Vec<Mark>,
}

impl Renderer {
    /// A renderer that draws pictures of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Renderer {
        let smooth = gpu.samples(SAMPLES, format, DEPTH);
        Renderer::with_samples(gpu, format, if smooth { SAMPLES } else { 1 })
    }

    /// A renderer that draws `samples` samples a pixel: [`SAMPLES`] where
    /// the card can, and one where it cannot, with the edges of bricks
    /// unsmoothed.
    pub(crate) fn with_samples(gpu: &Gpu, format: wgpu::TextureFormat, samples: u32) -> Renderer {
        let alignment = gpu.device.limits().min_uniform_buffer_offset_alignment as u64;
        Renderer {
            fixed: Pipelines::new(gpu, format, samples),
            stride: TILE_BYTES.next_multiple_of(alignment),
            slots: None,
            targets: None,
            sets: BTreeMap::new(),
            sun: Sun::default(),
            skip_unseen: true,
            stale: true,
            sky: SKY,
            ground: true,
            grid: 0.0,
            marks: Vec::new(),
        }
    }

    /// Gives the bricks of set `id`, replacing what the set had. `seen` is
    /// each brick's seen sides (`brickwright_core::faces::seen`), and `model`
    /// places the set's grid in the world. Returns how many faces the card
    /// was given.
    pub fn set_bricks(
        &mut self,
        gpu: &Gpu,
        id: u32,
        bricks: &[Brick],
        seen: &[u8],
        model: Mat4,
    ) -> usize {
        let tiles: Vec<Tile> = tiles(bricks, seen)
            .into_iter()
            .map(|tile| Tile {
                faces: gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("tile faces"),
                    contents: bytemuck::cast_slice(&tile.faces),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                starts: tile.starts,
                origin: Vec3::from(tile.origin.map(|v| v as f32)),
                low: Vec3::from(tile.low.map(|v| v as f32)),
                high: Vec3::from(tile.high.map(|v| v as f32)),
            })
            .collect();
        let faces = tiles.iter().map(|tile| tile.starts[GROUPS] as usize).sum();
        // A set given bricks again glows, and is cut, as it was.
        let kept = |set: &Set| (set.glow, set.layer, set.slice);
        let (glow, layer, slice) = self.sets.get(&id).map_or(Default::default(), kept);
        self.sets.insert(id, Set { model, glow, layer, slice, tiles });
        self.stale = true;
        faces
    }

    /// Gives set `id` a layer. Where a face of it lies in one plane with a
    /// face of another set, the set of the higher layer is drawn, and the
    /// two do not flicker. Sets start on layer 0.
    pub fn set_layer(&mut self, id: u32, layer: u32) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.layer != layer as f32) {
            set.layer = layer as f32;
            self.stale = true;
        }
    }

    /// Makes set `id` glow white, by an amount from 0 to 1, or not at all.
    /// Its colours stay as they are under the glow.
    pub fn set_glow(&mut self, id: u32, glow: f32) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.glow != glow) {
            set.glow = glow;
            self.stale = true;
        }
    }

    /// Shows set `id` as it is being cut, or with `Slice::default()`, as
    /// it is.
    pub fn set_slice(&mut self, id: u32, slice: Slice) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.slice != slice) {
            set.slice = slice;
            self.stale = true;
        }
    }

    /// Whether the edges of bricks are smoothed: the card can draw
    /// several samples a pixel.
    pub fn smooth(&self) -> bool {
        self.fixed.samples > 1
    }

    /// Moves or turns set `id` without giving its bricks again.
    pub fn set_model(&mut self, id: u32, model: Mat4) {
        if let Some(set) = self.sets.get_mut(&id) {
            set.model = model;
            self.stale = true;
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.stale |= self.sets.remove(&id).is_some();
    }

    /// The box round everything, in the world. `None` when there is nothing.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut bounds: Option<(Vec3, Vec3)> = None;
        self.each_tile(|_, set, tile| {
            for c in 0..8 {
                let pick = |a: usize| {
                    if c >> a & 1 == 1 {
                        tile.high[a]
                    } else {
                        tile.low[a]
                    }
                };
                let p = set.model.transform_point3(Vec3::new(pick(0), pick(1), pick(2)));
                let (low, high) = bounds.get_or_insert((p, p));
                (*low, *high) = (low.min(p), high.max(p));
            }
        });
        bounds
    }

    fn each_tile<'a>(&'a self, mut each: impl FnMut(u64, &'a Set, &'a Tile)) {
        let sets = self.sets.values().flat_map(|set| set.tiles.iter().map(move |tile| (set, tile)));
        sets.enumerate().for_each(|(slot, (set, tile))| each(slot as u64, set, tile));
    }

    /// Writes every tile's matrix to the card, with room made if there are
    /// more tiles than before.
    fn fill_slots(&mut self, gpu: &Gpu) {
        let count = self.sets.values().map(|set| set.tiles.len()).sum::<usize>().max(1);
        if self.slots.as_ref().is_none_or(|slots| slots.capacity < count) {
            let capacity = count.next_power_of_two();
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tile matrices"),
                size: capacity as u64 * self.stride,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tile matrices"),
                layout: &self.fixed.tile_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(TILE_BYTES),
                    }),
                }],
            });
            self.slots = Some(Slots { buffer, group, capacity });
        }
        let mut bytes = vec![0u8; count * self.stride as usize];
        self.each_tile(|slot, set, tile| {
            let model = set.model * Mat4::from_translation(tile.origin);
            let at = (slot * self.stride) as usize;
            bytes[at..at + 64].copy_from_slice(bytemuck::cast_slice(&model.to_cols_array()));
            let slice = &set.slice;
            let planes = slice.planes.map(|plane| plane.unwrap_or(NO_PLANE));
            let (low, high, shaded) = match slice.shade {
                Some((low, high)) => (low, high, 1.0),
                None => (Vec3::ZERO, Vec3::ZERO, 0.0),
            };
            // An axis of -1 is no rows.
            let rows = slice.rows.map_or([-1.0, 0.0, 1.0, 1.0], |rows| {
                [rows.axis as f32, rows.low, rows.size, rows.parts as f32]
            });
            let o = tile.origin;
            let rest: [f32; 24] = [
                set.glow, set.layer, 0.0, 0.0, o.x, o.y, o.z, 0.0, planes[0], planes[1], planes[2],
                0.0, low.x, low.y, low.z, 0.0, high.x, high.y, high.z, shaded, rows[0], rows[1],
                rows[2], rows[3],
            ];
            bytes[at + 64..at + 160].copy_from_slice(bytemuck::cast_slice(&rest));
        });
        gpu.queue.write_buffer(&self.slots.as_ref().expect("made above").buffer, 0, &bytes);
    }

    /// Draws the tiles into `pass`. `sides` says which of a tile's groups to
    /// draw, as bits; zero skips the tile.
    fn draw_tiles(&self, pass: &mut wgpu::RenderPass, sides: impl Fn(&Set, &Tile) -> u8) -> Drawn {
        let mut drawn = Drawn::default();
        let Some(slots) = &self.slots else {
            return drawn;
        };
        pass.set_bind_group(0, &self.fixed.globals_group, &[]);
        self.each_tile(|slot, set, tile| {
            let sides = sides(set, tile);
            if sides == 0 {
                return;
            }
            pass.set_bind_group(1, &slots.group, &[(slot * self.stride) as u32]);
            pass.set_vertex_buffer(0, tile.faces.slice(..));
            drawn.tiles += 1;
            // Groups next to each other in the buffer go out as one draw.
            let mut g = 0;
            while g < GROUPS {
                let from = g;
                while g < GROUPS && sides >> g & 1 == 1 {
                    g += 1;
                }
                let (start, end) = (tile.starts[from], tile.starts[g]);
                if end > start {
                    pass.draw(0..4, start..end);
                    drawn.draws += 1;
                    drawn.faces += (end - start) as u64;
                }
                g += (g == from) as usize;
            }
        });
        drawn
    }

    /// Draws one frame from `camera` into `target`, a picture of `size`
    /// pixels in the format the renderer was made for.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        camera: &Camera,
    ) -> Drawn {
        let remake_shadows = std::mem::take(&mut self.stale);
        if remake_shadows {
            self.fill_slots(gpu);
        }
        let (low, high) = self.bounds().unwrap_or((Vec3::ZERO, Vec3::ONE));
        let view_proj = camera.view_proj(size.0 as f32 / size.1.max(1) as f32);
        // The ground under the bricks is shadowed too, so the shadow map
        // takes it in.
        let low = low.min(Vec3::new(low.x, low.y, 0.0));
        let mut globals = [0f32; GLOBALS];
        globals[..16].copy_from_slice(&view_proj.to_cols_array());
        globals[16..32].copy_from_slice(&self.sun.proj(low, high).to_cols_array());
        globals[32..35].copy_from_slice(&self.sun.to_sun.to_array());
        globals[36..52].copy_from_slice(&view_proj.inverse().to_cols_array());
        globals[52..55].copy_from_slice(&camera.eye.to_array());
        globals[56] = self.grid;
        (globals[57], globals[58]) = (size.0 as f32, size.1 as f32);
        let marks = std::mem::take(&mut self.marks);
        gpu.queue.write_buffer(&self.fixed.globals, 0, bytemuck::cast_slice(&globals));

        let depth_pass = |view, clear| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        };
        if remake_shadows {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(depth_pass(&self.fixed.shadow_view, 1.0)),
                ..Default::default()
            });
            pass.set_pipeline(&self.fixed.shadow);
            let to_sun = self.sun.to_sun;
            self.draw_tiles(&mut pass, |set, _| {
                // Only the sides that face the sun can be lit or cast.
                let d = set.model.inverse().transform_vector3(to_sun);
                facing([d.x, d.y, d.z].map(|v| (v < 0.0, v > 0.0)))
            });
        }

        if self.targets.as_ref().is_none_or(|targets| targets.size != size) {
            // The picture is drawn with several samples a pixel and then
            // averaged into `target`, which smooths the edges of bricks.
            let view = |label, format| {
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: self.fixed.samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                texture.create_view(&Default::default())
            };
            let colour = (self.fixed.samples > 1).then(|| view("samples", self.fixed.format));
            self.targets = Some(Targets { size, colour, depth: view("depth", DEPTH) });
        }
        let targets = self.targets.as_ref().expect("made above");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.colour.as_ref().unwrap_or(target),
                depth_slice: None,
                resolve_target: targets.colour.as_ref().map(|_| target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.sky),
                    // Only the averaged picture is kept, where there are
                    // samples to average.
                    store: match targets.colour {
                        Some(_) => wgpu::StoreOp::Discard,
                        None => wgpu::StoreOp::Store,
                    },
                },
            })],
            depth_stencil_attachment: Some(depth_pass(&targets.depth, 0.0)),
            ..Default::default()
        });
        pass.set_pipeline(&self.fixed.lit);
        pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
        let drawn = self.draw_tiles(&mut pass, |set, tile| {
            if !self.skip_unseen {
                return u8::MAX;
            }
            if out_of_view(view_proj * set.model, tile.low, tile.high) {
                return 0;
            }
            // A side looking down an axis can be seen only from beyond it:
            // the low sides from below the tile's high edge, the high sides
            // from above its low edge.
            let eye = set.model.inverse().transform_point3(camera.eye);
            facing([0, 1, 2].map(|a| (eye[a] < tile.high[a], eye[a] > tile.low[a])))
        });
        if self.ground {
            // After the bricks, so that it is worked out only where no
            // brick is in front of it.
            pass.set_pipeline(&self.fixed.ground[(camera.eye.z < 0.0) as usize]);
            pass.set_bind_group(0, &self.fixed.globals_group, &[]);
            pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if !marks.is_empty() {
            // A few dozen marks at most, so a buffer made for the frame
            // costs less than keeping one and tracking its size.
            let buffer = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("marks"),
                contents: bytemuck::cast_slice(&marks),
                usage: wgpu::BufferUsages::VERTEX,
            });
            pass.set_bind_group(0, &self.fixed.globals_group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.set_pipeline(&self.fixed.marks);
            pass.draw(0..4, 0..marks.len() as u32);
        }
        drawn
    }
}

/// The groups to draw, as bits, given for each axis whether its low side and
/// its high side can be seen. Slopes face no one way, so they are always drawn.
fn facing(axes: [(bool, bool); 3]) -> u8 {
    let sides = axes.iter().enumerate().fold(0, |bits, (a, &(low, high))| {
        bits | (low as u8) << (2 * a) | (high as u8) << (2 * a + 1)
    });
    sides | 1 << brickwright_core::shape::SLOPE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Offscreen};

    const SIZE: (u32, u32) = (160, 120);

    /// A picture of a red cube in the middle of the view, drawn with
    /// `samples` samples a pixel, as rows of RGBA.
    fn red_cube(gpu: &Gpu, samples: u32) -> Vec<u8> {
        let mut renderer = Renderer::with_samples(gpu, Offscreen::FORMAT, samples);
        let brick = Brick {
            min: [-5; 3],
            ext: [10; 3],
            shape: 0xff,
            material: 0,
            colour: [220, 20, 20, 255],
        };
        renderer.set_bricks(gpu, 0, &[brick], &[0x3f], Mat4::IDENTITY);
        let target = Offscreen::new(gpu, SIZE);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let camera = Camera::orbit(Vec3::ZERO, 0.5, 0.4, 40.0);
        renderer.draw(gpu, &mut encoder, &target.view, SIZE, &camera);
        gpu.queue.submit([encoder.finish()]);
        target.read(gpu).expect("the picture is read back")
    }

    /// The middle pixel: red where the cube is.
    fn middle(picture: &[u8]) -> [u8; 3] {
        let at = 4 * (SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) as usize;
        [picture[at], picture[at + 1], picture[at + 2]]
    }

    fn red(rgb: [u8; 3]) -> bool {
        rgb[0] > 2 * rgb[1].max(rgb[2]).max(20)
    }

    /// A card that cannot smooth edges draws with one sample a pixel, into
    /// the target itself: the picture is the same away from the edges.
    #[test]
    fn one_sample_a_pixel_draws_the_same_picture() {
        let gpu = pollster::block_on(Gpu::hidden(false)).expect("these tests need a graphics card");
        let (smooth, plain) = (red_cube(&gpu, SAMPLES), red_cube(&gpu, 1));
        assert!(
            red(middle(&smooth)) && red(middle(&plain)),
            "{:?} {:?}",
            middle(&smooth),
            middle(&plain)
        );
        let near = middle(&smooth).iter().zip(middle(&plain)).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(near, "{:?} against {:?}", middle(&smooth), middle(&plain));
    }

    /// On Windows, a computer whose card cannot draw draws on the
    /// processor with Windows' own software renderer, and the picture is
    /// still drawn.
    #[cfg(windows)]
    #[test]
    fn the_software_renderer_draws_the_picture() {
        let instance = crate::gpu::instance(wgpu::Backends::DX12);
        let open = crate::gpu::Gpu::open(&instance, None, true, vec![crate::Fallback::Software]);
        let gpu = pollster::block_on(open).expect("Windows has a software renderer");
        let samples = if gpu.samples(SAMPLES, Offscreen::FORMAT, DEPTH) { SAMPLES } else { 1 };
        assert!(red(middle(&red_cube(&gpu, samples))), "{}", gpu.name);
    }
}
