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
//! tile, the sides that face away. Where a metal face is in view, the
//! picture is drawn into a texture, and its reflections are traced in it
//! and drawn over it (see `reflection.rs`). The faces seen through (Glass,
//! Translucent Plastic and Hologram) are drawn last, in any order, into
//! pictures of their own that are then laid over the solid ones (see
//! `transparency.rs`).

use crate::card::filled;
use crate::scene::camera::out_of_view;
use crate::scene::pipelines::{at, Pipelines, DEPTH, TILE_BYTES};
use crate::scene::tiles::{tiles, ALL_GROUPS, GROUPS};
use crate::{Allowed, Graphics};
use crate::{Camera, Gpu, Sun};
use brickwright_core::brick::faces::Seen;
use brickwright_core::{brick, Brick};
use glam::{Mat4, Vec2, Vec3};
use std::collections::BTreeMap;

pub mod camera;
pub(crate) mod copy;
pub(crate) mod pipelines;
pub mod tiles;

/// The sky, in linear light.
const SKY: wgpu::Color = wgpu::Color { r: 0.42, g: 0.60, b: 0.85, a: 1.0 };

/// A line or a dot drawn over the scene, a number of pixels wide whatever
/// its distance: a ruler's line, a dot to drag. What of it is behind a
/// brick is not drawn, which the card finds (see `shaders/scene/marks.wgsl`). The numbers are the
/// shader's `Mark`, in its order.
pub type Mark = [f32; 12];

/// A line from `from` to `to` in the world, `width` pixels wide, of a
/// colour as a screen shows it. The shader takes the colour into linear
/// light as it takes a brick's (see `shaders/scene/marks.wgsl`).
pub fn line(from: Vec3, to: Vec3, width: f32, colour: [u8; 3]) -> Mark {
    let [r, g, b] = colour.map(|c| c as f32 / 255.0);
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
    /// The tiles drawn, a tile with faces seen through counted once more.
    pub tiles: u32,
    pub draws: u32,
    pub faces: u64,
    /// The materials of the tiles drawn, one bit each by the material's
    /// number.
    pub materials: u8,
}

impl std::ops::Add for Drawn {
    type Output = Drawn;

    /// What two passes drew together.
    fn add(self, other: Drawn) -> Drawn {
        Drawn {
            tiles: self.tiles + other.tiles,
            draws: self.draws + other.draws,
            faces: self.faces + other.faces,
            materials: self.materials | other.materials,
        }
    }
}

impl Drawn {
    /// Whether something drawn moves ([`brickwright_core::brick::Look::animated`]),
    /// as a hologram's bands do: then frames are wanted over time, and
    /// only then.
    pub fn moving(&self) -> bool {
        self.materials & brick::having(|look| look.animated) != 0
    }
}

/// How many seconds what moves takes to come back to where it was: a
/// hologram's bands each move a whole number of times in it (see
/// `shaders/scene/materials.wgsl`), so time can start again from 0 there with
/// no jump, and stays small enough for a float to hold it to a hair.
pub const MOVES_EVERY: f32 = 60.0;

struct Tile {
    faces: wgpu::Buffer,
    starts: [u32; ALL_GROUPS + 1],
    /// Its faces' materials, one bit each (see `tiles::Tile::materials`).
    materials: u8,
    /// The tile's low corner and the box round its bricks, on the set's grid.
    origin: Vec3,
    low: Vec3,
    high: Vec3,
    /// The box round its bricks seen through, if it has any.
    through: Option<(Vec3, Vec3)>,
}

/// A set as it is being cut: lines where planes cross it, and a box of it
/// darkened. Both are in the set's own frame, the frame its bricks are
/// given in, but in microbricks, as the form it cuts is built: the
/// bricks are in cells.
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

/// The bits of a tile's solid groups among all its groups; the same bits
/// moved up by [`GROUPS`] are its groups seen through.
const SOLID: u16 = (1 << GROUPS) - 1;

struct Set {
    model: Mat4,
    /// The world back to the set's frame: `model`'s inverse, kept, as
    /// every pass asks it of every tile to find the sides that face the
    /// camera or the sun.
    inverse: Mat4,
    /// How much the set glows white, from 0 to 1.
    glow: f32,
    /// Which of two surfaces in one plane is drawn in front: the set of
    /// the higher layer.
    layer: f32,
    slice: Slice,
    tiles: Vec<Tile>,
    /// The materials of all its tiles, one bit each.
    materials: u8,
}

