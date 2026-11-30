//! Rulers along a form or a brick: two on the face of its box that the
//! camera is looking at, one across it and one up it, with a tick per
//! microbrick and the distance written at regular ticks.
//!
//! Their lines are marks: the card draws them over the scene and leaves
//! out what is behind a brick. Their numbers need text, so they are drawn
//! by the panel's 2D painter, each only if its place can be seen.

use brickwright_render::glam::Vec3;
use brickwright_render::{line, Mark};

const LINE: [u8; 3] = [236, 236, 242];
const SHADE: [u8; 3] = [20, 22, 26];
/// How far off its edge a ruler stands, in microbricks.
const OFF: f32 = 0.03;

/// Draws the rulers of a form whose box runs from `low` to `high` in its own
/// frame. `world` gives where a point of that frame is in the world, and
/// `place` where it is on the screen. `seen` gives the same as `place`, or
/// nothing if the point is hidden behind a brick: the numbers go through
/// it. `scale` is how many pixels a point of the screen is.
///
/// The rulers are on the face of the box most nearly turned to the camera
/// at `eye`. That face has two directions. The one that runs more nearly
/// across the screen has its ruler along the face's lower edge, read from
/// left to right. The other has its ruler along the face's left edge, read
/// from the bottom up. So there are always two, and their numbers run the
/// way numbers are read.
///
/// A ruler lies along its edge from the edge's one end to its other. It
/// stands off the edge by only [`OFF`], enough that the card draws it and
/// does not take it for hidden behind the face it lies on. Its ticks point
/// out of the face along it, or towards the camera where that would be
/// down into the ground.
#[expect(
    clippy::too_many_arguments,
    reason = "what is measured and the view it is drawn in come from different owners, each borrowed for this call only"
)]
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
    let (low, high) = (Vec3::from(low.map(|v| v as f32)), Vec3::from(high.map(|v| v as f32)));
    let middle = (low + high) / 2.0;
    // A point of the box: the middle, moved to a side along some axes.
    let on = |sides: &[(usize, bool)]| {
        let mut at = middle;
        sides.iter().for_each(|&(a, high_side)| at[a] = if high_side { high[a] } else { low[a] });
        at
    };
    let out = |a: usize, high_side: bool| axes[a] * if high_side { 1.0 } else { -1.0 };
    // How squarely each face is turned to the camera: the most is looked at.
    let turned = |&(a, high_side): &(usize, bool)| {
        let at = world(on(&[(a, high_side)]));
        (world(on(&[(a, high_side)]) + out(a, high_side)) - at).dot((eye - at).normalize())
    };
    let faces = (0..3).flat_map(|a| [(a, false), (a, true)]);
    let Some(face) = faces.max_by(|a, b| turned(a).total_cmp(&turned(b))) else { return };
    let (u, v) = brickwright_core::brick::shape::across(face.0);
    // The middle on the screen of the face's edge at a side of an axis.
    let edge = |a: usize, high_side: bool| place(on(&[face, (a, high_side)]));
    let (Some(u_low), Some(u_high), Some(v_low), Some(v_high)) =
        (edge(u, false), edge(u, true), edge(v, false), edge(v, true))
    else {
        return;
    };
    // The direction that runs more nearly across the screen is the level
    // one: its ruler is on the lower of the two edges along it, and the
    // other's on the one further left.
    let across = |from: egui::Pos2, to: egui::Pos2| (to.x - from.x).abs() / from.distance(to).max(1e-6);
    let (level, upright) = if across(u_low, u_high) >= across(v_low, v_high) { (u, v) } else { (v, u) };
    let ends = |a: usize| if a == u { (u_low, u_high) } else { (v_low, v_high) };
    // A ruler along `axis`, on the side of `other` whose edge is lower on
    // the screen, or further left: where it begins, which way it runs,
    // and which way its ticks point.
    let ruler = |axis: usize, other: usize, lower: bool| {
        let (at_low, at_high) = ends(other);
        let side = if lower { at_high.y > at_low.y } else { at_high.x < at_low.x };
        // It reads from its end that is further left, or lower.
        let (from, to) = ends(axis);
        let backward = if lower { to.x < from.x } else { to.y > from.y };
        let (zero, along) = match backward {
            true => (on(&[face, (other, side), (axis, true)]), -axes[axis]),
            false => (on(&[face, (other, side), (axis, false)]), axes[axis]),
        };
        // Ticks point out of the face along it, away from its middle.
        // Where that is down, as along the foot of an upright face, they
        // would run into the ground: there they point out of the face
        // itself, towards the camera, and lie on the ground.
        let (within, forward) = (out(other, side), out(face.0, face.1));
        let down = (world(zero + within) - world(zero)).z < -0.5;
        let tick = if down { forward } else { within };
        (axis, zero + (within + forward) * OFF, along, tick)
    };
    // Each ruler with its length, and how many points of the screen a
    // microbrick of it comes to.
    let rulers = [ruler(level, upright, true), ruler(upright, level, false)];
    let measured = rulers.into_iter().filter_map(|(axis, zero, along, tick)| {
        let length = (high[axis] - low[axis]) as i32;
        let (from, to) = (place(zero)?, place(zero + along * length as f32)?);
        (length > 0).then_some((zero, along, tick, length, from.distance(to) / length as f32))
    });
    let measured: Vec<(Vec3, Vec3, Vec3, i32, f32)> = measured.collect();
    // Both rulers are marked alike, as finely as the one a microbrick
    // comes out smaller on allows: how many microbricks between numbered
    // ticks, enough that the numbers do not run into each other at this
    // zoom, and whether the ticks between have room.
    let per_cell = measured.iter().map(|ruler| ruler.4).fold(f32::INFINITY, f32::min);
    let steps = [1, 2, 5, 10, 20, 50, 100, 200, 500];
    let step = steps.into_iter().find(|s| *s as f32 * per_cell >= 30.0).unwrap_or(1000);
    for (zero, along, tick, length, _) in measured {
        let at = |cells: f32| zero + along * cells;
        // A dark line under a light one reads against bricks and sky alike.
        let (from, to) = (world(at(0.0)), world(at(length as f32)));
        marks.push(line(from, to, 3.0 * scale, SHADE));
        marks.push(line(from, to, 1.2 * scale, LINE));
        for cells in 0..=length {
            // The end is numbered only if it falls on a numbered tick, as
            // any other does: a ruler 32 long marked in fives ends at 30.
            let numbered = cells % step == 0;
            // Unnumbered ticks are left out once they would merge into a bar.
            if !numbered && per_cell < 5.0 {
                continue;
            }
            let reach = if numbered { 0.9 } else { 0.4 };
            let foot = at(cells as f32);
            marks.push(line(world(foot), world(foot + tick * reach), 1.2 * scale, LINE));
            if let Some(label) = seen(foot + tick * 1.9).filter(|_| numbered) {
                let font = egui::FontId::proportional(11.5);
                let centred = egui::Align2::CENTER_CENTER;
                painter.text(label + egui::vec2(1.0, 1.0), centred, cells, font.clone(), shade);
                painter.text(label, centred, cells, font, ink);
            }
        }
    }
}
