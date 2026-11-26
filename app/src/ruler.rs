//! Rulers along a form: one for each direction it has any size in, with a
//! tick per microbrick and the distance written at regular ticks.
//!
//! They are drawn by the panel's 2D painter over the finished view, from
//! points of the scene projected to the screen, and not as geometry in the
//! scene. Numbers need text, and a ruler should stay legible in front of
//! the bricks instead of being hidden behind them.

use brickwright_render::glam::Vec3;

const LINE: egui::Color32 = egui::Color32::from_rgb(236, 236, 242);
const SHADE: egui::Color32 = egui::Color32::from_rgb(20, 22, 26);

/// Draws the rulers of a form whose box runs from `low` to `high` in its own
/// frame. `place` gives where a point of that frame is on the screen.
/// `project` gives the same, or nothing if the point is hidden behind a
/// brick: what is drawn goes through it, so a ruler is not drawn over a
/// form that stands in front of it.
///
/// The two level rulers lie on the floor of the box, one microbrick out from
/// its low x and low y sides, and the upright one stands at the corner where
/// they meet, so all three read from the same zero.
pub fn draw(
    painter: &egui::Painter,
    place: impl Fn(Vec3) -> Option<egui::Pos2>,
    project: impl Fn(Vec3) -> Option<egui::Pos2>,
    low: [i32; 3],
    high: [i32; 3],
) {
    let corner = Vec3::new(low[0] as f32 - 1.0, low[1] as f32 - 1.0, low[2] as f32);
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    // Each ruler: where its zero is, and which way its ticks point.
    let rulers = [
        (Vec3::new(low[0] as f32, corner.y, corner.z), -Vec3::Y),
        (Vec3::new(corner.x, low[1] as f32, corner.z), -Vec3::X),
        (corner, -Vec3::X),
    ];
    for (axis, (zero, tick)) in rulers.into_iter().enumerate() {
        let length = high[axis] - low[axis];
        if length <= 0 {
            continue;
        }
        let at = |cells: f32| zero + axes[axis] * cells;
        // The ruler's line is drawn a cell at a time, so that the part of
        // it behind something is left out and the rest still shows. Its
        // ends are asked for where they would be even if hidden, to space
        // the numbers by.
        for cells in 0..length {
            if let (Some(from), Some(to)) =
                (project(at(cells as f32)), project(at(cells as f32 + 1.0)))
            {
                // A dark line under a light one reads against bricks and sky alike.
                painter.line_segment([from, to], egui::Stroke::new(3.0, SHADE));
                painter.line_segment([from, to], egui::Stroke::new(1.2, LINE));
            }
        }
        let (Some(a), Some(b)) = (place(at(0.0)), place(at(length as f32))) else { continue };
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
            let (Some(from), Some(to)) =
                (project(at(cells as f32)), project(at(cells as f32) + tick * reach))
            else {
                continue;
            };
            painter.line_segment([from, to], egui::Stroke::new(1.2, LINE));
            // The last tick always carries the full length. A regular tick
            // right before it gives way, so the two numbers do not overlap.
            let crowded = cells != length && ((length - cells) as f32) * per_cell < 22.0;
            if numbered && !crowded {
                if let Some(label) = project(at(cells as f32) + tick * 1.9) {
                    let font =
                        egui::FontId::proportional(if cells == length { 13.5 } else { 11.5 });
                    let centred = egui::Align2::CENTER_CENTER;
                    painter.text(label + egui::vec2(1.0, 1.0), centred, cells, font.clone(), SHADE);
                    painter.text(label, centred, cells, font, LINE);
                }
            }
        }
    }
}