/// What the picture is drawn into before it is averaged into the target:
/// colour and depth with the samples a pixel `Graphics` says, or with one
/// sample depth alone, the colour being drawn into the target itself;
/// remade when the size changes.
struct Targets {
    /// The size of the picture asked for.
    size: (u32, u32),
    /// The samples, averaged into the scene; none with one sample a pixel.
    colour: Option<wgpu::TextureView>,
    /// The scene drawn smaller than the picture, and what the upscale
    /// reads it through; none where the scene is drawn at the picture's
    /// size, straight into it.
    smaller: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    depth: wgpu::TextureView,
    /// What the passes drawn from the finished picture draw into and read,
    /// made the first time one is drawn (see `copy.rs`).
    copied: Option<crate::scene::copy::Picture>,
    /// Whether `depth` can be read as a texture, as reflections read it.
    readable: bool,
    /// What reflections are traced into (see `reflection.rs`), made the first
    /// time a reflecting face is in view.
    traced: Option<crate::effects::reflection::Traced>,
    /// How many frames in a row have not wanted `post`.
    idle: u32,
    /// What the faces seen through are drawn into (see `transparency.rs`),
    /// made the first time one is in view.
    layers: Option<crate::effects::transparency::Layers>,
    /// How many frames in a row have had no face seen through in view.
    layers_idle: u32,
    /// The ambient occlusion's pictures, and what the lit faces read them
    /// through, where it is drawn (see `occlusion.rs`).
    occlusion: Option<(crate::effects::occlusion::Maps, wgpu::BindGroup)>,
}

/// How many frames in a row the pictures of the passes after the picture
/// are kept unused before they are let go: a few seconds of turning the
/// camera, so that a brick going in and out of view at a frame's edge does
/// not make them again and again, and a scene with none of those materials
/// left holds no memory for them for long.
const KEEP_UNUSED: u32 = 240;

/// The least distance the weights of faces seen through are measured from,
/// in microbricks (see [`Renderer::seen_through_in_view`]). With the eye
/// inside a tile's box, the distance to it is 0; measured from there, every
/// face would count alike. A few microbricks keeps the faces a little way
/// off apart, while those within a microbrick or two of the eye count alike.
const NEAREST_THROUGH: f32 = 8.0;

/// Where the faces seen through in view are (see
/// [`Renderer::seen_through_in_view`]).
#[derive(Clone, Copy)]
struct SeenThrough {
    /// The distance from the eye to the nearest of their tiles, which their
    /// weights are measured from (see `weight` in `shaders/scene/brick.wgsl`), at
    /// least [`NEAREST_THROUGH`].
    nearest: f32,
    /// The rectangle of the scene's pixels round their tiles, as x, y,
    /// width and height: the pass that lays them over the picture works
    /// only there, as each pixel of it costs a software renderer time.
    rect: [u32; 4],
}

/// A picture's size at `scale` percent each way, rounded up, so that
/// stretched back it covers the whole picture (see `shaders/scene/copy.wgsl`).
fn scaled(size: (u32, u32), scale: u32) -> (u32, u32) {
    let side = |side: u32| {
        let scaled = (u64::from(side) * u64::from(scale)).div_ceil(100);
        // No larger than the side itself, at a scale of at most 100.
        u32::try_from(scaled).unwrap_or(side).max(1)
    };
    (side(size.0), side(size.1))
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
    /// Set when the tiles' uniforms must be written again at the next
    /// frame: a set was given, moved, cut, made to glow or put on another
    /// layer.
    slots_stale: bool,
    /// Set when what casts shadows changed: a set was given, moved or
    /// removed. The shadow map and the box round everything are remade at
    /// the next frame. A change of glow, slice or layer leaves both: a
    /// 4096-texel map is not drawn again for a form the pointer is on.
    shadows_stale: bool,
    /// The box round everything ([`Renderer::bounds`]), as it was when
    /// the sets last changed, which the sun's view is fitted to.
    held_bounds: Option<(Vec3, Vec3)>,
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
    /// What the picture is drawn with (see [`crate::graphics`]). The panel
    /// over a scene drawn smaller is drawn at the picture's own size.
    graphics: Graphics,
    /// The time in seconds, which moves what moves: a hologram's bands.
    /// Only the window moves it on; pictures drawn with no window keep
    /// what they are given, so that they are the same each time.
    pub time: f32,
}

impl Renderer {
    /// A renderer that draws pictures of `format`, as is best for the
    /// card (see [`Allowed::best`]).
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Renderer {
        Renderer::with(gpu, format, Allowed::of(gpu, format).best())
    }

    /// A renderer that draws as `graphics` says, which the card must be
    /// able to do (see [`Allowed::hold`]).
    pub fn with(gpu: &Gpu, format: wgpu::TextureFormat, graphics: Graphics) -> Renderer {
        let alignment = gpu.device.limits().min_uniform_buffer_offset_alignment as u64;
        Renderer {
            fixed: Pipelines::new(gpu, format, graphics),
            stride: TILE_BYTES.next_multiple_of(alignment),
            slots: None,
            targets: None,
            sets: BTreeMap::new(),
            sun: Sun::default(),
            skip_unseen: true,
            slots_stale: true,
            shadows_stale: true,
            held_bounds: None,
            sky: SKY,
            ground: true,
            grid: 0.0,
            marks: Vec::new(),
            graphics,
            time: 0.0,
        }
    }

