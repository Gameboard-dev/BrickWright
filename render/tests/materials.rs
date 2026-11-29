//! Each material's look, checked by its pictures, drawn with no window.
//! These tests need a graphics card.

mod common;

use brickwright_core::brick::{GLOW, HOLOGRAM, METALLIC, PLASTIC};
use brickwright_core::faces::seen;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Camera, Gpu, Graphics, Offscreen, Renderer, MOVES_EVERY};
use common::*;

/// What these tests draw with: [`lit`], with plastic's sheen as `sheen`
/// says.
fn graphics(gpu: &Gpu, sheen: bool) -> Graphics {
    Graphics { sheen, ..lit(gpu) }
}

/// A renderer holding `bricks`, drawing as [`graphics`] says.
fn holding_as(gpu: &Gpu, bricks: &[Brick], graphics: Graphics) -> Renderer {
    let mut renderer = Renderer::with(gpu, Offscreen::FORMAT, graphics);
    renderer.set_bricks(gpu, 0, bricks, &seen(bricks), Mat4::IDENTITY);
    renderer
}

/// A renderer holding `bricks`, with plastic's sheen.
fn holding(gpu: &Gpu, bricks: &[Brick]) -> Renderer {
    holding_as(gpu, bricks, graphics(gpu, true))
}

/// A cube 10 across standing on a grey floor, with a slab high over it on
/// the sun's side whose shadow falls over half of the cube's top: x below
/// about 0 is in shadow, x above it in the sun.
fn shadowed(cube_of: impl Fn(Brick) -> Brick) -> Vec<Brick> {
    let floor = cube([-60, -60, 0], [120, 120, 1], [120, 120, 125]);
    let roof = cube([3, -20, 30], [6, 16, 2], [120, 120, 125]);
    vec![floor, roof, cube_of(cube([-5, -5, 1], [10, 10, 10], [40, 200, 90]))]
}

/// Seen from the side away from the slab, so that the cube's top and two
/// of its sides show.
fn beside() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 6.0), 2.3, 0.5, 60.0)
}

/// Points on the cube: on its top in shadow and in the sun, on its two
/// sides that are seen, and on the top a fifth of a microbrick from an
/// edge, where the line round a face is drawn.
const IN_SHADOW: Vec3 = Vec3::new(-3.0, 0.0, 11.0);
const IN_SUN: Vec3 = Vec3::new(3.0, 0.0, 11.0);
const SIDES: [Vec3; 2] = [Vec3::new(-5.0, 0.0, 6.0), Vec3::new(0.0, 5.0, 6.0)];
const NEAR_EDGE: Vec3 = Vec3::new(-4.8, 2.0, 11.0);

/// A glowing face shows its own colour wherever it is and however it
/// faces: in the sun and in shadow, on top and on its sides, and on the
/// line round the face as in its middle. Plastic, in the same place,
/// differs at each of those points, which shows that the points are where
/// the test means them to be.
#[test]
fn a_glowing_face_is_its_own_colour_in_sun_and_shadow_and_on_every_side() {
    let gpu = gpu();
    let camera = beside();
    let points = [IN_SHADOW, IN_SUN, SIDES[0], SIDES[1], NEAR_EDGE];
    let colours = |material, intensity| {
        let bricks = shadowed(|brick| made_of(brick, material, intensity));
        let picture = draw(&gpu, &mut holding(&gpu, &bricks), &camera);
        points.map(|point| colour_at(&picture, &camera, point))
    };
    let plastic = colours(PLASTIC, 0);
    let darker = |a: [u8; 3], b: [u8; 3]| brightness(a) + 30 < brightness(b);
    assert!(darker(plastic[0], plastic[1]), "plastic is darker in shadow: {plastic:?}");
    assert!(darker(plastic[4], plastic[1]), "plastic has its line near the edge: {plastic:?}");
    assert!(darker(plastic[2], plastic[1]), "plastic's side is darker: {plastic:?}");
    for intensity in [0, 1, 5, 10] {
        let glow = colours(GLOW, intensity);
        for (point, colour) in points.iter().zip(glow) {
            assert!(apart(colour, glow[1]) <= 2, "glow {intensity} at {point}: {glow:?}");
        }
    }
}

