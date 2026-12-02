//! The slice tool, which cuts a block out of the selected form by up to
//! three planes, one across each of its axes (see
//! `brickwright_core::solid::Block`).
//!
//! It goes axis by axis: x, then y, then z, each in the colour of its
//! axis. For each, the pointer over the form puts a plane across that
//! axis, shown as a line round the form's surface where the plane meets
//! it, and a click keeps the plane there. The parts the planes kept so far
//! split the form into are then chosen between: the part under the
//! pointer is darkened, and a click cuts it out, which ends the tool.
//! A right click passes over the step the tool is at, the plane or the
//! cut, and goes on to the next axis, whose plane splits the form further.
//! Escape leaves the tool with nothing cut, and so does a click on another
//! form or on the ground, which then selects as any click does.
//!
//! A plane snaps to the middle of the form at first. Each notch of the
//! wheel forward snaps it more finely: to quarters, eighths, and so on,
//! down to whole microbricks; back, more coarsely again. Wherever it
//! snaps, it is put on the nearest whole microbrick, where the cut's edge
//! will be. A cut is kept as shares of the form's box, so it grows with
//! the form: a sphere cut through its middle stays a dome.
//!
//! The axes are those of the form's bricks as it stands on its grid, so
//! that its x is the grid's x however the form is turned.
//!
//! While a plane is put, the pointer over the form is a mouse with its
//! wheel and an arrow either way ([`pointer`]), so that a player sees the
//! wheel has work to do. The system draws it as its own pointer, from a
//! picture in `assets/`, in place of the usual one.

use crate::editor::stage::{stands, Stage};
use crate::editor::{Command, Editor};
use crate::viewport::view::View;
use brickwright_core::document::microbricks;
use brickwright_render::glam::{Vec2, Vec3};
use brickwright_render::{Rows, Slice};

/// The pointer pictures, at the system's usual pointer size and twice it.
const POINTERS: [&[u8]; 2] = [
    include_bytes!("../../assets/wheel-pointer-32.png"),
    include_bytes!("../../assets/wheel-pointer-64.png"),
];

/// The mouse-and-wheel pointer, for a screen of `scale` pixels to the
/// point: the larger picture from one and a half up. Each is read once
/// and then shared, so egui's integration, which knows a pointer by its
/// pixels' place in memory, hands it to the system once. Its hot spot is
/// its middle. `None` only if a picture does not read, a fault in the
/// build: the usual pointer then shows.
pub fn pointer(scale: f32) -> Option<egui::CustomCursorImage> {
    static READ: std::sync::OnceLock<[Option<egui::CustomCursorImage>; 2]> = std::sync::OnceLock::new();
    let read = READ.get_or_init(|| {
        POINTERS.map(|png| {
            let (size, rgba) = crate::ui::rgba(png)?;
            let [width, height] = size.map(|side| u16::try_from(side).ok());
            Some(egui::CustomCursorImage {
                rgba: rgba.into(),
                size: [width?, height?],
                hotspot: [width? / 2, height? / 2],
            })
        })
    });
    read[usize::from(scale >= 1.5)].clone()
}

/// The tool at work on one form.
pub struct Slicing {
    /// The form being cut.
    id: u32,
    /// The axis whose plane is being put, or whose cut is being chosen.
    axis: usize,
    /// Whether the plane of `axis` is kept, and the part to cut out is
    /// being chosen.
    choosing: bool,
    /// The planes kept, in microbricks, in the frame of the form's bricks.
    planes: [Option<f64>; 3],
    /// How finely a plane snaps: to 2 to this power parts of the form,
    /// or where those are no larger than a microbrick, to microbricks.
    fine: u32,
    /// How far the wheel has turned towards its next notch.
    turned: f32,
}

/// What the tool comes to in a frame.
pub enum Step {
    /// It goes on, and the form is shown so.
    Going(Slice),
    /// It is done: with a cut to make, or with nothing cut. The cut is
    /// boxed, as it is a whole form and far larger than the rest.
    Done(Option<Box<Command>>),
    /// It is left by a click off its form, with nothing cut: the view
    /// carries the click out as it would any other.
    Left,
}

/// The finest that planes across a side of `size` microbricks snap to: the
/// power of two at which a part is no larger than a microbrick, where
/// they snap to microbricks instead.
fn finest(size: i32) -> u32 {
    (1..30).find(|power| 1 << power >= size).unwrap_or(30)
}

