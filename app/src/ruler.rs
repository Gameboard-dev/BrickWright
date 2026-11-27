//! Rulers along a form or a brick: one on each edge of its box that the
//! camera looks on, with a tick per microbrick and the distance written at
//! regular ticks.
//!
//! Their lines are marks: the card draws them over the scene and leaves
//! out what is behind a brick. Their numbers need text, so they are drawn
//! by the panel's 2D painter, each only if its place can be seen.

use brickwright_render::glam::Vec3;
use brickwright_render::{line, Mark};

const LINE: [u8; 3] = [236, 236, 242];
const SHADE: [u8; 3] = [20, 22, 26];
/// How near on the screen the middles of two rulers along one axis may
/// be, in points, before only the nearer to the camera is drawn.
const CLOSE: f32 = 40.0;
/// How far off its edge a ruler stands, in microbricks.
const OFF: f32 = 0.03;

/// Draws the rulers of a form whose box runs from `low` to `high` in its own
/// frame. `world` gives where a point of that frame is in the world, and
/// `place` where it is on the screen. `seen` gives the same as `place`, or
/// nothing if the point is hidden behind a brick: the numbers go through
/// it. `scale` is how many pixels a point of the screen is.
///
/// A ruler lies along an edge of the box, from the edge's one end to its
/// other, and reads from the low end. It stands off the edge by only
/// [`OFF`], enough that the card draws it and does not take it for hidden
/// behind the face it lies on. Its ticks point out of the box.
///
/// Only the edges the camera at `eye` looks on have one: those of a face
/// turned towards it. Of two along the same axis that come out close
/// together on the screen, as the near and the far edge do when the box
/// is seen from the side, the one nearer the camera has it.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    painter: &egui::Painter,
    marks: &mut Vec<Mark>,
    scale: f32,
    world: impl Fn(Vec3) -> Vec3,
    place: impl Fn(Vec3) -> Option<egui::Pos2>,
    seen: impl Fn(Vec3) -> Option<egui::Pos2>,
    eye: Vec3,
    low: [i32; 3],
    high: [i32; 3],
) {
    let (shade, ink) = (
        egui::Color32::from_rgb(SHADE[0], SHADE[1], SHADE[2]),
        egui::Color32::from_rgb(LINE[0], LINE[1], LINE[2]),
    );
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let (low, high) = (low.map(|v| v as f32), high.map(|v| v as f32));
    let middle = (Vec3::from(low) + Vec3::from(high)) / 2.0;
    // Whether the box's face on a side of an axis is turned to the camera.
    let faces_eye = |a: usize, high_side: bool| {
        let out = axes[a] * if high_side { 1.0 } else { -1.0 };
        let mut on = middle;
        on[a] = if high_side { high[a] } else { low[a] };
        (world(on + out) - world(on)).dot(eye - world(on)) > 0.0
    };
    // The four edges along an axis: each at the low or the high side of
    // the box along the two other axes, and a little out from both. Each
    // is given with its zero, which way its ticks point, and how far its
    // middle is from the camera.
    let (world, faces_eye) = (&world, &faces_eye);
    let edges = |axis: usize| {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let sides = [(false, false), (true, false), (false, true), (true, true)];
        sides.into_iter().filter_map(move |sides| {
            let out = |a: usize, high: bool| axes[a] * if high { 1.0 } else { -1.0 };
            let (out_u, out_v) = (out(u, sides.0), out(v, sides.1));
            let (faces_u, faces_v) = (faces_eye(u, sides.0), faces_eye(v, sides.1));
            let mut zero = Vec3::from(low);
            zero[u] = if sides.0 { high[u] } else { low[u] };
            zero[v] = if sides.1 { high[v] } else { low[v] };
            // Ticks point out past the face that is turned away, where
            // one is: off the box as it is seen.
            let tick = if faces_u && !faces_v { out_v } else { out_u };
            let half = axes[axis] * (high[axis] - low[axis]) / 2.0;
            let far = (world(zero + half) - eye).length();
            (faces_u || faces_v).then_some((axis, zero + (out_u + out_v) * OFF, tick, far))
        })
    };
    let mut rulers: Vec<(usize, Vec3, Vec3, f32)> = (0..3).flat_map(edges).collect();
    rulers.sort_by(|a, b| a.3.total_cmp(&b.3));
    // The middles on the screen of the rulers drawn so far, by axis.
    let mut drawn: Vec<(usize, egui::Pos2)> = Vec::new();
    for (axis, zero, tick, _) in rulers {
        let length = (high[axis] - low[axis]) as i32;
        if length <= 0 {
            continue;
        }
        let at = |cells: f32| zero + axes[axis] * cells;
        let (Some(a), Some(b)) = (place(at(0.0)), place(at(length as f32))) else { continue };
        let centre = a + (b - a) / 2.0;
        if drawn.iter().any(|(other, at)| *other == axis && at.distance(centre) < CLOSE) {
            continue;
        }
        drawn.push((axis, centre));
        // A dark line under a light one reads against bricks and sky alike.
        let (from, to) = (world(at(0.0)), world(at(length as f32)));
        marks.push(line(from, to, 3.0 * scale, SHADE));
        marks.push(line(from, to, 1.2 * scale, LINE));
        // How many microbricks between numbered ticks: enough that the
        // numbers do not run into each other at this zoom.
        let per_cell = a.distance(b) / length as f32;
        let steps = [1, 2, 5, 10, 20, 50, 100, 200, 500];
        let step = steps.into_iter().find(|s| *s as f32 * per_cell >= 30.0).unwrap_or(1000);
        for cells in 0..=length {
            let numbered = cells % step == 0 || cells == length;
            // Unnumbered ticks are left out once they would merge into a bar.
            if !numbered && per_cell < 5.0 {
                continue;
            }
            let reach = if numbered { 0.9 } else { 0.4 };
            let foot = at(cells as f32);
            marks.push(line(world(foot), world(foot + tick * reach), 1.2 * scale, LINE));
            // The last tick always carries the full length. A regular tick
            // right before it gives way, so the two numbers do not overlap.
            let crowded = cells != length && ((length - cells) as f32) * per_cell < 22.0;
            if numbered && !crowded {
                if let Some(label) = seen(at(cells as f32) + tick * 1.9) {
                    let font =
                        egui::FontId::proportional(if cells == length { 13.5 } else { 11.5 });
                    let centred = egui::Align2::CENTER_CENTER;
                    painter.text(label + egui::vec2(1.0, 1.0), centred, cells, font.clone(), shade);
                    painter.text(label, centred, cells, font, ink);
                }
            }
        }
    }
}
