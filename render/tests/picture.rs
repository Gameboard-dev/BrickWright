//! The renderer checked by its pictures, drawn with no window. These tests
//! need a graphics card.

mod common;

use brickwright_core::brick::faces::{seen, Seen};
use brickwright_core::brick::shape::shape;
use brickwright_core::brick::{GLASS, PLASTIC, TRANSLUCENT_PLASTIC};
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Camera, Gpu, Offscreen, Renderer, Shadows, Sun};
use common::*;

/// The picture of `bricks` from `camera`, as rows of RGBA.
fn picture(gpu: &Gpu, bricks: &[Brick], seen: &Seen, camera: &Camera, skip_unseen: bool) -> Vec<u8> {
    let mut renderer = renderer(gpu);
    renderer.skip_unseen = skip_unseen;
    renderer.set_bricks(gpu, 0, bricks, seen, Mat4::IDENTITY);
    draw(gpu, &mut renderer, camera)
}

/// Every shape in every pose, stretched, beside a solid block and two large
/// bricks, spread over several tiles on both sides of zero.
fn every_shape() -> Vec<Brick> {
    let mut bricks = Vec::new();
    let masks = (0..=255u8).filter(|&m| shape(m).is_some());
    for (i, mask) in masks.enumerate() {
        let (i, tint) = (i as i32, (i * 2) as u8);
        let min = [i % 12 * 9 - 60, i / 12 * 9 - 50, 5 + i % 3];
        let ext = [3 + (i % 4) as u16, 5, 2 + (i % 5) as u16];
        bricks.push(Brick { min, ext, shape: mask, material: 0, colour: [200, tint, 255 - tint, 255] });
        // A plinth under each shape. Its top is hidden only under a shape
        // whose underside is whole; under a triangle it must still be seen.
        bricks.push(cube([min[0], min[1], min[2] - 1], [ext[0], ext[1], 1], [250, 240, 60]));
    }
    for i in 0..216 {
        bricks.push(cube([70 + i % 6, -20 + i / 6 % 6, 3 + i / 36], [1; 3], [90, 160, 90]));
    }
    bricks.push(cube([-90, -80, 0], [200, 160, 3], [120, 120, 130]));
    bricks.push(cube([-30, 70, 3], [90, 4, 30], [180, 140, 100]));
    bricks
}

/// Hiding covered sides, skipping tiles out of view and skipping sides that
/// face away are all meant to change nothing that can be seen. So the
/// picture with all three must equal the picture with every face of every
/// brick drawn. The same holds of bricks seen through, whose sides turned
/// away from the eye are drawn too, and are skipped by other rules.
#[test]
fn skipping_what_cannot_be_seen_changes_no_pixel() {
    let gpu = gpu();
    for bricks in [every_shape(), glass_shapes()] {
        skipping_changes_no_pixel(&gpu, &bricks);
    }
}

/// Every shape in every pose, of Glass at transparency 5, apart from each
/// other, over several tiles.
fn glass_shapes() -> Vec<Brick> {
    let masks = (0..=255u8).filter(|&m| shape(m).is_some());
    let place = |i: i32| [i % 12 * 11 - 60, i / 12 * 11 - 50, 3 + i % 4 * 9];
    let glass = |(i, mask): (usize, u8)| Brick {
        shape: mask,
        material: GLASS,
        ..cube(place(i as i32), [4 + (i % 3) as u16, 6, 3 + (i % 5) as u16], [200, 90, 60])
    };
    let clear = |brick: Brick| Brick { colour: [200, 90, 60, 127], ..brick };
    masks.enumerate().map(glass).map(clear).collect()
}