/// A white brick glows as the game's does: a flat pale grey at 0, about
/// 206 of 255 in each channel, and flat white at 5 (the user's screenshots
/// of a white sphere in the game, 2026-11-29).
#[test]
fn a_white_brick_glows_as_in_the_game() {
    let gpu = gpu();
    let camera = beside();
    let white = |intensity| {
        let bricks = shadowed(|brick| {
            made_of(Brick { colour: [255, 255, 255, 255], ..brick }, GLOW, intensity)
        });
        let picture = draw(&gpu, &mut holding(&gpu, &bricks), &camera);
        colour_at(&picture, &camera, IN_SUN)
    };
    let (dim, bright) = (white(0), white(5));
    assert!(dim.iter().all(|c| c.abs_diff(206) <= 6), "glow 0: {dim:?}");
    assert!(bright.iter().all(|&c| c >= 250), "glow 5: {bright:?}");
}

/// The higher the slider, the brighter the face.
#[test]
fn a_brick_glows_brighter_the_higher_its_slider() {
    let gpu = gpu();
    let camera = beside();
    let mut last = 0;
    for intensity in [0, 1, 5, 10] {
        let bricks = shadowed(|brick| made_of(brick, GLOW, intensity));
        let picture = draw(&gpu, &mut holding(&gpu, &bricks), &camera);
        let now = brightness(colour_at(&picture, &camera, IN_SUN));
        assert!(now > last, "glow {intensity}: {now}, after {last}");
        last = now;
    }
}

/// Slabs of plastic of 64 paints, every mix of four levels of red, green
/// and blue, in rows of 8, each 8 microbricks across and 1 high, with a
/// gap of 2 between, and the points in the middles of their tops.
fn paints() -> Vec<(Brick, Vec3)> {
    const LEVELS: [u8; 4] = [30, 100, 170, 240];
    let mut slabs = Vec::new();
    for i in 0..64usize {
        let paint = [LEVELS[i % 4], LEVELS[i / 4 % 4], LEVELS[i / 16]];
        let at = [(i % 8) as i32 * 10 - 40, (i / 8) as i32 * 10 - 40];
        let slab = cube([at[0], at[1], 0], [8, 8, 1], paint);
        slabs.push((slab, Vec3::new(at[0] as f32 + 4.0, at[1] as f32 + 4.0, 1.0)));
    }
    slabs
}

/// Plastic keeps its colour where it faces the light: seen from the sun's
/// side, as a face the sun lights is mostly seen, the middle of each slab's
/// top is no further from its paint, in any channel, than the same top
/// drawn matt is, give or take a few levels, for every paint. Its sheen is
/// light its surface reflects, uncoloured, and its colour gives only the
/// light the surface does not reflect, so the sheen neither washes the
/// colour out nor tints it. The matt top is the same top drawn with the
/// sheen turned off; it differs from the paint by up to 26
/// levels itself, as the tone curve brightens the middle levels and
/// darkens the darkest. The sun's highlight is the exception, and from the
/// sun's side it is not seen.
#[test]
fn plastic_facing_the_sun_keeps_its_colour() {
    let gpu = gpu();
    let slabs = paints();
    let bricks: Vec<Brick> = slabs.iter().map(|(slab, _)| *slab).collect();
    let eye = brickwright_render::Sun::default().to_sun * 160.0;
    let camera = Camera { eye, target: Vec3::ZERO, up: Vec3::Z, fov: Camera::FOV };
    let [card_picture, matt_picture] = [true, false]
        .map(|sheen| draw(&gpu, &mut holding_as(&gpu, &bricks, graphics(&gpu, sheen)), &camera));
    for (slab, middle) in &slabs {
        let paint = [slab.colour[0], slab.colour[1], slab.colour[2]];
        let shown = colour_at(&card_picture, &camera, *middle);
        let matt = colour_at(&matt_picture, &camera, *middle);
        let (off, matt_off) = (apart(shown, paint), apart(matt, paint));
        assert!(off <= matt_off + 6, "paint {paint:?} shows as {shown:?}, matt as {matt:?}");
    }
}
/// What the sun does not light, the sky and the ground round the build do,
/// by which way a face looks: a white cube floating in the air, seen from
/// below on the side away from the sun, has its underside darker than its
/// sides, which look at the sky as much as the ground, and still far from
/// black.
#[test]
fn the_sky_lights_every_face_and_an_underside_is_not_black() {
    let gpu = gpu();
    let cube = cube([-10, -10, 20], [20, 20, 20], [255, 255, 255]);
    let mut renderer = holding(&gpu, &[cube]);
    renderer.ground = false;
    let eye = Vec3::new(-60.0, 60.0, 0.0);
    let camera = Camera { eye, target: Vec3::new(0.0, 0.0, 30.0), up: Vec3::Z, fov: Camera::FOV };
    let picture = draw(&gpu, &mut renderer, &camera);
    let under = colour_at(&picture, &camera, Vec3::new(0.0, 0.0, 20.0));
    for side in [Vec3::new(-10.0, 0.0, 30.0), Vec3::new(0.0, 10.0, 30.0)] {
        let side = colour_at(&picture, &camera, side);
        assert!(brightness(under) + 30 < brightness(side), "under {under:?}, side {side:?}");
    }
    assert!(under.iter().all(|&c| c >= 60), "the underside is not black: {under:?}");
}