    /// Gives the bricks of set `id`, replacing what the set had. `seen` is
    /// what can be seen of them (`brickwright_core::brick::faces::seen`), and `model`
    /// places the set's grid in the world. Returns how many faces the card
    /// was given.
    ///
    /// Bricks the card has no memory for are not given at all: the set is
    /// taken away, [`crate::Fault::OutOfMemory`] is kept in the card's
    /// faults, and 0 is returned. A set whose buffers failed would make
    /// every later frame fail with it, the panel's included; without it,
    /// the rest goes on being drawn.
    pub fn set_bricks(&mut self, gpu: &Gpu, id: u32, bricks: &[Brick], seen: &Seen, model: Mat4) -> usize {
        // A browser answers an error scope only later, so there the error
        // is left to the device's handler, which keeps it all the same.
        #[cfg(not(target_arch = "wasm32"))]
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let tiles: Vec<Tile> = tiles(bricks, seen)
            .into_iter()
            .map(|tile| {
                let point = |v: [i32; 3]| Vec3::from(v.map(|v| v as f32));
                let through = tile.starts[ALL_GROUPS] > tile.starts[GROUPS];
                Tile {
                    faces: filled(
                        &gpu.device,
                        "tile faces",
                        bytemuck::cast_slice(&tile.faces),
                        wgpu::BufferUsages::VERTEX,
                    ),
                    starts: tile.starts,
                    materials: tile.materials,
                    origin: point(tile.origin),
                    low: point(tile.low),
                    high: point(tile.high),
                    through: through.then(|| (point(tile.through_low), point(tile.through_high))),
                }
            })
            .collect();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(error) = crate::card::faults::at_once(scope.pop()).flatten() {
            gpu.faults.error(error);
            self.remove(id);
            return 0;
        }
        let faces = tiles.iter().map(|tile| tile.starts[ALL_GROUPS] as usize).sum();
        // A set given bricks again glows, and is cut, as it was.
        let kept = |set: &Set| (set.glow, set.layer, set.slice);
        let (glow, layer, slice) = self.sets.get(&id).map_or(Default::default(), kept);
        let materials = tiles.iter().fold(0, |bits, tile| bits | tile.materials);
        let inverse = model.inverse();
        self.sets.insert(id, Set { model, inverse, glow, layer, slice, tiles, materials });
        (self.slots_stale, self.shadows_stale) = (true, true);
        faces
    }

