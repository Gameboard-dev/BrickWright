//! The renderer checked by its pictures, drawn with no window. These tests
//! need a graphics card.

use brickwright_core::faces::seen;
use brickwright_core::shape::shape;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{wgpu, Camera, Gpu, Offscreen, Renderer};

const SIZE: (u32, u32) = (320, 240);

fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    pollster::block_on(Gpu::new(&instance, None)).expect("these tests need a graphics card")
}

fn cube(min: [i32; 3], ext: [u16; 3], colour: [u8; 3]) -> Brick {
    let [r, g, b] = colour;
    Brick { min, ext, shape: 0xff, material: 0, colour: [r, g, b, 255] }
}

/// The picture of `bricks` from `camera`, as rows of RGBA.
fn picture(
    gpu: &Gpu,
    bricks: &[Brick],
    seen: &[u8],
    camera: &Camera,
    skip_unseen: bool,
) -> Vec<u8> {
    let mut renderer = Renderer::new(gpu, Offscreen::FORMAT);
    renderer.skip_unseen = skip_unseen;
    renderer.set_bricks(gpu, 0, bricks, seen, Mat4::IDENTITY);
    let target = Offscreen::new(gpu, SIZE);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(gpu, &mut encoder, &target.view, SIZE, camera);
    gpu.queue.submit([encoder.finish()]);
    target.read(gpu).expect("the picture is read back")
}

fn pixel(picture: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = 4 * (y * SIZE.0 + x) as usize;
    [picture[at], picture[at + 1], picture[at + 2]]
}

fn brightness(rgb: [u8; 3]) -> u32 {
    rgb.iter().map(|&c| c as u32).sum()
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
        bricks.push(Brick {
            min,
            ext,
            shape: mask,
            material: 0,
            colour: [200, tint, 255 - tint, 255],
        });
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
/// brick drawn.
#[test]
fn skipping_what_cannot_be_seen_changes_no_pixel() {
    let gpu = gpu();
    let bricks = every_shape();
    let every_side: Vec<u8> = bricks.iter().map(|b| shape(b.shape).unwrap().sides).collect();
    let centre = Vec3::new(10.0, 0.0, 10.0);
    let views = [(0.6, 0.5, 260.0), (2.4, 0.2, 180.0), (4.0, 1.2, 300.0), (5.5, 0.05, 90.0)];
    for (turn, tilt, distance) in views {
        let camera = Camera::orbit(centre, turn, tilt, distance);
        let full = picture(&gpu, &bricks, &every_side, &camera, false);
        let lean = picture(&gpu, &bricks, &seen(&bricks), &camera, true);
        let differing = full.chunks(4).zip(lean.chunks(4)).filter(|(a, b)| a != b).count();
        assert_eq!(differing, 0, "pixels differ from turn {turn}, tilt {tilt}");
        // And the picture is of something: not all one colour.
        assert!(full.chunks(4).any(|p| p != &full[..4]));
    }
}

#[test]
fn a_brick_is_lit_by_the_sun_and_casts_a_shadow() {
    let gpu = gpu();
    // A white floor with a slab floating over its middle, seen from above.
    let floor = cube([-60, -60, 0], [120, 120, 1], [255, 255, 255]);
    let slab = cube([-10, -10, 30], [20, 20, 2], [255, 0, 0]);
    let bricks = [floor, slab];
    let camera = Camera { eye: Vec3::new(0.0, -1.0, 200.0), target: Vec3::ZERO, fov: 0.8 };
    let picture = picture(&gpu, &bricks, &seen(&bricks), &camera, true);

    let sky = pixel(&picture, 2, 2);
    let middle = pixel(&picture, SIZE.0 / 2, SIZE.1 / 2);
    assert!(middle[0] > 150 && middle[1] < 40 && middle[2] < 40, "the slab is red: {middle:?}");
    assert!(sky[2] > sky[0], "the corner is sky: {sky:?}");

    // The floor is white where the sun reaches it and darker in the slab's
    // shadow, which the sun throws away from itself.
    let floor_pixels: Vec<[u8; 3]> = (0..SIZE.1)
        .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
        .map(|(x, y)| pixel(&picture, x, y))
        .filter(|p| p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3)
        .collect();
    let lit = floor_pixels.iter().map(|&p| brightness(p)).max().unwrap();
    let shadowed = floor_pixels.iter().filter(|&&p| brightness(p) * 10 < lit * 7).count();
    let open = floor_pixels.iter().filter(|&&p| brightness(p) * 10 > lit * 9).count();
    // The slab is 20 of the floor's 120 across, so its shadow is near a
    // thirty-sixth of the floor.
    assert!(shadowed * 80 > open && shadowed * 15 < open, "{shadowed} shadowed, {open} open");
}

#[test]
fn moving_a_set_moves_its_picture_without_new_bricks() {
    let gpu = gpu();
    let brick = cube([-5, -5, -5], [10, 10, 10], [255, 0, 0]);
    let camera = Camera::orbit(Vec3::ZERO, 0.5, 0.4, 120.0);
    let mut renderer = Renderer::new(&gpu, Offscreen::FORMAT);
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
