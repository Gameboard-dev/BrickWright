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
//! and drawn over it (see `ssr.rs`). The faces seen through (Glass,
//! Translucent Plastic and Hologram) are drawn last, blended over the
//! solid ones from back to front (see [`Renderer::draw_seen_through`]).

use crate::camera::out_of_view;
use crate::pipelines::{Pipelines, DEPTH, GLOBALS, TILE_BYTES};
use crate::tiles::{tiles, ALL_GROUPS, GROUPS};
use crate::{Allowed, Graphics};
use crate::{Camera, Gpu, Sun};
use brickwright_core::faces::Seen;
use brickwright_core::{brick, Brick};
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
/// `shaders/materials.wgsl`), so time can start again from 0 there with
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

/// The bits of a tile's solid groups among all its groups; the same bits
/// moved up by [`GROUPS`] are its groups seen through.
const SOLID: u16 = (1 << GROUPS) - 1;

struct Set {
    model: Mat4,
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
/// colour and depth with the samples a pixel `Graphics` says, or with one sample
/// depth alone, the colour being drawn into the target itself; remade when
/// the size
/// changes.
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
    /// made the first time one is drawn (see `post.rs`).
    post: Option<crate::post::Pictures>,
    /// Whether `depth` can be read as a texture, as reflections read it.
    readable: bool,
    /// What reflections are traced into (see `ssr.rs`), made the first
    /// time a reflecting face is in view.
    traced: Option<crate::ssr::Traced>,
    /// How many frames in a row have not wanted `post`.
    idle: u32,
}

/// How many frames in a row the pictures of the passes after the picture
/// are kept unused before they are let go: a few seconds of turning the
/// camera, so that a brick going in and out of view at a frame's edge does
/// not make them again and again, and a scene with none of those materials
/// left holds no memory for them for long.
const KEEP_UNUSED: u32 = 240;