    /// Gives set `id` a layer. Where a face of it lies in one plane with a
    /// face of another set, the set of the higher layer is drawn, and the
    /// two do not flicker. Sets start on layer 0.
    pub fn set_layer(&mut self, id: u32, layer: u32) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.layer != layer as f32) {
            set.layer = layer as f32;
            self.slots_stale = true;
        }
    }

    /// Makes set `id` glow white, by an amount from 0 to 1, or not at all.
    /// Its colours stay as they are under the glow.
    pub fn set_glow(&mut self, id: u32, glow: f32) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.glow != glow) {
            set.glow = glow;
            self.slots_stale = true;
        }
    }

    /// Shows set `id` as it is being cut, or with `Slice::default()`, as
    /// it is.
    pub fn set_slice(&mut self, id: u32, slice: Slice) {
        if let Some(set) = self.sets.get_mut(&id).filter(|set| set.slice != slice) {
            set.slice = slice;
            self.slots_stale = true;
        }
    }

    /// Whether the edges of bricks are smoothed: the card can draw
    /// several samples a pixel.
    pub fn smooth(&self) -> bool {
        self.graphics.samples > 1
    }

    /// What the picture is drawn with.
    pub fn graphics(&self) -> Graphics {
        self.graphics
    }

    /// Draws from now on as `graphics` says, which the card must be able to
    /// do (see [`Allowed::hold`]). What depends on it is made again: the
    /// pipelines, which a sample count is part of, and what is drawn into.
    /// A change of scale alone, made at each step as its slider is dragged,
    /// makes again only the stretch and what is drawn into, which are all
    /// that depend on it.
    pub fn set_graphics(&mut self, gpu: &Gpu, graphics: Graphics) {
        let scale_alone = Graphics { scale: graphics.scale, ..self.graphics };
        if graphics == scale_alone && graphics != self.graphics {
            let fixed = &mut self.fixed;
            fixed.copying = crate::scene::copy::Copying::new(&gpu.device, fixed.format, fixed.samples, graphics.scale);
            self.graphics = graphics;
            self.targets = None;
        } else if graphics != self.graphics {
            self.fixed = Pipelines::new(gpu, self.fixed.format, graphics);
            self.graphics = graphics;
            (self.targets, self.slots) = (None, None);
            (self.slots_stale, self.shadows_stale) = (true, true);
        }
    }

    /// Lets go of what the card holds only to draw: the pictures a frame is
    /// drawn into and the shadow map, which the next frame makes again. With
    /// `bricks`, every set's bricks go too, and each set must be given again
    /// ([`Renderer::set_bricks`]) to be drawn. For a window at rest in the
    /// background (`app/src/run/rest.rs`).
    pub fn rest(&mut self, gpu: &Gpu, bricks: bool) {
        self.targets = None;
        self.fixed.make_shadow_map(&gpu.device, 1);
        self.shadows_stale = true;
        if bricks {
            self.sets.clear();
            self.slots = None;
            self.slots_stale = true;
        }
    }

    /// Moves or turns set `id` without giving its bricks again.
    pub fn set_model(&mut self, id: u32, model: Mat4) {
        if let Some(set) = self.sets.get_mut(&id) {
            (set.model, set.inverse) = (model, model.inverse());
            (self.slots_stale, self.shadows_stale) = (true, true);
        }
    }

    pub fn remove(&mut self, id: u32) {
        if self.sets.remove(&id).is_some() {
            (self.slots_stale, self.shadows_stale) = (true, true);
        }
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
            use at::tile::*;
            let mut numbers = [0f32; ALL];
            let model = set.model * Mat4::from_translation(tile.origin);
            numbers[MODEL..MODEL + 16].copy_from_slice(&model.to_cols_array());
            let slice = &set.slice;
            let planes = slice.planes.map(|plane| plane.unwrap_or(NO_PLANE));
            let (low, high, shaded) = match slice.shade {
                Some((low, high)) => (low, high, 1.0),
                None => (Vec3::ZERO, Vec3::ZERO, 0.0),
            };
            // An axis of -1 is no rows.
            let rows = slice
                .rows
                .map_or([-1.0, 0.0, 1.0, 1.0], |rows| [rows.axis as f32, rows.low, rows.size, rows.parts as f32]);
            numbers[GLOW..GLOW + 2].copy_from_slice(&[set.glow, set.layer]);
            numbers[ORIGIN..ORIGIN + 3].copy_from_slice(&tile.origin.to_array());
            numbers[PLANES..PLANES + 3].copy_from_slice(&planes);
            numbers[SHADE_LOW..SHADE_LOW + 3].copy_from_slice(&low.to_array());
            numbers[SHADE_HIGH..SHADE_HIGH + 4].copy_from_slice(&high.extend(shaded).to_array());
            numbers[ROWS..ROWS + 4].copy_from_slice(&rows);
            let at = (slot * self.stride) as usize;
            bytes[at..at + 4 * ALL].copy_from_slice(bytemuck::cast_slice(&numbers));
        });
        gpu.queue.write_buffer(&self.slots.as_ref().expect("made above").buffer, 0, &bytes);
    }

    /// Draws the solid faces of the tiles into `pass`. `sides` says which
    /// of a tile's groups to draw, as bits; zero skips the tile.
    fn draw_tiles(&self, pass: &mut wgpu::RenderPass, sides: impl Fn(&Set, &Tile) -> u8) -> Drawn {
        let mut drawn = Drawn::default();
        pass.set_bind_group(0, &self.fixed.globals_group, &[]);
        self.each_tile(|slot, set, tile| {
            let groups = sides(set, tile) as u16 & SOLID;
            drawn.tiles += (groups != 0) as u32;
            self.draw_groups(pass, slot, tile, groups, &mut drawn);
        });
        drawn
    }

    /// Draws the groups of one tile that `groups` says, as bits over all
    /// [`ALL_GROUPS`]; zero draws nothing.
    fn draw_groups(&self, pass: &mut wgpu::RenderPass, slot: u64, tile: &Tile, groups: u16, drawn: &mut Drawn) {
        let Some(slots) = self.slots.as_ref().filter(|_| groups != 0) else {
            return;
        };
        pass.set_bind_group(1, &slots.group, &[(slot * self.stride) as u32]);
        pass.set_vertex_buffer(0, tile.faces.slice(..));
        drawn.materials |= tile.materials;
        // Groups next to each other in the buffer go out as one draw.
        let mut g = 0;
        while g < ALL_GROUPS {
            let from = g;
            while g < ALL_GROUPS && groups >> g & 1 == 1 {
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
    }

    /// The groups of a tile to draw from the camera at `eye`, as bits:
    /// none for a tile out of view, and only the sides that can face the
    /// camera. Every group where skipping is off.
    fn seen_sides(&self, set: &Set, tile: &Tile, view_proj: Mat4, eye: Vec3) -> u8 {
        if !self.skip_unseen {
            return u8::MAX;
        }
        if out_of_view(view_proj * set.model, tile.low, tile.high) {
            return 0;
        }
        // A side looking down an axis can be seen only from beyond it:
        // the low sides from below the tile's high edge, the high sides
        // from above its low edge.
        let eye = set.inverse.transform_point3(eye);
        facing([0, 1, 2].map(|a| (eye[a] < tile.high[a], eye[a] > tile.low[a])))
    }

    /// Whether a tile with any of `materials` (one bit each) is in view:
    /// whether the frame needs the passes those materials have. Each tile
    /// and each set knows its materials from when its bricks were given, so
    /// no brick is looked at; and a scene with none of them anywhere looks
    /// at no tile at all, so it costs a frame nothing.
    fn in_view(&self, materials: u8, view_proj: Mat4, eye: Vec3) -> bool {
        let sets = self.sets.values().filter(|set| set.materials & materials != 0);
        sets.flat_map(|set| set.tiles.iter().map(move |tile| (set, tile)))
            .any(|(set, tile)| tile.materials & materials != 0 && self.seen_sides(set, tile, view_proj, eye) != 0)
    }

    /// Calls `each` with every tile that has faces seen through and is in
    /// view, with its slot, its set and the box round those faces.
    fn each_seen_through<'a>(&'a self, view_proj: Mat4, mut each: impl FnMut(u64, &'a Set, &'a Tile, (Vec3, Vec3))) {
        self.each_tile(|slot, set, tile| {
            if let Some((low, high)) = tile.through {
                if !self.skip_unseen || !out_of_view(view_proj * set.model, low, high) {
                    each(slot, set, tile, (low, high));
                }
            }
        });
    }

    /// Where the faces seen through in view are, for a scene of `size`
    /// pixels seen from `eye`; `None` where there are none, and the frame
    /// draws nothing seen through.
    fn seen_through_in_view(&self, view_proj: Mat4, eye: Vec3, size: (u32, u32)) -> Option<SeenThrough> {
        let mut nearest: Option<f32> = None;
        // The rectangle of the screen round their tiles' boxes, from the
        // corners of each box on the screen, in -1 to 1 each way.
        let (mut low, mut high) = (Vec2::splat(1.0), Vec2::splat(-1.0));
        self.each_seen_through(view_proj, |_, set, _, (from, to)| {
            let local = set.inverse.transform_point3(eye);
            let distance = local.clamp(from, to).distance(local);
            nearest = Some(nearest.map_or(distance, |n| n.min(distance)));
            let to_clip = view_proj * set.model;
            for c in 0..8 {
                let pick = |a: usize| if c >> a & 1 == 1 { to[a] } else { from[a] };
                let clip = to_clip * Vec3::new(pick(0), pick(1), pick(2)).extend(1.0);
                // A corner behind the eye can land anywhere on the screen
                // once its box is cut by the eye's plane: the whole screen.
                if clip.w > 0.0 {
                    let at = clip.truncate().truncate() / clip.w;
                    (low, high) = (low.min(at), high.max(at));
                } else {
                    (low, high) = (Vec2::splat(-1.0), Vec2::ONE);
                }
            }
        });
        let nearest = nearest?.max(NEAREST_THROUGH);
        // From -1 to 1 up, to pixels down from the top, rounded outwards.
        let (w, h) = (size.0 as f32, size.1 as f32);
        let (low, high) = (low.clamp(Vec2::splat(-1.0), Vec2::ONE), high.clamp(Vec2::splat(-1.0), Vec2::ONE));
        let x = ((low.x + 1.0) / 2.0 * w).floor() as u32;
        let y = ((1.0 - high.y) / 2.0 * h).floor() as u32;
        let right = (((high.x + 1.0) / 2.0 * w).ceil() as u32).min(size.0);
        let bottom = (((1.0 - low.y) / 2.0 * h).ceil() as u32).min(size.1);
        let rect = [x, y, right.saturating_sub(x), bottom.saturating_sub(y)];
        Some(SeenThrough { nearest, rect })
    }

    /// Draws the faces seen through into `pass`, the pass of
    /// [`crate::effects::transparency::Transparency::pass`]: every one in view, in any order,
    /// both sides of each. Every material seen through is drawn this one
    /// way: each face's colour and how opaque it is come from its
    /// material's function in `materials.wgsl`.
    ///
    /// The order of the faces in a tile's buffer, and of the tiles, changes
    /// nothing (see `transparency.rs`), so nothing is sorted. The sides turned
    /// away from the eye are drawn too: through a form the eye meets its
    /// far side behind its near side.
    fn draw_seen_through(&self, pass: &mut wgpu::RenderPass, view_proj: Mat4) -> Drawn {
        let mut drawn = Drawn::default();
        pass.set_bind_group(0, &self.fixed.globals_group, &[]);
        pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
        self.each_seen_through(view_proj, |slot, _, tile, _| {
            drawn.tiles += 1;
            self.draw_groups(pass, slot, tile, SOLID << GROUPS, &mut drawn);
        });
        drawn
    }

    /// Draws one frame from `camera` into `target`, a picture of `size`
    /// pixels in the format the renderer was made for.
    ///
    /// The passes, each only where it is needed: the shadow map; the solid
    /// faces and the ground; where a metal face is in view, its reflections
    /// traced and drawn over a copy of that picture; then what goes over
    /// everything solid, the faces seen through and the marks. The faces
    /// seen through come after the reflections, so a metal face behind a
    /// see-through one is drawn under it and never covers it; and as they
    /// write no depth, metal does not mirror them either.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        camera: &Camera,
    ) -> Drawn {
        if std::mem::take(&mut self.slots_stale) {
            self.fill_slots(gpu);
        }
        // The shadow map at its full size again, after a rest let it go.
        self.fixed.make_shadow_map(&gpu.device, Pipelines::shadow_side(self.graphics));
        let remake_shadows = std::mem::take(&mut self.shadows_stale);
        if remake_shadows {
            self.held_bounds = self.bounds();
        }
        let (low, high) = self.held_bounds.unwrap_or((Vec3::ZERO, Vec3::ONE));
        let view_proj = camera.view_proj(size.0 as f32 / size.1.max(1) as f32);
        // The ground under the bricks is shadowed too, so the shadow map
        // takes it in.
        let low = low.min(Vec3::new(low.x, low.y, 0.0));
        // The scene's own size: the picture's, or smaller as `scale` says.
        let inner = scaled(size, self.graphics.scale);
        let mut globals = [0f32; at::globals::ALL];
        {
            use at::globals::*;
            globals[VIEW_PROJ..VIEW_PROJ + 16].copy_from_slice(&view_proj.to_cols_array());
            let sun_proj = self.sun.proj(low, high).to_cols_array();
            globals[SUN_PROJ..SUN_PROJ + 16].copy_from_slice(&sun_proj);
            globals[TO_SUN..TO_SUN + 3].copy_from_slice(&self.sun.to_sun.to_array());
            let from_clip = view_proj.inverse().to_cols_array();
            globals[FROM_CLIP..FROM_CLIP + 16].copy_from_slice(&from_clip);
            globals[EYE..EYE + 3].copy_from_slice(&camera.eye.to_array());
            let grid = [self.grid, inner.0 as f32, inner.1 as f32, 0.0];
            globals[GRID..GRID + 4].copy_from_slice(&grid);
            // The share of the minute the moving looks repeat in.
            globals[LOOK] = self.time.rem_euclid(MOVES_EVERY) / MOVES_EVERY;
            let sky = [self.sky.r, self.sky.g, self.sky.b, self.sky.a].map(|c| c as f32);
            globals[SKY..SKY + 4].copy_from_slice(&sky);
        }
        let eye = camera.eye;
        let reflecting = brick::having(|look| look.reflects);
        let reflect = self.in_view(reflecting, view_proj, eye);
        let seen_through = self.seen_through_in_view(view_proj, eye, inner);
        globals[at::globals::LOOK + 1] = seen_through.map_or(0.0, |s| s.nearest);
        // A mark's width is in pixels of the scene, which a smaller scene
        // stretches: it is drawn as many fewer, to be as wide as asked.
        let mut marks = std::mem::take(&mut self.marks);
        let scale = self.graphics.scale as f32 / 100.0;
        marks.iter_mut().for_each(|mark| mark[3] *= scale);
        gpu.queue.write_buffer(&self.fixed.globals, 0, bytemuck::cast_slice(&globals));

        let depth_pass = |view, clear| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        };
        if remake_shadows && self.graphics.shadows.cast() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(depth_pass(&self.fixed.shadow_view, 1.0)),
                ..Default::default()
            });
            pass.set_pipeline(&self.fixed.shadow);
            // Only solid faces cast shadows. The map holds one depth a
            // texel, so a shadow is all or nothing: a pane that lets most
            // of the light through would cast as dark a shadow as a wall,
            // and hide under it the bricks it is there to show; and a
            // hologram is light with no body. Glass at transparency 0 is
            // solid (`Brick::seen_through`), and casts one.
            let to_sun = self.sun.to_sun;
            self.draw_tiles(&mut pass, |set, _| {
                // Only the sides that face the sun can be lit or cast.
                let d = set.inverse.transform_vector3(to_sun);
                facing([d.x, d.y, d.z].map(|v| (v < 0.0, v > 0.0)))
            });
        }

        // Depth is read as a texture only for reflections, and is made
        // readable only then: on OpenGL a depth texture with several samples
        // that is read needs a newer version than one that is not.
        let remake = |targets: &Targets| targets.size != size || reflect && !targets.readable;
        if self.targets.as_ref().is_none_or(remake) {
            // The picture is drawn with several samples a pixel and then
            // averaged into `target`, which smooths the edges of bricks; or
            // in software, into a smaller scene that is then stretched.
            let view = |label, format, samples, usage| {
                crate::card::picture(&gpu.device, label, inner, format, samples, usage, &[])
            };
            let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
            let samples = self.fixed.samples;
            let colour = (samples > 1).then(|| view("samples", self.fixed.format, samples, drawn));
            let smaller = (inner != size).then(|| {
                let usage = drawn | wgpu::TextureUsages::TEXTURE_BINDING;
                let scene = view("smaller scene", self.fixed.format, 1, usage);
                let group = self.fixed.copying.source(&gpu.device, &scene);
                (scene, group)
            });
            let readable = reflect;
            let read = if readable { wgpu::TextureUsages::TEXTURE_BINDING } else { drawn };
            let depth = view("depth", DEPTH, samples, drawn | read);
            self.targets = Some(Targets {
                size,
                colour,
                smaller,
                depth,
                readable,
                copied: None,
                traced: None,
                idle: 0,
                layers: None,
                layers_idle: 0,
                occlusion: None,
            });
        }
        let targets = self.targets.as_mut().expect("made above");
        // The pictures the passes after draw into are made the first time
        // they are wanted, and let go once they have not been for a while.
        targets.idle = if reflect { 0 } else { targets.idle.saturating_add(1) };
        if targets.idle > KEEP_UNUSED {
            (targets.copied, targets.traced) = (None, None);
        }
        if reflect && targets.copied.is_none() {
            targets.copied = Some(self.fixed.copying.picture(&gpu.device, self.fixed.format, inner));
        }
        let through = seen_through.is_some();
        targets.layers_idle = if through { 0 } else { targets.layers_idle.saturating_add(1) };
        if targets.layers_idle > KEEP_UNUSED {
            targets.layers = None;
        }
        if through && targets.layers.is_none() {
            targets.layers = Some(self.fixed.transparency.layers(&gpu.device, inner));
        }
        if reflect && targets.traced.is_none() {
            let picture = &targets.copied.as_ref().expect("made above").view;
            let traced = self.fixed.reflection.traced(&gpu.device, picture, &targets.depth, inner);
            targets.traced = Some(traced);
        }
        if let (Some(occlusion), None) = (&self.fixed.occlusion, &targets.occlusion) {
            let maps = occlusion.maps(&gpu.device, inner);
            let group = self.fixed.lighting_group(&gpu.device, &maps);
            targets.occlusion = Some((maps, group));
        }
        let targets = self.targets.as_ref().expect("made above");
        let beneath = camera.eye.z < 0.0;
        // The ambient occlusion, before the picture that reads it: the solid
        // faces' and the ground's depth and normals, at half size, then the
        // occlusion worked out from them. The ground seen from beneath is
        // seen through, and is left out.
        if let (Some(occlusion), Some((maps, _))) = (&self.fixed.occlusion, &targets.occlusion) {
            let mut pass = occlusion.depth_pass(encoder, maps);
            self.draw_tiles(&mut pass, |set, tile| self.seen_sides(set, tile, view_proj, eye));
            if self.ground && !beneath {
                occlusion.ground(&mut pass);
            }
            drop(pass);
            occlusion.work_out(encoder, maps, &self.fixed.globals_group);
        }
        // What the lit faces and the ground read beside their globals.
        let lighting = targets.occlusion.as_ref().map_or(&self.fixed.shadow_group, |(_, g)| g);
        // Where the scene ends up: the picture, or the smaller scene.
        let scene = targets.smaller.as_ref().map_or(target, |(scene, _)| scene);
        // Where the solid faces are drawn: there, or first into a picture
        // that the reflections are drawn from.
        let picture = targets.copied.as_ref().filter(|_| reflect);
        let solid_into = picture.map_or(scene, |picture| &picture.view);
        // A pass into the scene, through the samples where there are some.
        // Only the averaged picture is kept unless `keep` says the samples
        // are drawn over afterwards.
        let into_scene = |load, keep: bool| wgpu::RenderPassColorAttachment {
            view: targets.colour.as_ref().unwrap_or(scene),
            depth_slice: None,
            resolve_target: targets.colour.as_ref().map(|_| scene),
            ops: wgpu::Operations {
                load,
                store: match targets.colour.is_some() && !keep {
                    true => wgpu::StoreOp::Discard,
                    false => wgpu::StoreOp::Store,
                },
            },
        };
        // What goes over everything solid is drawn in a pass of its own
        // where another pass comes between: the reflections, or the faces
        // seen through, drawn into pictures of their own.
        let layers = targets.layers.as_ref().zip(seen_through);
        let apart = picture.is_some() || layers.is_some();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.colour.as_ref().unwrap_or(solid_into),
                resolve_target: targets.colour.as_ref().map(|_| solid_into),
                ..into_scene(wgpu::LoadOp::Clear(self.sky), picture.is_none() && layers.is_some())
            })],
            depth_stencil_attachment: Some(depth_pass(&targets.depth, 0.0)),
            ..Default::default()
        });
        pass.set_pipeline(&self.fixed.lit);
        pass.set_bind_group(2, lighting, &[]);
        let solid = self.draw_tiles(&mut pass, |set, tile| self.seen_sides(set, tile, view_proj, eye));
        // After the bricks, so that it is worked out only where no brick
        // is in front of it. Seen from above it is solid, and glass on it
        // is laid over it; seen from beneath it is seen through itself,
        // and is nearer than anything on it, so it is laid over the glass.
        let ground = |pass: &mut wgpu::RenderPass| {
            if self.ground {
                pass.set_pipeline(&self.fixed.ground[beneath as usize]);
                pass.set_bind_group(0, &self.fixed.globals_group, &[]);
                // Unread, but in its layout (see the ground's in `pipelines.rs`).
                let slots = self.slots.as_ref().expect("made with the first frame");
                pass.set_bind_group(1, &slots.group, &[0]);
                pass.set_bind_group(2, lighting, &[]);
                pass.draw(0..3, 0..1);
            }
        };
        if !beneath {
            ground(&mut pass);
        }
        // What goes over everything solid: the faces seen through, the
        // ground seen from beneath, and the marks.
        let over = layers.is_some() || beneath && self.ground || !marks.is_empty();
        let draw_over = |pass: &mut wgpu::RenderPass| {
            if let Some((layers, seen)) = layers {
                self.fixed.transparency.over(pass, layers, seen.rect, inner);
            }
            if beneath {
                ground(pass);
            }
            if !marks.is_empty() {
                // A few dozen marks at most, so a buffer made for the frame
                // costs less than keeping one and tracking its size.
                let buffer = filled(&gpu.device, "marks", bytemuck::cast_slice(&marks), wgpu::BufferUsages::VERTEX);
                pass.set_bind_group(0, &self.fixed.globals_group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.set_pipeline(&self.fixed.marks);
                pass.draw(0..4, 0..marks.len() as u32);
            }
        };
        if !apart {
            draw_over(&mut pass);
        }
        drop(pass);
        if let Some(picture) = picture {
            // Only faces that reflect, in view, are drawn again.
            let sides = |set: &Set, tile: &Tile| match tile.materials & reflecting {
                0 => 0,
                _ => self.seen_sides(set, tile, view_proj, eye),
            };
            let traced = targets.traced.as_ref().expect("made with the pictures");
            let reflection = &self.fixed.reflection;
            let mut pass = reflection.trace_pass(encoder, traced, lighting);
            self.draw_tiles(&mut pass, sides);
            drop(pass);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reflection"),
                color_attachments: &[Some(into_scene(wgpu::LoadOp::Clear(self.sky), over))],
                ..Default::default()
            });
            self.fixed.copying.copy(&mut pass, picture);
            pass.set_pipeline(&reflection.shade);
            pass.set_bind_group(2, lighting, &[]);
            pass.set_bind_group(3, &traced.shade_group, &[]);
            self.draw_tiles(&mut pass, sides);
            drop(pass);
        }
        // The faces seen through, after the reflections, so that a metal
        // face behind one is drawn under it and never covers it; and as they
        // write no depth, metal does not mirror them either.
        let mut through = Drawn::default();
        if let Some((layers, _)) = layers {
            let mut pass = self.fixed.transparency.pass(encoder, layers, &targets.depth);
            through = self.draw_seen_through(&mut pass, view_proj);
        }
        if apart && over {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("over"),
                color_attachments: &[Some(into_scene(wgpu::LoadOp::Load, false))],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            draw_over(&mut pass);
        }
        // A smaller scene is stretched over the picture.
        if let Some((_, group)) = &targets.smaller {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(self.sky), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.fixed.copying.upscale(&mut pass, group);
        }
        solid + through
    }
}

