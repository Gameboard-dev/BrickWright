//! Ambient occlusion, checked by its pictures, drawn with no window. These
//! tests need a graphics card.

mod common;

use brickwright_core::brick::GLOW;
use brickwright_core::faces::seen;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Camera, Gpu, Graphics, Offscreen, Renderer};
use common::*;

/// The picture of `bricks` from `camera`, with ambient occlusion or
/// without, and otherwise as a card draws best.
fn drawn(gpu: &Gpu, bricks: &[Brick], camera: &Camera, occlusion: bool) -> Vec<u8> {
    let best = brickwright_render::Allowed::of(gpu, Offscreen::FORMAT).best();
    let graphics = Graphics { occlusion, ..best };
    let mut renderer = Renderer::with(gpu, Offscreen::FORMAT, graphics);
    if !bricks.is_empty() {
        renderer.set_bricks(gpu, 0, bricks, &seen(bricks), Mat4::IDENTITY);
    }
    draw(gpu, &mut renderer, camera)
}

/// The most any channel of any pixel in the box from `low` to `high`
/// differs between two pictures.
fn most_apart(a: &[u8], b: &[u8], low: (u32, u32), high: (u32, u32)) -> u8 {
    let mut most = 0;
    for y in low.1..high.1 {
        for x in low.0..high.0 {
            most = most.max(apart(pixel(a, x, y), pixel(b, x, y)));
        }
    }
    most
}

/// Looking down at the middle of the scene at a slant.
fn over() -> Camera {
    Camera::orbit(Vec3::new(0.0, 0.0, 2.0), 0.7, 0.8, 70.0)
}

/// A flat floor made of many bricks side by side shows no seams: nothing
/// at a join between two bricks occludes the light, so the picture with
/// occlusion is the picture without it, everywhere away from the floor's
/// edges. The same of the ground with nothing on it.
#[test]
fn a_flat_floor_of_many_bricks_and_the_ground_are_evenly_open() {
    let gpu = gpu();
    let mut floor = Vec::new();
    for y in 0..30 {
        for x in 0..30 {
            // Neighbours of different colours, so that no two are joined.
            let green = 150 + 10 * ((x + y) % 3) as u8;
            floor.push(cube([x * 6 - 90, y * 6 - 90, 0], [6, 6, 2], [150, green, 140]));
        }
    }
    let camera = over();
    let middle = (SIZE.0 / 4, SIZE.1 / 4);
    let far = (SIZE.0 * 3 / 4, SIZE.1 * 3 / 4);
    for bricks in [&floor[..], &[]] {
        let (open, plain) =
            (drawn(&gpu, bricks, &camera, true), drawn(&gpu, bricks, &camera, false));
        let most = most_apart(&open, &plain, middle, far);
        assert!(most == 0, "{} bricks: {most} levels apart", bricks.len());
    }
}

/// Where a cube stands on a floor, the floor next to its foot is darker
/// with occlusion than without, and the floor far from it is not; a
/// glowing cube is the same with occlusion or without, being lit by
/// nothing.
#[test]
fn a_corner_is_darkened_and_a_glowing_brick_is_not() {
    let gpu = gpu();
    let floor = cube([-60, -60, 0], [120, 120, 1], [200, 200, 200]);
    let block = cube([-5, -5, 1], [10, 10, 10], [200, 200, 200]);
    let camera = Camera::orbit(Vec3::new(0.0, 0.0, 4.0), 2.3, 0.5, 60.0);
    let [open, plain] = [true, false].map(|on| drawn(&gpu, &[floor, block], &camera, on));
    // At the foot of the cube's side seen from the camera, away from the
    // sun, and 15 microbricks out from it.
    let foot = Vec3::new(-6.0, 0.0, 1.0);
    let away = Vec3::new(-20.0, 8.0, 1.0);
    let at = |picture: &[u8], point| brightness(colour_at(picture, &camera, point));
    assert!(at(&open, foot) + 15 < at(&plain, foot), "{} {}", at(&open, foot), at(&plain, foot));
    assert!(at(&open, away).abs_diff(at(&plain, away)) <= 3, "away from the cube");
    let glowing = made_of(block, GLOW, 5);
    let [open, plain] = [true, false].map(|on| drawn(&gpu, &[floor, glowing], &camera, on));
    let side = Vec3::new(-5.0, 0.0, 6.0);
    assert_eq!(colour_at(&open, &camera, side), colour_at(&plain, &camera, side));
}