fn skipping_changes_no_pixel(gpu: &Gpu, bricks: &[Brick]) {
    let every_side = Seen::every_side(bricks);
    let centre = Vec3::new(10.0, 0.0, 10.0);
    let views = [(0.6, 0.5, 260.0), (2.4, 0.2, 180.0), (4.0, 1.2, 300.0), (5.5, 0.05, 90.0)];
    for (turn, tilt, distance) in views {
        let camera = Camera::orbit(centre, turn, tilt, distance);
        let full = picture(gpu, bricks, &every_side, &camera, false);
        let lean = picture(gpu, bricks, &seen(bricks), &camera, true);
        // Where a covered side meets the surface at one depth exactly on a
        // sample, which of the two faces is drawn there is the card's to
        // choose, and cards choose differently: Mesa's software renderer
        // (lavapipe, https://docs.mesa3d.org/drivers/llvmpipe.html)
        // differs from a desktop card at a pixel or two. One sample of a
        // pixel's four moves it by at most a quarter of the way to the
        // other face's colour, here under 64. A side wrongly skipped
        // leaves a hole of many pixels.
        let off = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max();
        let differing: Vec<u8> = full.chunks(4).zip(lean.chunks(4)).filter_map(off).filter(|d| *d > 0).collect();
        assert!(
            differing.len() <= 4 && differing.iter().all(|d| *d <= 64),
            "pixels differ from turn {turn}, tilt {tilt}: {differing:?}"
        );
        // And the picture is of something: not all one colour.
        assert!(full.chunks(4).any(|p| p != &full[..4]));
    }
}

/// The ground, drawn after a brick, is shadowed only where the brick's
/// shadow falls, in software too, which on Windows is DirectX 12. There the
/// ground once read the bricks' tile buffer where its shadow map should be
/// (see `docs/renderer.md`), and came out shadowed all round the brick.
/// macOS has no software renderer, so the test is not run there.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_ground_after_a_brick_is_shadowed_only_in_its_shadow() {
    let gpu = software();
    let slab = cube([-10, -10, 30], [20, 20, 2], [255, 0, 0]);
    let camera = Camera { eye: Vec3::new(0.0, -1.0, 200.0), target: Vec3::ZERO, up: Vec3::Z, fov: Camera::FOV };
    let picture = |shadows: bool| {
        let graphics = brickwright_render::Graphics {
            samples: 1,
            scale: 100,
            shadows: if shadows { Shadows::Hard } else { Shadows::None },
            occlusion: false,
            sheen: false,
        };
        let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
        renderer.set_bricks(&gpu, 0, &[slab], &seen(&[slab]), Mat4::IDENTITY);
        draw(&gpu, &mut renderer, &camera)
    };
    let (shadowed, open) = (picture(true), picture(false));
    // The slab's shadow on the ground, as in the test above, and a spot of
    // ground just past the slab's edge on the sun's side, which the shadow
    // map covers (it reaches about 22 from the middle) and nothing shadows.
    let sun = Sun::default().to_sun;
    let shadow = -sun * (31.0 / sun.z) * Vec3::new(1.0, 1.0, 0.0);
    let sunny = (sun * Vec3::new(1.0, 1.0, 0.0)).normalize() * 15.0;
    let at = |picture: &[u8], world: Vec3| colour_at(picture, &camera, world);
    let (lit, dark) = (at(&shadowed, sunny), at(&shadowed, shadow));
    assert!(apart(lit, at(&open, sunny)) <= 2, "sunny ground: {lit:?}, {:?}", at(&open, sunny));
    assert!(brightness(dark) * 100 < brightness(lit) * 87, "shadow {dark:?}, open {lit:?}");
}

#[test]
fn a_brick_is_lit_by_the_sun_and_casts_a_shadow() {
    let gpu = gpu();
    // A white floor with a slab floating over its middle, seen from above.
    let floor = cube([-60, -60, 0], [120, 120, 1], [255, 255, 255]);
    let slab = cube([-10, -10, 30], [20, 20, 2], [255, 0, 0]);
    let bricks = [floor, slab];
    let camera = Camera { eye: Vec3::new(0.0, -1.0, 200.0), target: Vec3::ZERO, up: Vec3::Z, fov: Camera::FOV };
    let picture = picture(&gpu, &bricks, &seen(&bricks), &camera, true);

    let sky = pixel(&picture, 2, 2);
    let middle = pixel(&picture, SIZE.0 / 2, SIZE.1 / 2);
    assert!(middle[0] > 150 && middle[1] < 40 && middle[2] < 40, "the slab is red: {middle:?}");
    assert!(sky[2] > sky[0], "the corner is sky: {sky:?}");

    // The sun throws the slab's shadow onto the floor away from itself: the
    // slab's middle, 30 above the floor, shadows the floor 30 times the
    // sun's slant away. That spot is darker than open floor far from it.
    let sun = Sun::default().to_sun;
    let shadow = Vec3::new(0.0, 0.0, 1.0) - sun * (30.0 / sun.z) * Vec3::new(1.0, 1.0, 0.0);
    let open = Vec3::new(40.0, -40.0, 1.0);
    let at = |world: Vec3| brightness(colour_at(&picture, &camera, world));
    // In shadow the floor keeps the sky's light, which the screen shows as
    // about four fifths as bright.
    assert!(at(shadow) * 100 < at(open) * 87, "shadow {}, open {}", at(shadow), at(open));
    assert!(at(open) > 600, "the open floor is near white: {}", at(open));
}

