//! The editor's forms as the renderer has them.
//!
//! Each form is one set of the renderer's, placed by a matrix. After a
//! change, only what changed is done again: a form whose settings or colour
//! changed is built again; a form that only moved has its matrix changed
//! and builds nothing; a form removed is taken away. A still document costs
//! nothing.

use crate::editor::Editor;
use brickwright_core::document::Placed;
use brickwright_core::faces::seen;
use brickwright_core::Brick;
use brickwright_render::glam::{Mat4, Vec3};
use brickwright_render::{Gpu, Renderer};
use std::collections::BTreeMap;

/// The renderer's set for the backdrop. A form's set is its id plus one.
const BACKDROP: u32 = 0;

/// One form as shown: what it was built from, and its bricks.
struct Shown {
    placed: Placed,
    bricks: Vec<Brick>,
    faces: usize,
}

#[derive(Default)]
pub struct Stage {
    shown: BTreeMap<u32, Shown>,
    backdrop: Option<(usize, usize)>,
}

fn place(at: [i32; 3]) -> Mat4 {
    Mat4::from_translation(Vec3::from(at.map(|v| v as f32)))
}

impl Stage {
    /// Brings the renderer up to date with the editor. Returns whether
    /// anything changed, which is whether a frame needs drawing.
    pub fn sync(&mut self, editor: &Editor, gpu: &Gpu, renderer: &mut Renderer) -> bool {
        let mut changed = false;
        if self.backdrop.is_none() {
            let bricks = &editor.backdrop;
            let faces = if bricks.is_empty() {
                0
            } else {
                renderer.set_bricks(gpu, BACKDROP, bricks, &seen(bricks), Mat4::IDENTITY)
            };
            self.backdrop = Some((bricks.len(), faces));
            changed = true;
        }
        let gone: Vec<u32> =
            self.shown.keys().copied().filter(|id| editor.document.get(*id).is_none()).collect();
        for id in gone {
            self.shown.remove(&id);
            renderer.remove(id + 1);
            changed = true;
        }
        for placed in editor.document.forms() {
            match self.shown.get_mut(&placed.id) {
                Some(shown) if shown.placed == *placed => {}
                Some(shown)
                    if (shown.placed.form, shown.placed.colour) == (placed.form, placed.colour) =>
                {
                    renderer.set_model(placed.id + 1, place(placed.at));
                    shown.placed = *placed;
                    changed = true;
                }
                _ => {
                    let bricks = placed.bricks();
                    let faces = renderer.set_bricks(
                        gpu,
                        placed.id + 1,
                        &bricks,
                        &seen(&bricks),
                        place(placed.at),
                    );
                    self.shown.insert(placed.id, Shown { placed: *placed, bricks, faces });
                    changed = true;
                }
            }
        }
        changed
    }

    /// How many bricks are shown, and how many faces the card was given.
    pub fn counts(&self) -> (usize, usize) {
        let (bricks, faces) = self.backdrop.unwrap_or((0, 0));
        self.shown
            .values()
            .fold((bricks, faces), |(b, f), shown| (b + shown.bricks.len(), f + shown.faces))
    }

    /// The form a ray from `eye` along `direction` meets first, and how far
    /// along the ray. A brick is taken as its box, which for picking a form
    /// is near enough.
    pub fn pick(&self, eye: Vec3, direction: Vec3) -> Option<(u32, f32)> {
        let mut nearest: Option<(u32, f32)> = None;
        for (id, shown) in &self.shown {
            // The ray in the form's own frame.
            let origin = eye - Vec3::from(shown.placed.at.map(|v| v as f32));
            for brick in &shown.bricks {
                let low = Vec3::from(brick.min.map(|v| v as f32));
                let high = Vec3::from(brick.max().map(|v| v as f32));
                if let Some(t) = ray_box(origin, direction, low, high) {
                    if nearest.is_none_or(|(_, best)| t < best) {
                        nearest = Some((*id, t));
                    }
                }
            }
        }
        nearest
    }
}

/// How far along a ray it enters a box, if it does: the slab method, which
/// narrows the stretch of the ray inside the box one axis at a time.
/// https://tavianator.com/2011/ray_box.html
fn ray_box(origin: Vec3, direction: Vec3, low: Vec3, high: Vec3) -> Option<f32> {
    let (mut enter, mut leave) = (0.0f32, f32::INFINITY);
    for a in 0..3 {
        let (t0, t1) = ((low[a] - origin[a]) / direction[a], (high[a] - origin[a]) / direction[a]);
        enter = enter.max(t0.min(t1));
        leave = leave.min(t0.max(t1));
    }
    (enter <= leave).then_some(enter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_box_where_it_enters_it() {
        let (low, high) = (Vec3::new(1.0, -1.0, -1.0), Vec3::new(3.0, 1.0, 1.0));
        assert_eq!(ray_box(Vec3::ZERO, Vec3::X, low, high), Some(1.0));
        assert_eq!(ray_box(Vec3::ZERO, -Vec3::X, low, high), None, "behind the ray");
        assert_eq!(ray_box(Vec3::new(0.0, 5.0, 0.0), Vec3::X, low, high), None, "beside it");
        let slanted = Vec3::new(1.0, 0.2, 0.1).normalize();
        assert!(ray_box(Vec3::ZERO, slanted, low, high).is_some());
        assert_eq!(ray_box(Vec3::new(2.0, 0.0, 0.0), Vec3::Z, low, high), Some(0.0), "from inside");
    }
}