/// Plastic has a sheen: where a flat top mirrors the sun into the eye it is
/// brighter than elsewhere on it, and that spot is lighter in every
/// channel, the sun's light being near white. The line round the face
/// stays dark across it.
#[test]
fn plastic_shows_the_suns_highlight() {
    let gpu = gpu();
    let floor = cube([-200, -200, 0], [400, 400, 1], [150, 40, 40]);
    let spot = Vec3::new(0.0, 0.0, 1.0);
    // Seen along the sun's direction mirrored in the top.
    let sun = brickwright_render::Sun::default().to_sun;
    let eye = spot + Vec3::new(-sun.x, -sun.y, sun.z) * 60.0;
    let camera = Camera { eye, target: spot, up: Vec3::Z, fov: Camera::FOV };
    let picture = draw(&gpu, &mut holding(&gpu, &[floor]), &camera);
    let highlight = colour_at(&picture, &camera, spot);
    // As far off to one side, where the sun is not mirrored.
    let aside = colour_at(&picture, &camera, spot + Vec3::new(sun.y, -sun.x, 0.0) * 15.0);
    assert!(brightness(highlight) > brightness(aside) + 30, "{highlight:?} beside {aside:?}");
    assert!((0..3).all(|c| highlight[c] > aside[c]), "{highlight:?} beside {aside:?}");
}

/// A mirror floor, white, with a red cube standing on it at `at`, seen
/// from above and in front: where the floor mirrors the cube's middle.
fn mirror_floor(intensity: u8, at: [i32; 2]) -> Vec<Brick> {
    let floor = made_of(cube([-80, -80, 0], [160, 160, 1], [230, 230, 230]), METALLIC, intensity);
    vec![floor, cube([at[0], at[1], 1], [10, 10, 10], [220, 20, 20])]
}

/// Looking at the cube's place from the side, low, so that its mirror
/// image lies on the floor in front of it.
fn before_the_mirror() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 4.0), -1.4, 0.35, 70.0)
}

/// Where the floor shows the mirror image of the cube's middle: the point
/// as far under the floor's top as the middle is over it.
const MIRRORED: Vec3 = Vec3::new(0.0, 0.0, -3.0);

/// A metal floor at 0 mirrors a red cube where its reflection falls, and
/// not once the cube is moved away; at 10 it reflects no picture at all.
/// The same on Windows' software renderer, which takes fewer steps.
#[test]
fn a_mirror_floor_reflects_a_red_cube_where_its_reflection_falls() {
    let mut cards = vec![gpu()];
    #[cfg(windows)]
    cards.push(software());
    let camera = before_the_mirror();
    for gpu in &cards {
        let seen = |intensity, at| {
            let picture = draw(gpu, &mut holding(gpu, &mirror_floor(intensity, at)), &camera);
            colour_at(&picture, &camera, MIRRORED)
        };
        let mirrored = seen(0, [-5, -5]);
        assert!(reddish(mirrored), "{}: the floor mirrors the cube: {mirrored:?}", gpu.name);
        let moved = seen(0, [40, 50]);
        assert!(!reddish(moved), "{}: moved away: {moved:?}", gpu.name);
        let rough = seen(10, [-5, -5]);
        assert!(!reddish(rough), "{}: metal at 10 reflects nothing: {rough:?}", gpu.name);
    }
}