#[test]
fn moving_a_set_moves_its_picture_without_new_bricks() {
    let gpu = gpu();
    let brick = cube([-5, -5, -5], [10, 10, 10], [255, 0, 0]);
    let camera = Camera::orbit(Vec3::ZERO, 0.5, 0.4, 120.0);
    let mut renderer = renderer(&gpu);
    renderer.set_bricks(&gpu, 7, &[brick], &seen(&[brick]), Mat4::IDENTITY);
    let target = Offscreen::new(&gpu, SIZE);
    let red_at_centre = |renderer: &mut Renderer| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&gpu, &mut encoder, &target.view, SIZE, &camera);
        gpu.queue.submit([encoder.finish()]);
        let middle = pixel(&target.read(&gpu).unwrap(), SIZE.0 / 2, SIZE.1 / 2);
        middle[0] > 100 && middle[1] < 40
    };
    assert!(red_at_centre(&mut renderer));
    renderer.set_model(7, Mat4::from_translation(Vec3::new(0.0, 0.0, 500.0)));
    assert!(!red_at_centre(&mut renderer), "moved out of view");
    renderer.set_model(7, Mat4::from_rotation_z(0.7));
    assert!(red_at_centre(&mut renderer), "turned in place");
    renderer.remove(7);
    assert!(!red_at_centre(&mut renderer), "removed");
}

/// A renderer that has rested draws the same picture as before: after
/// letting go of what it draws into and of the shadow map, and after letting
/// go of the bricks too and being given them again. Every shape, with its
/// shadows, and glass, which is drawn in a pass of its own.
#[test]
fn a_rest_changes_no_pixel() {
    let gpu = gpu();
    let camera = Camera::orbit(Vec3::ZERO, 0.6, 0.5, 260.0);
    let mut bricks = every_shape();
    bricks.extend(
        glass_shapes()
            .into_iter()
            .map(|brick| Brick { min: [brick.min[0], brick.min[1], brick.min[2] + 40], ..brick }),
    );
    let sides = seen(&bricks);
    let mut renderer = renderer(&gpu);
    renderer.set_bricks(&gpu, 3, &bricks, &sides, Mat4::IDENTITY);
    let before = draw(&gpu, &mut renderer, &camera);
    renderer.rest(&gpu, false);
    assert!(draw(&gpu, &mut renderer, &camera) == before, "drawing buffers made again");
    renderer.rest(&gpu, true);
    assert!(draw(&gpu, &mut renderer, &camera) != before, "the bricks are let go");
    renderer.set_bricks(&gpu, 3, &bricks, &sides, Mat4::IDENTITY);
    assert!(draw(&gpu, &mut renderer, &camera) == before, "the bricks given again");
}

/// The picture is opaque wherever a brick is, of whatever material and
/// intensity: a screenshot is a PNG with an alpha, and the colour's alpha,
/// which is the material's intensity, once made a glowing brick half
/// see-through there.
#[test]
fn every_material_leaves_the_picture_opaque() {
    let gpu = gpu();
    let camera = Camera::orbit(Vec3::ZERO, 0.5, 0.4, 60.0);
    for material in 0..brickwright_core::brick::MATERIALS as u8 {
        for alpha in [0, 127, 255] {
            let brick = Brick { material, ..cube([-5; 3], [10; 3], [220, 20, 20]) };
            let brick = Brick { colour: [220, 20, 20, alpha], ..brick };
            let picture = picture(&gpu, &[brick], &seen(&[brick]), &camera, true);
            let at = 4 * (SIZE.1 / 2 * SIZE.0 + SIZE.0 / 2) as usize;
            assert_eq!(picture[at + 3], 255, "material {material}, alpha {alpha}");
        }
    }
}