/// The groups to draw, as bits, given for each axis whether its low side and
/// its high side can be seen. Slopes face no one way, so they are always drawn.
fn facing(axes: [(bool, bool); 3]) -> u8 {
    let sides = axes
        .iter()
        .enumerate()
        .fold(0, |bits, (a, &(low, high))| bits | (low as u8) << (2 * a) | (high as u8) << (2 * a + 1));
    sides | 1 << brickwright_core::brick::shape::SLOPE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene drawn smaller covers the whole picture when it is stretched,
    /// however the picture's sides divide: the stretch reads pixel
    /// `p * scale / 100` of the scene for pixel `p` of the picture
    /// (`shaders/scene/copy.wgsl`), and for the last pixel of every side
    /// that is within the scene. The picture itself is checked in
    /// `tests/renderer.rs`.
    #[test]
    fn a_smaller_scene_covers_the_picture() {
        assert_eq!(scaled((1600, 900), 50), (800, 450));
        assert_eq!(scaled((1601, 901), 50), (801, 451), "rounded up, to cover the last pixel");
        assert_eq!(scaled((1600, 900), 100), (1600, 900), "the picture's own size at full scale");
        for scale in (25..=100).step_by(5) {
            for side in [1, 2, 3, 7, 99, 100, 101, 1599, 1600, 1601, 7680] {
                let (inner, _) = scaled((side, 1), scale);
                let last = (side - 1) * scale / 100;
                assert!(last < inner, "{side} at {scale}%: reads {last} of {inner}");
            }
        }
    }
}