/// Where a plane across a side from `low` to `high` stands, put by the
/// pointer at `at` and snapped as finely as `fine` says: on a whole
/// microbrick strictly inside the side, or nowhere if the side is one
/// microbrick or none.
fn snapped(at: f64, low: i32, high: i32, fine: u32) -> Option<f64> {
    let size = high - low;
    if size < 2 {
        return None;
    }
    let (low, size) = (low as f64, size as f64);
    let within = |plane: f64| plane.clamp(low + 1.0, low + size - 1.0);
    if fine >= finest(size as i32) {
        return Some(within(at.round()));
    }
    let parts = (1u32 << fine) as f64;
    let part = ((at - low) / size * parts).round().clamp(1.0, parts - 1.0);
    // Rounded from the low end, half up, as the shader draws the rows.
    Some(within(low + (part / parts * size).round()))
}

/// The rows of every place a plane across `axis` of the box from `low` to
/// `high` can be put, snapped as finely as `fine` says: what [`snapped`]
/// gives, for the renderer to draw. None where the side has no room.
fn rows(axis: usize, low: i32, high: i32, fine: u32) -> Option<Rows> {
    let size = high - low;
    let parts = if fine >= finest(size) { size as u32 } else { 1 << fine };
    (size >= 2).then_some(Rows { axis, low: low as f32, size: size as f32, parts })
}

impl Slicing {
    pub fn new(id: u32) -> Slicing {
        Slicing { id, axis: 0, choosing: false, planes: [None; 3], fine: 1, turned: 0.0 }
    }

    /// The form being cut.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Whether a plane is being put, which the wheel snaps: the view does
    /// not zoom then.
    pub fn placing(&self) -> bool {
        !self.choosing
    }