/// Plastic beside metal is drawn as it is beside plastic: the passes that
/// draw the reflections copy every other pixel as it was. (The other cube
/// is there in both, since the shadow map is fitted to every brick.)
#[test]
fn plastic_beside_metal_is_unchanged() {
    let gpu = gpu();
    let camera = Camera::orbit(Vec3::ZERO, 0.6, 0.5, 90.0);
    let plastic = cube([-5, -5, -5], [10, 10, 10], [40, 160, 220]);
    let other = cube([30, -40, -5], [10, 10, 10], [200, 200, 200]);
    let metal = made_of(other, METALLIC, 0);
    let mut alone = holding(&gpu, &[plastic]);
    alone.set_bricks(&gpu, 1, &[other], &seen(&[other]), Mat4::IDENTITY);
    let mut beside = holding(&gpu, &[plastic]);
    beside.set_bricks(&gpu, 1, &[metal], &seen(&[metal]), Mat4::IDENTITY);
    let (alone, beside) = (draw(&gpu, &mut alone, &camera), draw(&gpu, &mut beside, &camera));
    // Round the plastic cube's middle, away from the metal one and from
    // where its shadow could fall.
    let (cx, cy) = seen_at(&camera, Vec3::ZERO);
    for y in cy - 15..cy + 15 {
        for x in cx - 15..cx + 15 {
            assert_eq!(pixel(&alone, x, y), pixel(&beside, x, y), "at {x}, {y}");
        }
    }
    assert!(alone != beside, "the metal cube is drawn");
}

/// A hologram wall 40 wide and 40 high, one thick, standing across the view
/// at y 0, with a red plastic cube behind it, seen square on from the
/// front at its middle's height. No ground, and a black sky, so that only
/// the wall and the cube give colour.
fn hologram_wall(intensity: u8, time: f32, gpu: &Gpu) -> Vec<u8> {
    let wall = made_of(cube([-20, 0, 0], [40, 1, 40], [240, 240, 240]), HOLOGRAM, intensity);
    let behind = cube([-6, 10, 14], [12, 12, 12], [220, 20, 20]);
    let mut renderer = holding(gpu, &[wall, behind]);
    (renderer.ground, renderer.sky, renderer.time) = (false, wgpu_black(), time);
    draw(gpu, &mut renderer, &facing_the_wall())
}

fn facing_the_wall() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 20.0), -std::f32::consts::FRAC_PI_2, 0.0, 70.0)
}

fn wgpu_black() -> brickwright_render::wgpu::Color {
    brickwright_render::wgpu::Color::BLACK
}

/// The colours along a level line of the wall at `z`, and up a line at
/// `x`, between its middle part's ends.
fn across_and_up(picture: &[u8], z: f32, x: f32) -> (Vec<[u8; 3]>, Vec<[u8; 3]>) {
    let camera = facing_the_wall();
    let across = (-12..=12).map(|x| colour_at(picture, &camera, Vec3::new(x as f32, -1.0, z)));
    let up = (4..=36).map(|z| colour_at(picture, &camera, Vec3::new(x, -1.0, z as f32)));
    (across.collect(), up.collect())
}

fn spread(colours: &[[u8; 3]]) -> u32 {
    let light: Vec<u32> = colours.iter().map(|&c| brightness(c)).collect();
    light.iter().max().unwrap() - light.iter().min().unwrap()
}

/// A hologram's bands are level: along a level line of a flat wall the
/// colour stays the same, and up the wall it changes from band to gap.
#[test]
fn a_holograms_bands_run_level() {
    let gpu = gpu();
    let picture = hologram_wall(5, 0.0, &gpu);
    // Off to the side of the red cube behind, which would show through.
    let (across, up) = across_and_up(&picture, 30.0, 15.0);
    assert!(spread(&across) <= 6, "along a level line: {across:?}");
    assert!(spread(&up) >= 40, "up the wall: {up:?}");
}