/// The middle pixel of `bricks` seen from in front, along y.
fn seen_along_y(gpu: &Gpu, bricks: &[Brick], from: f32) -> [u8; 3] {
    let camera =
        Camera { eye: Vec3::new(0.0, from, 10.0), target: Vec3::new(0.0, 0.0, 10.0), up: Vec3::Z, fov: Camera::FOV };
    let picture = picture(gpu, bricks, &seen(bricks), &camera, true);
    pixel(&picture, SIZE.0 / 2, SIZE.1 / 2)
}

/// A red cube with a pale pane before it, in front as seen from -y.
fn pane_over_red(material: u8, level: u8) -> [Brick; 2] {
    let red = cube([-6, 10, 4], [12, 12, 12], [210, 30, 30]);
    let pane = made_of(cube([-15, 0, 0], [30, 2, 20], [210, 225, 240]), material, level);
    [red, pane]
}

/// Glass and Translucent Plastic at transparency 0 are drawn as plastic,
/// pixel for pixel; and the more transparent a pane, the more of the red
/// cube behind it comes through.
#[test]
fn transparency_lets_more_through_from_none_at_0() {
    let gpu = gpu();
    let plastic = seen_along_y(&gpu, &pane_over_red(PLASTIC, 0), -80.0);
    assert!(redness(plastic) < 10, "the plastic pane hides the cube: {plastic:?}");
    for material in [GLASS, TRANSLUCENT_PLASTIC] {
        assert_eq!(seen_along_y(&gpu, &pane_over_red(material, 0), -80.0), plastic);
        let mut was = redness(plastic);
        for level in 1..=10 {
            let now = redness(seen_along_y(&gpu, &pane_over_red(material, level), -80.0));
            assert!(now >= was, "material {material} at {level}: {now} after {was}");
            was = now;
        }
        assert!(was > 80, "material {material} at 10 shows the red cube: {was}");
    }
}

/// "Glass is slightly more transparent than translucent plastic at the
/// same transparency" (the user, of the game). What comes through a pane
/// is how much redder the red cube behind it makes it, so that the colour
/// of the pane itself, milky or clear, is left out.
#[test]
fn glass_lets_more_through_than_translucent_plastic() {
    let gpu = gpu();
    let through = |material, level| {
        let [red, pane] = pane_over_red(material, level);
        redness(seen_along_y(&gpu, &[red, pane], -80.0)) - redness(seen_along_y(&gpu, &[pane], -80.0))
    };
    for level in 1..=10 {
        let glass = through(GLASS, level);
        let plastic = through(TRANSLUCENT_PLASTIC, level);
        // At the faintest levels, little comes through either, and with one
        // sample a pixel, as on a software renderer, the two can round a
        // level either way.
        assert!(glass + 1 >= plastic, "at {level}: glass {glass}, translucent plastic {plastic}");
        if level >= 5 {
            assert!(glass > plastic, "at {level}: glass {glass}, translucent plastic {plastic}");
        }
    }
}

/// Of two panes in a line, the nearer one's tint is the stronger, from
/// either side: the nearer counts the more as the camera stands. The
/// panes are far apart, in tiles of their own.
#[test]
fn the_nearer_pane_tints_the_more_from_either_side() {
    let gpu = gpu();
    let pane = |y, colour| made_of(cube([-15, y, 0], [30, 2, 20], colour), GLASS, 3);
    let panes = [pane(0, [230, 20, 20]), pane(100, [20, 20, 230])];
    let [r, _, b] = seen_along_y(&gpu, &panes, -100.0);
    assert!(r > b + 40, "the red pane is nearer: {:?}", [r, b]);
    let [r, _, b] = seen_along_y(&gpu, &panes, 200.0);
    assert!(b > r + 40, "the blue pane is nearer: {:?}", [r, b]);
}