/// A picture's size made `shrink` times smaller each way, rounded up, so
/// that stretched back it covers the whole picture.
fn shrunk(size: (u32, u32), shrink: u32) -> (u32, u32) {
    (size.0.div_ceil(shrink).max(1), size.1.div_ceil(shrink).max(1))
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
            stale: true,
            sky: SKY,
            ground: true,
            grid: 0.0,
            marks: Vec::new(),
            graphics,
            time: 0.0,
        }
    }

    /// Gives the bricks of set `id`, replacing what the set had. `seen` is
    /// what can be seen of them (`brickwright_core::faces::seen`), and `model`
    /// places the set's grid in the world. Returns how many faces the card
    /// was given.
    pub fn set_bricks(
        &mut self,
        gpu: &Gpu,
        id: u32,
        bricks: &[Brick],
        seen: &Seen,
        model: Mat4,
    ) -> usize {
        let tiles: Vec<Tile> = tiles(bricks, seen)
            .into_iter()
            .map(|tile| {
                let point = |v: [i32; 3]| Vec3::from(v.map(|v| v as f32));
                let through = tile.starts[ALL_GROUPS] > tile.starts[GROUPS];
                Tile {
                    faces: gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("tile faces"),
                        contents: bytemuck::cast_slice(&tile.faces),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    starts: tile.starts,
                    materials: tile.materials,
                    origin: point(tile.origin),
                    low: point(tile.low),
                    high: point(tile.high),
                    through: through.then(|| (point(tile.through_low), point(tile.through_high))),
                }
            })
            .collect();
        let faces = tiles.iter().map(|tile| tile.starts[ALL_GROUPS] as usize).sum();
        // A set given bricks again glows, and is cut, as it was.
        let kept = |set: &Set| (set.glow, set.layer, set.slice);
        let (glow, layer, slice) = self.sets.get(&id).map_or(Default::default(), kept);
        let materials = tiles.iter().fold(0, |bits, tile| bits | tile.materials);
        self.sets.insert(id, Set { model, glow, layer, slice, tiles, materials });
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
        self.graphics.samples > 1
    }

    /// What the picture is drawn with.
    pub fn graphics(&self) -> Graphics {
        self.graphics
    }

    /// Draws from now on as `graphics` says, which the card must be able to
    /// do (see [`Allowed::hold`]). What depends on it is made again: the
    /// pipelines, which a sample count is part of, and what is drawn into.
    pub fn set_graphics(&mut self, gpu: &Gpu, graphics: Graphics) {
        if graphics != self.graphics {
            self.fixed = Pipelines::new(gpu, self.fixed.format, graphics);
            self.graphics = graphics;
            (self.targets, self.slots, self.stale) = (None, None, true);
        }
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
    fn draw_groups(
        &self,
        pass: &mut wgpu::RenderPass,
        slot: u64,
        tile: &Tile,
        groups: u16,
        drawn: &mut Drawn,
    ) {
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
        let eye = set.model.inverse().transform_point3(eye);
        facing([0, 1, 2].map(|a| (eye[a] < tile.high[a], eye[a] > tile.low[a])))
    }

    /// Whether a tile with any of `materials` (one bit each) is in view:
    /// whether the frame needs the passes those materials have. Each tile
    /// and each set knows its materials from when its bricks were given, so
    /// no brick is looked at; and a scene with none of them anywhere looks
    /// at no tile at all, so it costs a frame nothing.
    fn in_view(&self, materials: u8, view_proj: Mat4, eye: Vec3) -> bool {
        let sets = self.sets.values().filter(|set| set.materials & materials != 0);
        sets.flat_map(|set| set.tiles.iter().map(move |tile| (set, tile))).any(|(set, tile)| {
            tile.materials & materials != 0 && self.seen_sides(set, tile, view_proj, eye) != 0
        })
    }

    /// The tiles with faces seen through that are in view, in the order
    /// they are drawn in (see [`Renderer::draw_seen_through`]): their slots,
    /// their tiles and the camera in their set's frame.
    ///
    /// This is Unreal Engine's usual translucency, which Brickadia is made
    /// with: each translucent object is sorted by the distance from the
    /// camera to the middle of its bounds and blended over the picture
    /// from back to front, with no order among its own triangles
    /// (Translucent Sort Policy, https://dev.epicgames.com/documentation/en-us/unreal-engine/rendering-settings-in-the-unreal-engine-project-settings,
    /// and https://dev.epicgames.com/documentation/unreal-engine/using-transparency-in-unreal-engine-materials).
    /// Here the object is a tile: it is what the card is given faces in,
    /// so sorting tiles costs a sort of a few numbers a frame and sends
    /// nothing again, where sorting bricks would mean writing faces anew
    /// at every move of the camera. A tile is also small, 64 microbricks,
    /// so two forms of glass side by side are in order to that size.
    fn seen_through_order(&self, camera: &Camera, view_proj: Mat4) -> Vec<(u64, &Tile, Vec3)> {
        let mut order: Vec<(f32, u64, &Tile, Vec3)> = Vec::new();
        self.each_tile(|slot, set, tile| {
            let Some((low, high)) = tile.through else { return };
            if self.skip_unseen && out_of_view(view_proj * set.model, low, high) {
                return;
            }
            let middle = set.model.transform_point3((low + high) / 2.0);
            let eye = set.model.inverse().transform_point3(camera.eye);
            order.push((middle.distance_squared(camera.eye), slot, tile, eye));
        });
        // Farthest first; ties in a fixed order, so that a frame drawn
        // again is the same.
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        order.into_iter().map(|(_, slot, tile, eye)| (slot, tile, eye)).collect()
    }

    /// Draws the faces seen through into `pass`, over the solid ones, as
    /// the game does: by ordinary blending, each tile with such faces in
    /// turn in `order` (see [`Renderer::seen_through_order`]), and in each
    /// tile its faces turned away from the camera before those turned
    /// towards it. Every material seen through is drawn this one way: each
    /// face's colour and how opaque it is come from its material's function
    /// in `materials.wgsl`.
    ///
    /// Within a tile, the faces turned away go first: through one convex
    /// brick or form the eye meets its far side behind its near side, so
    /// that form is right from any side. Bricks within one tile that are
    /// in front of one another, or a form that is hollow towards the eye,
    /// can be wrong where their faces overlap, which the game can show too.
    /// Without the two draws, a box of glass would show its far wall in
    /// front of its near one from half the ways it is seen.
    fn draw_seen_through(
        &self,
        pass: &mut wgpu::RenderPass,
        order: &[(u64, &Tile, Vec3)],
    ) -> Drawn {
        let mut drawn = Drawn { tiles: order.len() as u32, ..Drawn::default() };
        pass.set_bind_group(0, &self.fixed.globals_group, &[]);
        pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
        for &(slot, tile, eye) in order {
            let (low, high) = tile.through.expect("kept in the order");
            for (pipeline, away) in self.fixed.see_through.iter().zip([true, false]) {
                // A side looking down an axis is turned away from an eye
                // beyond it: the low sides from above their own planes,
                // the high sides from below theirs. It is turned towards
                // the eye as the solid faces' sides are (see `seen_sides`).
                let sides = match (self.skip_unseen, away) {
                    (false, _) => u8::MAX,
                    (true, true) => facing([0, 1, 2].map(|a| (eye[a] > low[a], eye[a] < high[a]))),
                    (true, false) => facing([0, 1, 2].map(|a| (eye[a] < high[a], eye[a] > low[a]))),
                };
                pass.set_pipeline(pipeline);
                let groups = (sides as u16 & SOLID) << GROUPS;
                self.draw_groups(pass, slot, tile, groups, &mut drawn);
            }
        }
        drawn
    }

    /// Draws one frame from `camera` into `target`, a picture of `size`
    /// pixels in the format the renderer was made for.
    ///
    /// The passes, each only where it is needed: the shadow map; the solid
    /// faces and the ground; where a metal face is in view, its reflections
    /// traced and drawn over a copy of that picture; then what goes over
    /// everything solid, the faces seen through and the marks. The faces
    /// seen through come after the reflections, so a metal face in front of
    /// glass is drawn under it and never covers it; and as they write no
    /// depth, metal does not mirror them either.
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
        // The scene's own size: the picture's, or smaller in software.
        let inner = shrunk(size, self.graphics.shrink);
        (globals[57], globals[58]) = (inner.0 as f32, inner.1 as f32);
        // The share of the minute the moving looks repeat in.
        globals[60] = self.time.rem_euclid(MOVES_EVERY) / MOVES_EVERY;
        let eye = camera.eye;
        let reflecting = brick::having(|look| look.reflects);
        let reflect = self.in_view(reflecting, view_proj, eye);
        // A mark's width is in pixels of the scene, which a smaller scene
        // stretches: it is drawn as many fewer, to be as wide as asked.
        let mut marks = std::mem::take(&mut self.marks);
        marks.iter_mut().for_each(|mark| mark[3] /= self.graphics.shrink as f32);
        gpu.queue.write_buffer(&self.fixed.globals, 0, bytemuck::cast_slice(&globals));

        let depth_pass = |view, clear| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        };
        if remake_shadows && self.graphics.shadows {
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
                let d = set.model.inverse().transform_vector3(to_sun);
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
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: inner.0,
                        height: inner.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                });
                texture.create_view(&Default::default())
            };
            let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
            let samples = self.fixed.samples;
            let colour = (samples > 1).then(|| view("samples", self.fixed.format, samples, drawn));
            let smaller = (inner != size).then(|| {
                let usage = drawn | wgpu::TextureUsages::TEXTURE_BINDING;
                let scene = view("smaller scene", self.fixed.format, 1, usage);
                let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("upscale"),
                    layout: &self.fixed.upscale_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&scene),
                    }],
                });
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
                post: None,
                traced: None,
                idle: 0,
            });
        }
        let targets = self.targets.as_mut().expect("made above");
        // The pictures the passes after draw into are made the first time
        // they are wanted, and let go once they have not been for a while.
        targets.idle = if reflect { 0 } else { targets.idle.saturating_add(1) };
        if targets.idle > KEEP_UNUSED {
            (targets.post, targets.traced) = (None, None);
        }
        if reflect && targets.post.is_none() {
            targets.post = Some(self.fixed.post.pictures(&gpu.device, self.fixed.format, inner));
        }
        if reflect && targets.traced.is_none() {
            let picture = &targets.post.as_ref().expect("made above").picture;
            let traced = self.fixed.ssr.traced(&gpu.device, picture, &targets.depth, inner);
            targets.traced = Some(traced);
        }
        let targets = self.targets.as_ref().expect("made above");
        // Where the scene ends up: the picture, or the smaller scene.
        let scene = targets.smaller.as_ref().map_or(target, |(scene, _)| scene);
        // Where the solid faces are drawn: there, or first into a picture
        // that the reflections are drawn from.
        let pictures = targets.post.as_ref().filter(|_| reflect);
        let solid_into = pictures.map_or(scene, |pictures| &pictures.picture);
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
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.colour.as_ref().unwrap_or(solid_into),
                resolve_target: targets.colour.as_ref().map(|_| solid_into),
                ..into_scene(wgpu::LoadOp::Clear(self.sky), false)
            })],
            depth_stencil_attachment: Some(depth_pass(&targets.depth, 0.0)),
            ..Default::default()
        });
        pass.set_pipeline(&self.fixed.lit);
        pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
        let solid =
            self.draw_tiles(&mut pass, |set, tile| self.seen_sides(set, tile, view_proj, eye));
        // After the bricks, so that it is worked out only where no brick
        // is in front of it. Seen from above it is solid, and glass on it
        // is laid over it; seen from beneath it is seen through itself,
        // and is nearer than anything on it, so it is laid over the glass.
        let beneath = camera.eye.z < 0.0;
        let ground = |pass: &mut wgpu::RenderPass| {
            if self.ground {
                pass.set_pipeline(&self.fixed.ground[beneath as usize]);
                pass.set_bind_group(0, &self.fixed.globals_group, &[]);
                // Unread, but in its layout (see the ground's in `pipelines.rs`).
                let slots = self.slots.as_ref().expect("made with the first frame");
                pass.set_bind_group(1, &slots.group, &[0]);
                pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
                pass.draw(0..3, 0..1);
            }
        };
        if !beneath {
            ground(&mut pass);
        }
        // What goes over everything solid: the faces seen through, the
        // ground seen from beneath, and the marks.
        let order = self.seen_through_order(camera, view_proj);
        let over = !order.is_empty() || beneath && self.ground || !marks.is_empty();
        let draw_over = |pass: &mut wgpu::RenderPass| {
            let through = self.draw_seen_through(pass, &order);
            if beneath {
                ground(pass);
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
            through
        };
        let mut through = Drawn::default();
        if pictures.is_none() {
            through = draw_over(&mut pass);
        }
        drop(pass);
        if let Some(pictures) = pictures {
            // Only faces that reflect, in view, are drawn again.
            let sides = |set: &Set, tile: &Tile| match tile.materials & reflecting {
                0 => 0,
                _ => self.seen_sides(set, tile, view_proj, eye),
            };
            let traced = targets.traced.as_ref().expect("made with the pictures");
            let ssr = &self.fixed.ssr;
            let mut pass = ssr.trace_pass(encoder, traced, &self.fixed.shadow_group);
            self.draw_tiles(&mut pass, sides);
            drop(pass);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reflections"),
                color_attachments: &[Some(into_scene(wgpu::LoadOp::Clear(self.sky), over))],
                ..Default::default()
            });
            self.fixed.post.copy(&mut pass, pictures);
            pass.set_pipeline(&ssr.shade);
            pass.set_bind_group(2, &self.fixed.shadow_group, &[]);
            pass.set_bind_group(3, &traced.shade_group, &[]);
            self.draw_tiles(&mut pass, sides);
            drop(pass);
            if over {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("over"),
                    color_attachments: &[Some(into_scene(wgpu::LoadOp::Load, false))],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &targets.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                through = draw_over(&mut pass);
            }
        }
        // A smaller scene is stretched over the picture.
        if let Some((_, group)) = &targets.smaller {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.sky),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.fixed.upscale);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        solid + through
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
        red_cube_shrunk(gpu, samples, 1)
    }

    /// The same, with the scene drawn `shrink` times smaller each way and
    /// stretched over the picture.
    fn red_cube_shrunk(gpu: &Gpu, samples: u32, shrink: u32) -> Vec<u8> {
        let graphics = Graphics { samples, shrink, shadows: true };
        let mut renderer = Renderer::with(gpu, Offscreen::FORMAT, graphics);
        let brick = Brick {
            min: [-5; 3],
            ext: [10; 3],
            shape: 0xff,
            material: 0,
            colour: [220, 20, 20, 255],
        };
        renderer.set_bricks(gpu, 0, &[brick], &Seen::every_side(&[brick]), Mat4::IDENTITY);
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
        let (smooth, plain) = (red_cube(&gpu, 4), red_cube(&gpu, 1));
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
        let gpu = warp();
        assert!(gpu.software(), "{} is the processor", gpu.name);
        // As a computer with no card draws: one sample a pixel. The scene
        // drawn smaller and stretched is drawn too, as the menu offers it.
        let renderer = Renderer::new(&gpu, Offscreen::FORMAT);
        let best = Graphics { samples: 1, shrink: 1, shadows: false };
        assert_eq!(renderer.graphics(), best, "no shadows on DirectX 12 yet");
        assert!(red(middle(&red_cube_shrunk(&gpu, 1, 2))), "{}", gpu.name);
    }

    /// Every sample count the Graphics menu offers can be drawn with, in a
    /// window's format and a picture's. Windows' software renderer once
    /// offered 8, which its card can do but the device had not been opened
    /// for, and the program stopped at the first frame. Every material's
    /// passes are drawn too, with a mark over them, from above and from
    /// beneath the ground, and a scene drawn smaller and stretched.
    #[test]
    fn every_sample_count_offered_can_be_drawn() {
        let mut cards = vec![pollster::block_on(Gpu::hidden(false)).expect("a graphics card")];
        #[cfg(windows)]
        cards.push(warp());
        // A brick of every material, so that every pass a material has is
        // drawn: the reflections, and the faces seen through after them.
        let bricks: Vec<Brick> = (0..brick::MATERIALS as u8)
            .map(|material| Brick {
                min: [material as i32 * 4 - 12, -2, -2],
                ext: [3, 4, 4],
                shape: 0xff,
                material,
                colour: [200, 120, 40, 127],
            })
            .collect();
        let seen = brickwright_core::faces::seen(&bricks);
        for gpu in &cards {
            for format in [wgpu::TextureFormat::Bgra8UnormSrgb, Offscreen::FORMAT] {
                let counts = Allowed::of(gpu, format).samples;
                for (samples, shrink) in counts.iter().map(|&n| (n, 1)).chain([(1, 2)]) {
                    for pitch in [0.4, -0.4] {
                        let graphics = Graphics { samples, shrink, shadows: false };
                        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
                        let mut renderer = Renderer::with(gpu, format, graphics);
                        renderer.set_bricks(gpu, 0, &bricks, &seen, Mat4::IDENTITY);
                        renderer.marks.push(line(Vec3::ZERO, Vec3::X * 9.0, 2.0, [255, 0, 0]));
                        let target = Offscreen::of(gpu, format, SIZE);
                        let mut encoder = gpu.device.create_command_encoder(&Default::default());
                        let camera = Camera::orbit(Vec3::ZERO, 0.5, pitch, 40.0);
                        renderer.draw(gpu, &mut encoder, &target.view, SIZE, &camera);
                        gpu.queue.submit([encoder.finish()]);
                        let error = pollster::block_on(scope.pop());
                        let at = format!("{} {format:?} {samples} {shrink} {pitch}", gpu.name);
                        assert!(error.is_none(), "{at}: {error:?}");
                    }
                }
            }
        }
    }
    /// Windows' own software renderer, as a computer with no card has it.
    #[cfg(windows)]
    fn warp() -> Gpu {
        let instance = crate::gpu::instance(wgpu::Backends::DX12);
        let way = crate::gpu::way(wgpu::Backends::DX12, true, false);
        let open =
            crate::gpu::Gpu::open(&instance, None, way.giving_up(&[crate::Fallback::Software]));
        pollster::block_on(open).expect("Windows has a software renderer")
    }

    /// A scene drawn smaller covers the whole picture when it is stretched,
    /// however the picture's sides divide: it is the same picture, coarser.
    #[test]
    fn a_smaller_scene_stretched_is_the_same_picture() {
        assert_eq!(shrunk((1600, 900), 2), (800, 450));
        assert_eq!(shrunk((1601, 901), 2), (801, 451), "rounded up, to cover the last pixel");
        assert_eq!(shrunk((1, 1), 2), (1, 1));
        let gpu = pollster::block_on(Gpu::hidden(false)).expect("these tests need a graphics card");
        let (whole, stretched) = (red_cube_shrunk(&gpu, 1, 1), red_cube_shrunk(&gpu, 1, 2));
        assert!(red(middle(&stretched)));
        // Away from the cube's edges, every pixel is as it was: the sky in
        // the corners, the cube in the middle.
        let pixel = |picture: &[u8], x: u32, y: u32| {
            let at = 4 * (y * SIZE.0 + x) as usize;
            [picture[at], picture[at + 1], picture[at + 2]]
        };
        for (x, y) in [(2, 2), (SIZE.0 - 3, SIZE.1 - 3), (SIZE.0 / 2, SIZE.1 / 2)] {
            let (a, b) = (pixel(&whole, x, y), pixel(&stretched, x, y));
            assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3), "{x},{y}: {a:?} {b:?}");
        }
    }

    /// How long a frame takes in Windows' software renderer, at the usual
    /// window's size, for one cube, a large sphere and a large ring, with
    /// the scene at full size and at half. A measurement, run by hand:
    /// `cargo test --release -p brickwright-render software_frames --
    /// --ignored --nocapture`. It fails above 40 ms a frame, far over what
    /// it takes (7 to 11 ms at full size here, 4 to 6 at half), to catch a
    /// change that makes software drawing as slow again as it was (50 ms
    /// for one cube with four samples, and 134 ms with a filtered stretch).
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn software_frames_are_quick() {
        use brickwright_core::form::{Form, UNPAINTED};
        let gpu = warp();
        let size = (1600, 900);
        let target = Offscreen::new(&gpu, size);
        let mut sphere = Form::new("sphere").unwrap();
        (0..3).for_each(|axis| sphere.set(axis, 160));
        let mut ring = Form::new("circle").unwrap();
        ring.set(0, 200);
        let scenes = [("cube", Form::new("cube").unwrap()), ("sphere", sphere), ("ring", ring)];
        for ((name, form), shrink) in scenes.iter().flat_map(|s| [(s, 1), (s, 2)]) {
            let bricks = form.bricks(UNPAINTED);
            let seen = brickwright_core::faces::seen(&bricks);
            let graphics = Graphics { samples: 1, shrink, shadows: false };
            let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
            renderer.set_bricks(&gpu, 0, &bricks, &seen, Mat4::IDENTITY);
            let (low, high) = renderer.bounds().expect("bricks");
            let mut times: Vec<f64> = (0..40)
                .map(|frame| {
                    let turn = frame as f32 * 0.05;
                    let reach = (high - low).length().max(20.0);
                    let camera = Camera::orbit((low + high) / 2.0, turn, 0.5, 1.6 * reach);
                    let start = std::time::Instant::now();
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    renderer.draw(&gpu, &mut encoder, &target.view, size, &camera);
                    let sent = gpu.queue.submit([encoder.finish()]);
                    let wait = wgpu::PollType::Wait { submission_index: Some(sent), timeout: None };
                    gpu.device.poll(wait).expect("the frame is finished");
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            let median = times[times.len() / 2];
            println!("{name}, 1/{shrink}: {} bricks, median {median:.1} ms a frame", bricks.len());
            assert!(median < 40.0, "{name}: {median:.1} ms a frame in software");
        }
    }
}