/// The bands move with time, the same time draws the same picture, and
/// time that has gone round the minute they repeat in draws it again.
#[test]
fn a_holograms_bands_move_with_time_and_only_with_time() {
    let gpu = gpu();
    let at = |time| hologram_wall(5, time, &gpu);
    assert!(at(1.0) == at(1.0), "the same at the same time");
    assert!(at(0.0) != at(2.0), "the bands move");
    assert!(at(3.0) == at(3.0 + MOVES_EVERY), "time is taken round the minute");
    // Each stripe moves a whole number of times in the minute, so where it
    // starts again nothing jumps: a thousandth of a second before it, the
    // picture is the one at 0 but for a few steps at the stripes' smoothed
    // edges, which a whole stripe's jump would far pass.
    let (end, start) = (at(MOVES_EVERY - 0.001), at(0.0));
    let jump = end.iter().zip(&start).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(jump <= Some(8), "no jump where the minute starts again: {jump:?}");
}

/// What is behind a hologram shows through it, more the fainter it is: the
/// red cube behind the wall is redder through a hologram at 0 than at 10.
#[test]
fn a_hologram_is_seen_through_and_fainter_at_0_than_at_10() {
    let gpu = gpu();
    let camera = facing_the_wall();
    let red = |intensity| {
        let rgb =
            colour_at(&hologram_wall(intensity, 0.0, &gpu), &camera, Vec3::new(0.0, -1.0, 20.0));
        rgb[0] as i32 - (rgb[1] as i32 + rgb[2] as i32) / 2
    };
    let (faint, opaque) = (red(0), red(10));
    assert!(faint > 60, "the cube shows through at 0: {faint}");
    assert!(faint > opaque + 30, "fainter at 0 ({faint}) than at 10 ({opaque})");
}

/// A hologram casts no shadow: a floor under a hologram slab is lit as
/// under nothing, where under a plastic slab it is in shadow.
#[test]
fn a_hologram_casts_no_shadow() {
    let gpu = gpu();
    let camera = Camera::orbit(Vec3::ZERO, 0.3, 1.2, 150.0);
    let floor = cube([-60, -60, 0], [120, 120, 1], [255, 255, 255]);
    // The slab's shadow on the floor lies 30 times the sun's slant away
    // from the point under its middle (see `picture.rs`).
    let sun = brickwright_render::Sun::default().to_sun;
    let shadow = Vec3::new(0.0, 0.0, 1.0) - sun * (30.0 / sun.z) * Vec3::new(1.0, 1.0, 0.0);
    let floor_at = |slab: Option<u8>| {
        let mut bricks = vec![floor];
        if let Some(material) = slab {
            bricks.push(made_of(cube([-10, -10, 30], [20, 20, 2], [90, 90, 90]), material, 5));
        }
        brightness(colour_at(&draw(&gpu, &mut holding(&gpu, &bricks), &camera), &camera, shadow))
    };
    let (open, plastic, hologram) =
        (floor_at(None), floor_at(Some(PLASTIC)), floor_at(Some(HOLOGRAM)));
    assert!(plastic * 100 < open * 87, "the plastic slab shadows the floor: {plastic} {open}");
    assert!(hologram.abs_diff(open) <= 3, "the hologram does not: {hologram} {open}");
}

/// Frames are wanted over time only while a hologram is drawn: a frame
/// with one in view says something moves, and one with it out of view, or
/// with plastic only, does not.
#[test]
fn only_a_hologram_in_view_wants_frames_over_time() {
    let gpu = gpu();
    let moving = |material, away: bool| {
        let brick = made_of(cube([-5, -5, -5], [10, 10, 10], [200, 200, 200]), material, 5);
        let mut renderer = holding(&gpu, &[brick]);
        let towards = Camera::orbit(Vec3::ZERO, 0.5, 0.4, 60.0);
        // From the same place, looking the other way.
        let from = Camera { target: towards.eye * 2.0, ..towards };
        let camera = if away { from } else { towards };
        let target = Offscreen::new(&gpu, SIZE);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let drawn = renderer.draw(&gpu, &mut encoder, &target.view, SIZE, &camera);
        gpu.queue.submit([encoder.finish()]);
        drawn.moving()
    };
    assert!(moving(HOLOGRAM, false), "a hologram in view moves");
    assert!(!moving(HOLOGRAM, true), "out of view, it does not");
    assert!(!moving(PLASTIC, false), "plastic does not");
}