/// Faces seen through come out the same whatever their order in a tile's
/// buffer: two panes of Translucent Plastic, a strong red before a strong
/// blue, in one tile, give the same picture with their bricks given either
/// way round, from in front and from behind, to a level of 255. Laid over the picture in the
/// buffer's order, as they once were, a far face drawn after a near one
/// covered it, and the two pictures differed by 106 levels of 255.
#[test]
fn the_order_of_faces_seen_through_changes_no_pixel() {
    let gpu = gpu();
    let pane = |y, colour| made_of(cube([4, y, 0], [30, 2, 24], colour), TRANSLUCENT_PLASTIC, 2);
    let (red, blue) = (pane(2, [230, 30, 30]), pane(10, [30, 30, 230]));
    for from in [-60.0, 80.0] {
        let camera = Camera {
            eye: Vec3::new(19.0, from, 12.0),
            target: Vec3::new(19.0, 6.0, 12.0),
            up: Vec3::Z,
            fov: Camera::FOV,
        };
        let one = picture(&gpu, &[red, blue], &seen(&[red, blue]), &camera, true);
        let other = picture(&gpu, &[blue, red], &seen(&[blue, red]), &camera, true);
        let most = one.iter().zip(&other).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        // Sums of half floats round a little differently in another order:
        // the four faces over a pixel can come out a level of 255 apart.
        assert!(most <= 1, "seen from y = {from}, the pictures differ by up to {most}");
        // Both panes are drawn, the nearer the stronger.
        let [r, _, b] = pixel(&one, SIZE.0 / 2, SIZE.1 / 2);
        let nearer_red = from < 0.0;
        assert!(if nearer_red { r > b } else { b > r }, "seen from y = {from}: {:?}", [r, b]);
    }
}

/// A solid face behind glass is drawn: a pane lying on a red floor, and
/// covering the whole of its top, hides none of it.
#[test]
fn a_solid_face_behind_glass_is_drawn() {
    let gpu = gpu();
    let floor = cube([-20, -20, 0], [40, 40, 2], [210, 30, 30]);
    let pane = made_of(cube([-20, -20, 2], [40, 40, 2], [210, 225, 240]), GLASS, 8);
    let camera = Camera { eye: Vec3::new(0.0, -1.0, 120.0), target: Vec3::ZERO, up: Vec3::Z, fov: Camera::FOV };
    let bricks = [floor, pane];
    let picture = picture(&gpu, &bricks, &seen(&bricks), &camera, true);
    let middle = pixel(&picture, SIZE.0 / 2, SIZE.1 / 2);
    assert!(redness(middle) > 60, "the red floor shows through the pane: {middle:?}");
}