    /// One frame of the tool: the pointer at `at` over the view, whether
    /// it was pressed there, whether the right button was clicked, the
    /// wheel's notches forward, and whether Escape was pressed. The tool
    /// stops if its form is no longer the one selected.
    #[expect(
        clippy::too_many_arguments,
        reason = "the frame's pointer, buttons, wheel and keys come from egui's input one by one, and the editor, stage and view from their owners"
    )]
    pub fn frame(
        &mut self,
        editor: &Editor,
        stage: &Stage,
        view: &View,
        at: Option<Vec2>,
        pressed: bool,
        skip: bool,
        notches: f32,
        escape: bool,
    ) -> Step {
        let placed = editor.selected().copied().filter(|placed| placed.id == self.id);
        let Some((placed, grid)) = placed.and_then(|placed| Some((placed, *editor.document.grid(placed.grid)?))) else {
            return Step::Done(None);
        };
        if escape {
            return Step::Done(None);
        }
        if skip {
            // The plane, or the cut, is passed over.
            (self.axis, self.choosing) = (self.axis + 1, false);
            if self.axis == 3 {
                return Step::Done(None);
            }
        }
        let (low, high, _) = placed.cutting();
        // The point of the form under the pointer, in the frame of its
        // bricks, in microbricks as the box it is cut in is: the bricks
        // are in cells.
        let back = stands(&grid, placed.at, None).inverse();
        let point = at.and_then(|at| {
            let ray = view.ray(at);
            let hit = stage.pick(view.eye, ray).filter(|hit| hit.id == self.id)?;
            Some(back.transform_point3(view.eye + ray * hit.far) * microbricks(1))
        });
        if pressed && point.is_none() {
            return Step::Left;
        }
        let planes = self.planes.map(|plane| plane.map(|p| p as f32));
        let mut shown = Slice { planes, ..Slice::default() };
        if self.choosing {
            let Some(point) = point else { return Step::Going(shown) };
            // The part under the pointer: along each axis with a plane,
            // the side of it the point is on.
            let sides: [Option<(f64, bool)>; 3] =
                std::array::from_fn(|a| self.planes[a].map(|plane| (plane, point[a] as f64 > plane)));
            let ends = |a: usize| match sides[a] {
                Some((plane, true)) => (plane as f32, high[a] as f32 + 1.0),
                Some((plane, false)) => (low[a] as f32 - 1.0, plane as f32),
                None => (low[a] as f32 - 1.0, high[a] as f32 + 1.0),
            };
            let [x, y, z] = [0, 1, 2].map(ends);
            shown.shade = Some((Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1)));
            if pressed {
                let form = placed.form.with_cut(placed.block(sides));
                return Step::Done(form.map(|form| Box::new(Command::Shape { id: self.id, form })));
            }
            return Step::Going(shown);
        }
        let axis = self.axis;
        let most = finest(high[axis] - low[axis]);
        self.turned += notches;
        let steps = self.turned.trunc();
        self.turned -= steps;
        self.fine = (self.fine.min(most) as i32 + steps as i32).clamp(1, most as i32) as u32;
        shown.rows = rows(axis, low[axis], high[axis], self.fine);
        let plane = point.and_then(|point| snapped(point[axis] as f64, low[axis], high[axis], self.fine));
        if let Some(plane) = plane {
            shown.planes[axis] = Some(plane as f32);
            if pressed {
                self.planes[axis] = Some(plane);
                self.choosing = true;
            }
        }
        Step::Going(shown)
    }

    /// What the corner of the view says to do now, as
    /// [`crate::ui::written`] reads it.
    pub fn words(&self, editor: &Editor) -> String {
        let axis = ["X", "Y", "Z"][self.axis];
        if self.choosing {
            return crate::text::panel("slice_choose");
        }
        let side = editor.selected().map(|placed| {
            let (low, high, _) = placed.cutting();
            high[self.axis] - low[self.axis]
        });
        let fine = self.fine.min(finest(side.unwrap_or(2)));
        let snap = match (fine, side.is_some_and(|side| fine >= finest(side))) {
            (_, true) => crate::text::panel("slice_microbricks"),
            (1, false) => crate::text::panel("slice_middle"),
            (power, false) => {
                crate::text::words!("panel", "slice_parts", parts = 1u32 << power)
            },
        };
        let colour = crate::text::panel(&format!("slice_colour_{}", self.axis));
        crate::text::words!("panel", "slice_place", axis = axis, colour = colour, snap = snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both pointer pictures read, square, the larger twice the other,
    /// with the hot spot at the middle; the same one is handed out each
    /// time, so it goes to the system once.
    #[test]
    fn the_wheel_pointer_reads_once_at_each_size() {
        let (small, large) = (pointer(1.0).unwrap(), pointer(2.0).unwrap());
        assert_eq!((small.size, small.hotspot), ([32, 32], [16, 16]));
        assert_eq!((large.size, large.hotspot), ([64, 64], [32, 32]));
        assert_eq!(small.rgba.len(), 32 * 32 * 4);
        assert!(std::sync::Arc::ptr_eq(&small.rgba, &pointer(1.25).unwrap().rgba));
        assert!(small.rgba.chunks(4).any(|p| p[3] == 0) && small.rgba.chunks(4).any(|p| p[3] == 255));
    }

    /// A plane snaps to the middle at first, then finer to quarters and
    /// on to whole microbricks, and is always on a whole microbrick
    /// strictly inside the side.
    #[test]
    fn a_plane_snaps_as_finely_as_asked() {
        // A side of 16 from -8: the middle is 0, the quarters -4, 0, 4.
        assert_eq!(snapped(-1.4, -8, 8, 1), Some(0.0));
        assert_eq!(snapped(6.9, -8, 8, 1), Some(0.0));
        assert_eq!(snapped(-5.0, -8, 8, 2), Some(-4.0));
        assert_eq!(snapped(5.2, -8, 8, 3), Some(6.0));
        // At 16 parts a part is a microbrick: as finely as there is.
        assert_eq!(finest(16), 4);
        assert_eq!(snapped(5.4, -8, 8, 4), Some(5.0));
        assert_eq!(snapped(-7.9, -8, 8, 4), Some(-7.0), "never on the side itself");
        // An odd side's middle is on a whole microbrick.
        assert_eq!(snapped(0.0, 0, 5, 1), Some(3.0));
        assert_eq!(snapped(0.4, 0, 1, 1), None, "no room inside one microbrick");
    }

    /// The rows drawn are every place a plane snaps to, as the shader
    /// works them out from the rows it is given, and nowhere else.
    #[test]
    fn the_rows_are_where_a_plane_can_snap() {
        for (low, high) in [(-8, 8), (0, 5), (-13, 24), (3, 40)] {
            for fine in 1..=finest(high - low) {
                let rows = rows(0, low, high, fine).unwrap();
                let (from, size, parts) = (rows.low as f64, rows.size as f64, rows.parts as f64);
                // As the shader rounds: half up, from the low end.
                let drawn: Vec<f64> =
                    (1..rows.parts).map(|share| from + (size * share as f64 / parts + 0.5).floor()).collect();
                let mut snaps: Vec<f64> =
                    (low * 10..=high * 10).filter_map(|tenth| snapped(tenth as f64 / 10.0, low, high, fine)).collect();
                snaps.dedup();
                assert_eq!(snaps, drawn, "{low} to {high}, fine {fine}");
            }
        }
    }
}
