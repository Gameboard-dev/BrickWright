//! Soft shadows, checked by their pictures, drawn with no window. These
//! tests need a graphics card.

mod common;

use brickwright_core::faces::seen;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Allowed, Camera, Graphics, Offscreen, Renderer, Sun};
use common::*;

/// How wide a shadow's soft edge is on the ground, in microbricks, where
/// it lies `along` microbricks from the foot of a tower 16 across and 200
/// high: the span across the shadow over which the ground goes from a
/// tenth of the way between shadow and sun to nine tenths.
fn edge_widths(soft: bool, along: &[f32]) -> Vec<f32> {
    let gpu = gpu();
    let tower = cube([-8, -8, 0], [16, 16, 200], [220, 220, 220]);
    let graphics = Graphics { soft_shadows: soft, ..Allowed::of(&gpu, Offscreen::FORMAT).best() };
    assert!(graphics.shadows, "{}: shadows are drawn", gpu.name);
    let mut renderer = Renderer::with(&gpu, Offscreen::FORMAT, graphics);
    renderer.set_bricks(&gpu, 0, &[tower], &seen(&[tower]), Mat4::IDENTITY);
    let sun = Sun::default().to_sun;
    // Away from the sun along the ground, and across that.
    let away = -Vec3::new(sun.x, sun.y, 0.0).normalize();
    let side = Vec3::new(-away.y, away.x, 0.0);
    along
        .iter()
        .map(|&along| {
            let middle = away * along;
            let camera = Camera {
                eye: middle + Vec3::new(0.0, -1.0, 60.0),
                target: middle,
                up: Vec3::Z,
                fov: Camera::FOV,
            };
            let picture = draw(&gpu, &mut renderer, &camera);
            // From the middle of the shadow out past its side, in tenths.
            let light: Vec<f32> = (0..240)
                .map(|i| middle + side * (i as f32 * 0.1))
                .map(|at| brightness(colour_at(&picture, &camera, at)) as f32)
                .collect();
            let (dark, lit) = (light[0], light[light.len() - 1]);
            let share = |v: f32| (v - dark) / (lit - dark);
            let first = light.iter().position(|&v| share(v) > 0.1).expect("the shadow ends");
            let last = light.iter().position(|&v| share(v) > 0.9).expect("the sun is reached");
            (last - first) as f32 * 0.1
        })
        .collect()
}

/// A shadow is sharp near what casts it and softer farther away: its edge
/// on the ground 130 microbricks from a tower's foot is at least twice as
/// wide as 20 from it. Without soft shadows both are as sharp as the map.
#[test]
fn a_shadow_is_softer_farther_from_what_casts_it() {
    let near_far = [20.0, 130.0];
    let soft = edge_widths(true, &near_far);
    assert!(soft[1] > 2.0 * soft[0], "soft edges near and far: {soft:?}");
    let hard = edge_widths(false, &near_far);
    assert!(hard[1] < 1.0 && hard[0] < 1.0, "hard edges: {hard:?}");
    assert!(soft[1] > hard[1] + 1.0, "soft {soft:?}, hard {hard:?}");
}