/// The user's checker case: through a glass form at transparency 5, a part
/// of it made of triangles shows the same tint as a part made of one whole
/// brick. One half of the form is a block; the other is two layers of two
/// ramps that fill their boxes between them, so the layers meet triangle
/// to triangle. Seen from above, both halves are two faces deep, the top
/// and the underside seen from inside, only if the sides between the
/// bricks are hidden, triangles too. With every side drawn, or with only
/// whole sides hiding sides, the ramps' half was two panes darker.
#[test]
fn glass_of_triangles_tints_as_glass_of_whole_bricks() {
    let gpu = gpu();
    let glass = |min, ext, shape| Brick { shape, ..made_of(cube(min, ext, [40, 70, 220]), GLASS, 5) };
    // A ramp running up z, solid where x + y is under its box's diagonal,
    // and the ramp that fills the rest of its box.
    let bricks = [
        glass([-12, -12, 20], [12, 24, 8], 0xff),
        glass([0, -12, 20], [12, 24, 4], 0x77),
        glass([0, -12, 20], [12, 24, 4], 0xee),
        glass([0, -12, 24], [12, 24, 4], 0x77),
        glass([0, -12, 24], [12, 24, 4], 0xee),
    ];
    let camera =
        Camera { eye: Vec3::new(0.0, -1.0, 140.0), target: Vec3::new(0.0, 0.0, 20.0), up: Vec3::Z, fov: Camera::FOV };
    let picture = picture(&gpu, &bricks, &seen(&bricks), &camera, true);
    let at = |x: f32, y: f32| {
        let clip = camera.view_proj(SIZE.0 as f32 / SIZE.1 as f32) * Vec3::new(x, y, 28.0).extend(1.0);
        let (sx, sy) = (clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        pixel(&picture, (sx * SIZE.0 as f32) as u32, (sy * SIZE.1 as f32) as u32)
    };
    let block = at(-6.0, 0.0);
    for ramp in [at(3.0, -5.0), at(9.0, 5.0)] {
        let off = (0..3).map(|c| block[c].abs_diff(ramp[c])).max().unwrap();
        assert!(off <= 6, "the block's half {block:?}, the ramps' {ramp:?}");
    }
}

/// The middle pixel of `bricks` seen from `eye`, looking at `target`.
fn middle_from(gpu: &Gpu, bricks: &[Brick], eye: Vec3, target: Vec3) -> [u8; 3] {
    let camera = Camera { eye, target, up: Vec3::Z, fov: Camera::FOV };
    let picture = picture(gpu, bricks, &seen(bricks), &camera, true);
    pixel(&picture, SIZE.0 / 2, SIZE.1 / 2)
}

/// Glass is glossy: a pane lying flat, seen where it mirrors the sun into
/// the eye, is white there; seen from elsewhere it is not. Translucent
/// Plastic is matt and shows no highlight.
#[test]
fn glass_shows_the_suns_highlight_and_translucent_plastic_does_not() {
    let gpu = gpu();
    let centre = Vec3::new(0.0, 0.0, 12.0);
    let pane = |material| made_of(cube([-30, -30, 10], [60, 60, 2], [120, 140, 200]), material, 5);
    // The sun's direction mirrored in the pane's top.
    let sun = Sun::default().to_sun;
    let mirror = centre + Vec3::new(-sun.x, -sun.y, sun.z) * 90.0;
    let aside = centre + Vec3::new(sun.y, -sun.x, sun.z).normalize() * 90.0;
    let glass = middle_from(&gpu, &[pane(GLASS)], mirror, centre);
    assert!(glass.iter().all(|&c| c > 235), "glass mirrors the sun: {glass:?}");
    let away = middle_from(&gpu, &[pane(GLASS)], aside, centre);
    assert!(brightness(away) + 150 < brightness(glass), "no highlight aside: {away:?}");
    let plastic = middle_from(&gpu, &[pane(TRANSLUCENT_PLASTIC)], mirror, centre);
    assert!(brightness(plastic) + 150 < brightness(glass), "translucent plastic: {plastic:?}");
}

/// The edges of a brick are dark lines whatever it is made of: Translucent
/// Plastic is only less glossy than glass, and its lines are as dark as
/// glass's. The darkest pixel of a pale pane's picture is on a line.
#[test]
fn translucent_plastic_keeps_the_dark_lines_of_glass() {
    let gpu = gpu();
    let camera =
        Camera { eye: Vec3::new(-30.0, -70.0, 30.0), target: Vec3::new(0.0, 0.0, 10.0), up: Vec3::Z, fov: Camera::FOV };
    let darkest = |material| {
        let pane = [made_of(cube([-15, 0, 0], [30, 2, 20], [210, 225, 240]), material, 5)];
        let picture = picture(&gpu, &pane, &seen(&pane), &camera, true);
        let pixels = picture.as_chunks::<4>().0.iter().map(|&[r, g, b, _]| brightness([r, g, b]));
        pixels.min().expect("a picture has pixels")
    };
    let (glass, translucent) = (darkest(GLASS), darkest(TRANSLUCENT_PLASTIC));
    assert!(translucent <= glass + 60, "lines: glass {glass}, translucent plastic {translucent}");
}

/// Glass reflects more seen edge on, as glass does (Schlick's
/// approximation of the Fresnel equations), so less of a red wall behind
/// a pane comes through it seen at a slant than seen square on.
#[test]
fn glass_is_more_opaque_seen_edge_on() {
    let gpu = gpu();
    let pane = made_of(cube([-40, 0, 0], [80, 2, 20], [210, 225, 240]), GLASS, 5);
    let wall = cube([-100, 10, 0], [200, 4, 20], [210, 30, 30]);
    let target = Vec3::new(0.0, 0.0, 10.0);
    let through = |eye: Vec3| {
        redness(middle_from(&gpu, &[pane, wall], eye, target)) - redness(middle_from(&gpu, &[pane], eye, target))
    };
    let square = through(Vec3::new(0.0, -80.0, 10.0));
    let slant = through(Vec3::new(-80.0, -12.0, 10.0));
    assert!(slant * 10 < square * 8, "seen square on {square}, at a slant {slant}");
}
