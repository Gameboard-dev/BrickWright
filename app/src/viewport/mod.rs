//! The view: the mouse and keys in it, and what is drawn over the scene.
//!
//! One place handles every click and drag in the view, so the camera, the
//! forms and their handles never disagree about whose drag it is. A press
//! takes hold of the first of these it finds under it:
//!
//! 1. a ring of the gyroscope, shown while the turning key is held where
//!    whole grids are worked on: turns the selected grid, and every form
//!    on it, by any angle;
//!
//! 2. an arrow, shown while its key is held: within a grid, moves the
//!    selected forms along one of the grid's axes by whole microbricks;
//!    for whole grids, moves the grid along one of the world's axes;
//!
//! 3. a blue dot of the selected form: moves one side of it, or with
//!    Shift resizes the form evenly; each other selected form with a dot
//!    for the same setting on the same side is resized alike;
//!
//! 4. a form: moves it on its grid, along the ground, or up and down with
//!    Shift;
//!
//! 5. nothing.
//!
//! A press that lets go without moving is a click, which selects. The
//! other buttons are the camera's: a right-drag turns it, a middle-drag
//! slides it, and the wheel brings it nearer what the pointer is on.
//!
//! A grid is free: it stands at any place and any angle. A form keeps to
//! its grid's lattice: whole microbricks and quarter turns. So the rings,
//! which turn by any angle, act on whole grids alone. Within a grid, the
//! arrows and a drag of a form move forms by whole microbricks; for whole
//! grids, they move the grid.
//!
//! The arrows and rings are red, green and blue for x, y and z. They are
//! drawn by egui over the scene, at the screen places of points of the
//! world: they are few, and always in front. The dots and the rulers'
//! lines are marks, which the renderer draws in the scene, hidden where a
//! brick stands in front of them (see `brickwright_render::Mark`).
//!
//! Within a grid, the turning key turns the selected form on its grid, by
//! quarter turns: a tap about the upright, and a hold by the face of a
//! box the cursor chooses (see [`crate::viewport::turning`]).
//!
//! The keys are those of the controls table (see [`crate::menus::controls`]).

use crate::editor::stage::{Hit, Stage, CARRIED};
use crate::editor::{Command, Editor};
use crate::menus::controls::{Action, Controls};
use crate::panel::Panel;
use crate::tools::cut::{Slicing, Step};
use crate::viewport::fly::Fly;
use crate::viewport::turning::{about_upright, along, face_at, face_name, standing, up_of, HOLD};
use crate::viewport::view::View;
use brickwright_core::brick::shape::{across, axes_of};
use brickwright_core::document::overlap::raised;
use brickwright_core::document::{cells, kept, microbricks, Document, Grid, Placed, CELLS, UPRIGHT};
use brickwright_core::form::{Form, Handle};
use brickwright_render::glam::{Quat, Vec2, Vec3};
use brickwright_render::{ball, line, Mark};

mod drag;
mod draw;
pub mod fly;
mod handles;
#[cfg(test)]
mod tests;
pub mod turning;
pub mod view;

use drag::*;
use draw::*;
use handles::*;

/// How near a press must be to a dot, an arrow or a ring to take hold of
/// it, in points.
const REACH: f32 = 10.0;
/// How far a press may move and still be a click, in points.
const CLICK: f32 = 4.0;
/// How long an arrow is, and how wide a ring, as a share of the distance
/// from the eye: they stay the same size on the screen at any zoom.
const ARROW: f32 = 0.13;
const RING: f32 = 0.10;
/// How far the box of faces stands off the form's own box, in microbricks.
const CASE: f32 = 0.5;
/// How far off the camera takes the scene to be where the pointer is on
/// nothing, in microbricks: for sliding and for the wheel.
const FAR: f32 = 100.0;
/// How far the wheel scrolls for one notch, in points.
const NOTCH: f32 = 50.0;

/// How wide the lines of a grid's frame are, in points, while grids are
/// looked into.
const FRAME: f32 = 2.0;

/// A dot on a form: its radius in points of the screen, and its colour
/// and how opaque it is, first as it stands and then with the pointer
/// over it.
const DOT: f32 = 9.0;
/// How far a dot's middle is from its side of the form, in points.
const DOT_OFF: f32 = 20.0;
const DOT_LOOKS: [([u8; 3], f32); 2] = [([60, 130, 255], 0.8), ([150, 200, 255], 1.0)];
/// The same for a dot that sets a size of the whole form, where the
/// form's other dots are control points: orange, to be told from them.
const SIZING_LOOKS: [([u8; 3], f32); 2] = [([255, 140, 40], 0.8), ([255, 195, 130], 1.0)];
/// The double arrow over the chosen control point, which shows its pull:
/// how far each of its heads is from the point with no pull, and how much
/// further for each hundredth of pull, in microbricks.
const PULL_ARROW: [f32; 2] = [1.5, 0.08];
const WHITE: egui::Color32 = egui::Color32::from_rgb(245, 245, 245);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 30, 30);
/// The cube of faces: the face chosen, the others, and the outline of the
/// way the form's top faces now.
/// Both are 30% there, so the form shows through its box.
const CHOSEN: egui::Color32 = egui::Color32::from_rgba_premultiplied(72, 52, 8, 77);
const OTHER: egui::Color32 = egui::Color32::from_rgba_premultiplied(12, 13, 16, 77);
const NOW: egui::Color32 = egui::Color32::from_rgb(90, 170, 255);
/// Red for x, green for y, blue for z.
const AXIS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(225, 65, 55),
    egui::Color32::from_rgb(70, 185, 75),
    egui::Color32::from_rgb(65, 120, 235),
];
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// The keys that fly the camera, each with its direction: right, forward, up.
const FLY: [(Action, [f32; 3]); 6] = [
    (Action::Right, [1.0, 0.0, 0.0]),
    (Action::Left, [-1.0, 0.0, 0.0]),
    (Action::Forward, [0.0, 1.0, 0.0]),
    (Action::Back, [0.0, -1.0, 0.0]),
    (Action::Up, [0.0, 0.0, 1.0]),
    (Action::Down, [0.0, 0.0, -1.0]),
];

/// The grids of the forms selected, each once, by id.
fn chosen_grids(editor: &Editor) -> Vec<Grid> {
    let mut grids: Vec<u32> = editor.chosen().iter().filter_map(|id| Some(editor.document.get(*id)?.grid)).collect();
    grids.sort_unstable();
    grids.dedup();
    grids.into_iter().filter_map(|grid| editor.document.grid(grid).copied()).collect()
}

/// The flip key held: where the axes stand, which the pointer is over,
/// and whether one was clicked while the key was down.
#[derive(Clone, Copy, Default)]
struct Flipping {
    at: Option<egui::Pos2>,
    over: Option<usize>,
    clicked: bool,
}

#[derive(Default)]
pub struct Viewport {
    /// The lines and dots over the selected form, for the renderer to draw
    /// in the frame being made.
    pub marks: Vec<Mark>,
    /// The forms for the stage to make glow: those selected together,
    /// and those of the grid pointed at while grids are looked into.
    pub glowing: Vec<u32>,
    /// The form carried in from the panel's list, as it would be placed
    /// if let go now, with the grid it would stand on: for the stage to
    /// show in the frame being made.
    pub carried: Option<(Placed, Grid)>,
    drag: Drag,
    /// What is selected with what the drag has hold of.
    others: Others,
    /// The slice tool, while it is on (see [`crate::tools::cut`]).
    slicing: Option<Slicing>,
    /// The form the slice tool is cutting and how it is shown, for the
    /// stage to show in the frame being made.
    pub sliced: Option<(u32, brickwright_render::Slice)>,
    /// The brick the rulers are along, in place of the whole form: the
    /// one double-clicked while they were on, with the form as it was
    /// then. It is measured until the form is clicked or changed.
    measured: Option<(Placed, Hit)>,
    /// When the turning key went down, while it is down.
    turning: Option<f64>,
    /// While the flip key is held, where the pointer was when it went
    /// down: the axes to flip the selected forms along are shown there.
    flipping: Option<Flipping>,
    /// How far off the scene was under the pointer when the middle button
    /// went down: a slide keeps that point under the pointer.
    depth: f32,
    /// The control point chosen, by taking hold of its dot: its form, and
    /// the setting the dot moves. A double arrow over it shows its pull,
    /// which the wheel changes.
    chosen: Option<(u32, usize)>,
    /// How far the wheel has turned towards the chosen point's next
    /// step, in notches.
    turned: f32,
}

/// A place or a corner on a grid, in cells, as a point of the view, in
/// microbricks: the one way from the document's unit to the view's.
fn vec3(v: [i32; 3]) -> Vec3 {
    Vec3::from(v.map(microbricks))
}

/// Where a form let go at a point of the screen would stand: the form as
/// it would be placed, with its id [`CARRIED`], and the grid it would
/// stand on. It stands with its middle under the pointer and its foot on
/// the plane of the grid it goes `onto`, or on the ground where it gets a
/// grid of its own. It is the form as it starts (see [`crate::panel::previews`]).
/// Nothing, if the pointer is not over that plane.
fn landing(onto: Option<&Grid>, view: &View, form: Form, at: Vec2) -> Option<(Placed, Grid)> {
    let placed = *Document::of(form).forms().first()?;
    let (low, high) = placed.bounds();
    // A new grid is level, and where it stands is where the form does.
    let ground = Grid { id: 0, at: [0.0; 3], turn: UPRIGHT };
    let grid = onto.copied().unwrap_or(ground);
    let turn = Quat::from_array(grid.turn);
    let met = view.on_plane(at, Vec3::from(grid.at), turn * Vec3::Z)?;
    let on_grid = turn.inverse() * (met - Vec3::from(grid.at));
    let middle = (vec3(low) + vec3(high)) / 2.0;
    let place = [cells(f64::from(on_grid.x - middle.x)), cells(f64::from(on_grid.y - middle.y)), -low[2]];
    Some((Placed { id: CARRIED, at: place, ..placed }, grid))
}

impl Viewport {
    /// Handles this frame's mouse and keys in the view and draws what
    /// stands over the scene. `rect` is the part of the window the panel
    /// leaves. With `keys` off, the keys do nothing: the controls menu is
    /// open and is reading them.
    ///
    /// Returns whether the camera is flying or coming to rest. A key held down sends no
    /// events of its own, so whoever draws the frames must draw the next
    /// one without waiting for an event, or the flight stops and starts.
    #[expect(
        clippy::too_many_arguments,
        reason = "the editor, stage, camera, panel and controls are each owned elsewhere in the shell and borrowed apart for the frame"
    )]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: &mut Editor,
        stage: &Stage,
        fly: &mut Fly,
        panel: &mut Panel,
        controls: &Controls,
        keys: bool,
        seconds: f32,
    ) -> bool {
        // The view is the whole window as the renderer draws it; the panel
        // covers its left edge.
        let screen = ctx.viewport_rect();
        let view = View::new(&fly.camera(), Vec2::new(screen.width(), screen.height()));
        let pointer = ctx.input(|input| input.pointer.clone());
        let at = pointer.latest_pos().map(|p| Vec2::new(p.x, p.y));
        let over_view = pointer.latest_pos().is_some_and(|p| rect.contains(p)) && !ctx.egui_wants_pointer_input();

        // Keys typed into a box of the panel are not the view's.
        let keys = keys && !ctx.egui_wants_keyboard_input();
        let held = |action: Action| keys && ctx.input(|input| controls.held(input, action));
        let arrows = held(Action::Arrows);
        // Whether whole grids are worked on, or the forms within one.
        let whole = panel.whole;
        // The turning key: a tap is a quarter turn, and a hold shows the
        // gyroscope and the cube of faces (see `crate::viewport::turning`).
        let (now, shift) = ctx.input(|input| (input.time, input.modifiers.shift));
        let ray = at.map(|at| view.ray(at));
        // What the pointer is on, picked once a frame at the most: the grids
        // looked into, the pointer's look, a double click and the wheel all
        // ask it of this one ray, and a pick goes through every form.
        let here = std::cell::OnceCell::new();
        let hit_here = || *here.get_or_init(|| ray.and_then(|ray| stage.pick(view.eye, ray)));
        self.marks.clear();
        // While grids are looked into, the grid of the form under the
        // pointer: its forms glow, and its box is drawn.
        let pointed = (panel.debug && over_view).then(hit_here).flatten();
        let pointed = pointed.and_then(|hit| editor.document.get(hit.id));
        // Forms selected show it by their dots alone, and do not glow.
        // Where whole grids are worked on, the grids selected are shown by
        // their boxes: a grid is what is selected, not its forms.
        self.glowing = Vec::new();
        if panel.whole {
            for grid in chosen_grids(editor) {
                if let Some((low, high)) = editor.document.grid_bounds(grid.id) {
                    self.marks.extend(frame(grid, low, high));
                }
            }
        }
        if let Some(grid) = pointed.and_then(|placed| editor.document.grid(placed.grid)) {
            if let Some((low, high)) = editor.document.grid_bounds(grid.id) {
                self.marks.extend(frame(*grid, low, high));
            }
            self.glowing.extend(editor.document.on_grid(grid.id).map(|placed| placed.id));
        }
        let since = match (held(Action::Rings), self.turning) {
            (true, None) => *self.turning.insert(now),
            (true, Some(since)) => since,
            (false, Some(since)) => {
                self.turning = None;
                // Every form selected is turned, each by its own box.
                let forms = if whole { Vec::new() } else { active(editor) };
                let turns = forms.into_iter().filter_map(|(placed, _, stand)| {
                    let by = match (now - since < HOLD, ray) {
                        // A tap: clockwise seen from above, or the other
                        // way with Shift.
                        (true, _) => about_upright(!shift),
                        (false, Some(ray)) => standing(up_of(placed.quarter), stand.face(&placed, &view, ray)),
                        (false, None) => return None,
                    };
                    Some(Command::Turn { id: placed.id, by })
                });
                let mut first = true;
                for turn in turns.collect::<Vec<_>>() {
                    // Not refused: the form is there, and any turn is one.
                    // One step of undo for them all.
                    let _ = if std::mem::take(&mut first) { editor.apply(turn) } else { editor.apply_more(turn) };
                }
                now
            },
            (false, None) => now,
        };
        // Held, the key shows the rings that turn a whole grid, or the box
        // whose faces stand a form another way on its grid.
        let holding = self.turning.is_some() && now - since >= HOLD;
        let rings = holding && whole;
        // The flip key: while it is held, the three axes show where the
        // pointer was when it went down, and a click on one flips every
        // selected form along that axis of its grid, as one step. They go
        // when the key is let go.
        // Let go over a button, it flips along that axis too, unless a
        // click already flipped while the key was down: a click on X and
        // letting go over X is one flip, not two that undo each other.
        let mut flip = None;
        match (held(Action::Flip), self.flipping) {
            (true, None) => self.flipping = Some(Flipping { at: pointer.latest_pos(), ..Flipping::default() }),
            (false, Some(flipping)) => {
                self.flipping = None;
                flip = flipping.over.filter(|_| !flipping.clicked);
            },
            _ => {},
        }
        let chosen = !editor.chosen().is_empty();
        if let Some(flipping) = self.flipping.as_mut().filter(|_| chosen) {
            let at = flipping.at.unwrap_or(rect.center());
            let (clicked, over) = crate::ui::axes(ctx, at, &crate::text::panel("flip_title"));
            flipping.over = over;
            flipping.clicked |= clicked.is_some();
            flip = flip.or(clicked);
        }
        if let Some(axis) = flip {
            for (n, id) in editor.chosen().into_iter().enumerate() {
                if let Some(placed) = editor.document.get(id).copied() {
                    // Not refused: any form can be flipped.
                    let _ = editor.change_as(crate::menus::console::flipped(&placed, axis), n == 0);
                }
            }
        }
        let flying = keys && self.keys(ctx, editor, fly, panel, controls, seconds);
        // How far off the scene is under the pointer, and the way to it.
        let under = |at: Vec2| (view.ray(at), hit_here().map_or(FAR, |hit| hit.far));
        // The slice tool, started and stopped by its button, has the
        // pointer's presses, the wheel while it puts a plane, and Escape.
        match (panel.slicing, &self.slicing) {
            (true, None) => self.slicing = editor.selected.map(Slicing::new),
            (false, Some(_)) => self.slicing = None,
            _ => {},
        }
        let scroll = ctx.input(|input| input.smooth_scroll_delta.y);
        // A press the tool used is not used again below; one that left the
        // tool, on another form or on the ground, is a click as any other.
        let mut used = false;
        if let Some(slicing) = &mut self.slicing {
            let pressed = pointer.primary_pressed() && over_view;
            // A right click, not a right drag, which turns the camera.
            let skip = pointer.button_clicked(egui::PointerButton::Secondary) && over_view;
            let notches = if over_view && slicing.placing() { scroll / NOTCH } else { 0.0 };
            let escape = keys && ctx.input(|input| input.key_pressed(egui::Key::Escape));
            let place = at.filter(|_| over_view);
            match slicing.frame(editor, stage, &view, place, pressed, skip, notches, escape) {
                Step::Going(slice) => {
                    self.sliced = Some((slicing.id(), slice));
                    used = pressed;
                },
                Step::Done(cut) => {
                    if let Some(cut) = cut {
                        let _ = editor.apply(*cut);
                    }
                    self.slicing = None;
                    used = pressed;
                },
                Step::Left => self.slicing = None,
            }
        }
        panel.slicing = self.slicing.is_some();
        // Whether the tool is on, and whether it is putting a plane.
        let slicing = self.slicing.as_ref().map(Slicing::placing);
        if let (true, Some(at)) = (over_view, at) {
            // While a control point is chosen the wheel changes its pull,
            // wherever the pointer is, and the view stays where it is.
            let pulled = chosen_dot(editor, self.chosen);
            match pulled {
                Some((placed, _, handle)) if scroll != 0.0 => {
                    self.turned += scroll / NOTCH;
                    let (steps, (setting, gain)) =
                        (self.turned.trunc(), handle.wheel.expect("a chosen dot has a wheel"));
                    self.turned -= steps;
                    let mut form = placed.form;
                    form.set(setting, form.get(setting) + gain * steps as i64);
                    match &mut self.drag {
                        // A drag goes on from the form as it is now pulled.
                        Drag::Side { was, .. } => was.form.set(setting, form.get(setting)),
                        _ => {
                            let _ = editor.apply(Command::Shape { id: placed.id, form });
                        },
                    }
                },
                None if scroll != 0.0 && slicing != Some(true) => {
                    let (ray, depth) = under(at);
                    fly.zoom_by(scroll / NOTCH, ray, depth);
                },
                _ => {},
            }
            if pointer.button_pressed(egui::PointerButton::Middle) {
                self.depth = under(at).1;
            }
            let delta = pointer.delta();
            if pointer.secondary_down() {
                fly.turn_by(delta.x, delta.y);
            }
            if pointer.middle_down() {
                fly.slide_by(delta.x, delta.y, self.depth, screen.height());
            }
        }

        // While the slice tool is on, a press is its own.
        let pressed = pointer.primary_pressed() && over_view && slicing.is_none() && !used;
        // While a form's picture is being placed (`/set_preview`, in a
        // build for development), a press is the chooser's.
        #[cfg(feature = "dev")]
        let previewing = choose_preview(ctx, rect, &mut self.marks, editor, panel, &view, at, pressed);
        #[cfg(not(feature = "dev"))]
        let previewing = false;
        if let (true, Some(at)) = (pressed && !previewing, at) {
            // A click puts the rulers back along the whole form.
            self.measured = None;
            // With the panel's tool on, a rectangle to select with, before
            // any dot, arrow or form under the pointer.
            self.drag = match panel.selecting {
                true => Drag::Box { from: at, moved: 0.0 },
                false => press(editor, stage, &view, self.chosen, at, shift, whole, arrows, rings),
            };
            let (id, grid) = match self.drag {
                Drag::Form { id, alone, .. } => (Some(id), alone.map(|grid| grid.id)),
                Drag::Arrow { was, form, .. } => (form.map(|placed| placed.id), Some(was.id)),
                Drag::Ring { was, .. } => (None, Some(was.id)),
                Drag::Side { was, .. } => (Some(was.id), None),
                _ => (None, None),
            };
            self.others = Others::of(editor, whole, id, grid);
            // A control point's dot, taken hold of, is the point chosen:
            // a dot that moves two ways, or one of the dots tied to it
            // and shown with it, as a path's handles are. A press on
            // anything else lets the point go: its handles are put away,
            // and the wheel moves the view again.
            (self.chosen, self.turned) = match self.drag {
                Drag::Side { handle, was, .. } if handle.folded => (handle.tied.map(|anchor| (was.id, anchor)), 0.0),
                Drag::Side { handle, was, .. } if handle.also.is_some() => (Some((was.id, handle.setting)), 0.0),
                _ => (None, 0.0),
            };
        }
        if let (true, Some(at)) = (pointer.primary_down(), at) {
            let delta = pointer.delta();
            self.dragged(editor, &view, at, Vec2::new(delta.x, delta.y), shift);
        }
        if pointer.primary_released() {
            if let Some(at) = at {
                match self.drag {
                    Drag::Empty { moved } | Drag::Form { moved, .. } | Drag::Box { moved, .. } if moved < CLICK => {
                        click(editor, stage, &view, panel, at, shift)
                    },
                    // The forms whose middles are in the rectangle, or
                    // for whole grids every form of theirs.
                    Drag::Box { from, .. } => {
                        let (low, high) = (from.min(at), from.max(at));
                        let within = |placed: &&Placed| {
                            let Some(grid) = editor.document.grid(placed.grid) else {
                                return false;
                            };
                            let (a, b) = placed.bounds();
                            let middle = (vec3(a) + vec3(b)) / 2.0 + vec3(placed.at);
                            let seen = view.on_screen(Vec3::from(grid.in_world(middle.to_array())));
                            seen.is_some_and(|p| p.cmpge(low).all() && p.cmple(high).all())
                        };
                        let inside = editor.document.forms().iter().filter(within);
                        let ids = inside.flat_map(|placed| editor.group(placed.id, whole)).collect();
                        let _ = editor.apply(Command::Choose { ids, toggle: false });
                        // The tool is for the one rectangle.
                        panel.selecting = false;
                    },
                    _ => {},
                }
            }
            self.drag = Drag::Nothing;
        }

        // A form carried from the panel's list is shown where it would
        // stand, and is added there when it is let go. Not yet over the
        // view, it is its picture under the pointer. Let go anywhere but
        // over the view, it is not added.
        if let Some((form, dropped)) = panel.carried {
            let over = at.filter(|at| rect.contains(egui::pos2(at.x, at.y)));
            let onto = panel.onto(editor).and_then(|id| editor.document.grid(id));
            let started = editor.previews.form(form);
            let landed = over.zip(started).and_then(|(at, started)| landing(onto, &view, started, at));
            // On a grid with forms, it is shown set down clear of them, as
            // it will be added.
            let clear = |(placed, grid): (Placed, Grid)| match onto {
                Some(on) => (raised(&editor.document, Placed { grid: on.id, ..placed }), grid),
                None => (placed, grid),
            };
            match landed.map(clear) {
                Some((placed, _)) if dropped => panel.add(editor, form, Some(placed.at)),
                Some(landed) => self.carried = Some(landed),
                None => panel.thumb(form).into_iter().for_each(|form| crate::ui::carried(ctx, form)),
            }
            if dropped || !pointer.primary_down() {
                panel.carried = None;
            }
        }

        // Over the view and not over the panel.
        let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(rect);
        if let (Drag::Box { from, .. }, Some(at)) = (self.drag, at) {
            let drawn = egui::Rect::from_two_pos(egui::pos2(from.x, from.y), egui::pos2(at.x, at.y));
            let stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
            painter.rect_stroke(drawn, 0.0, stroke, egui::StrokeKind::Middle);
        }
        let scale = ctx.pixels_per_point();
        // The dot the pointer is over, or the one being dragged: it is
        // lit, and the pointer shows that it can be taken hold of.
        // What the pointer has hold of, or would take hold of if pressed:
        // a ring, an arrow or a dot. The pointer shows which way it moves,
        // and a dot is lit.
        let held = match (self.drag, at) {
            (Drag::Nothing, Some(at)) if over_view => {
                grip(editor, stage, &view, self.chosen, at, whole, arrows, rings).map(|grip| (grip, false))
            },
            (Drag::Side { .. } | Drag::Arrow { .. } | Drag::Ring { .. }, _) => Some((self.drag, true)),
            _ => None,
        };
        // Over a form, or dragging one, the pointer is the move arrows:
        // a form is moved by taking hold of it. A dot, an arrow or a ring
        // under the pointer shows its own way instead.
        let on_form = match (self.drag, ray) {
            (Drag::Form { .. }, _) => true,
            (Drag::Nothing, Some(_)) if over_view => hit_here().is_some(),
            _ => false,
        };
        let icon = held.and_then(|(grip, _)| pointer_for(&view, &grip, at));
        if let Some(icon) = icon.or(on_form.then_some(egui::CursorIcon::Move)) {
            ctx.set_cursor_icon(icon);
        }
        let lit = match held {
            Some((Drag::Side { handle, was, .. }, _)) => Some((was.id, handle)),
            _ => None,
        };
        let rulers = panel.rulers;
        // A double click on a brick, with the rulers on, puts them along
        // that brick alone. Its first click selected the brick's form.
        let twice = pointer.button_double_clicked(egui::PointerButton::Primary) && over_view;
        if twice && rulers {
            let hit = hit_here();
            self.measured = hit.and_then(|hit| Some((*editor.document.get(hit.id)?, hit)));
        }
        // The brick is the one measured only while its form is selected
        // and as it was.
        let now = editor.selected().copied();
        self.measured = self.measured.filter(|(placed, _)| rulers && now == Some(*placed));
        let brick = self.measured.map(|(_, hit)| hit);
        let chosen = chosen_dot(editor, self.chosen).map(|(.., handle)| handle);
        let picked = self.chosen;
        let shown = Shown { whole, rulers, brick, arrows, rings, picked };
        // The slice tool's form shows its lines and no dots.
        if slicing.is_none() {
            draw(&painter, &mut self.marks, scale, lit, &view, editor, stage, shown);
        }
        if holding && !whole {
            faces(&painter, &view, editor, ray);
        }
        // While the slice tool is on, what to do next.
        let corner = rect.right_bottom() - egui::vec2(14.0, 14.0);
        let mut wheel = false;
        let hint = |words: String| {
            let words = egui::RichText::new(words).color(egui::Color32::WHITE);
            crate::ui::hint(ctx, egui::Align2::RIGHT_BOTTOM, corner, words);
        };
        if let Some(slicing) = &self.slicing {
            crate::ui::note(ctx, egui::Align2::RIGHT_BOTTOM, corner, &slicing.words(editor));
            // Over the form, the pointer is a mouse with its wheel while a
            // plane is put, which the wheel snaps; a cross while a part is
            // chosen, for which the wheel does nothing.
            if on_form {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                wheel = slicing.placing();
            }
        } else if let Drag::Form { upright, moved, .. } = self.drag {
            if moved >= CLICK {
                hint(crate::text::panel(if upright { "drag_level" } else { "drag_upright" }));
            }
        } else if chosen.is_some() && !whole {
            // With a control point chosen, what the wheel does to it.
            hint(crate::text::panel("pull_hint"));
        }
        // The system shows the picture as its own pointer. egui keeps it
        // from frame to frame, so it is taken away each frame it is not
        // wanted.
        ctx.set_cursor_image(if wheel { crate::tools::cut::pointer(ctx.pixels_per_point()) } else { None });
        flying
    }

    /// The keys of this frame. Returns whether a key that flies the camera
    /// is down.
    fn keys(
        &mut self,
        ctx: &egui::Context,
        editor: &mut Editor,
        fly: &mut Fly,
        panel: &mut Panel,
        controls: &Controls,
        seconds: f32,
    ) -> bool {
        let mut flying = false;
        let pressed: Vec<Action> = ctx.input(|input| {
            // The keys held, added up: two that are opposite come to none.
            let held = FLY.iter().filter(|(action, _)| controls.held(input, *action));
            let wish = held.fold([0.0; 3], |sum, (_, way)| [0, 1, 2].map(|a| sum[a] + way[a]));
            // Shift is the faster of its two speeds, as in the game.
            flying = fly.fly(wish, input.modifiers.shift, seconds);
            let once = [
                Action::SelectAll,
                Action::Undo,
                Action::Redo,
                Action::Remove,
                Action::Copy,
                Action::Paste,
                Action::Console,
            ];
            once.into_iter().filter(|action| controls.pressed(input, *action)).collect()
        });
        for action in pressed {
            let id = editor.selected;
            let command = match (action, id) {
                // Every form, on every grid. Copy then takes whole grids
                // or the forms alone as the panel says.
                (Action::SelectAll, _) => {
                    let ids = editor.document.forms().iter().map(|placed| placed.id).collect();
                    Command::Choose { ids, toggle: false }
                },
                (Action::Undo, _) => Command::Undo,
                (Action::Redo, _) => Command::Redo,
                // Every selected form, as one step.
                (Action::Remove, _) => {
                    for (n, id) in editor.chosen().into_iter().enumerate() {
                        let _ = editor.change_as(Command::Remove { id }, n == 0);
                    }
                    continue;
                },
                (Action::Copy, _) => {
                    let _ = editor.apply(Command::Copy { whole: panel.whole });
                    // And to the clipboard as a prefab, for the game.
                    #[cfg(not(target_arch = "wasm32"))]
                    if !editor.chosen().is_empty() {
                        let copied = crate::export::clipboard::copy(&editor.build_chosen());
                        panel.notices.result(copied);
                    }
                    continue;
                },
                // A prefab or a world copied in Explorer is opened. With
                // none there, what was copied here is pasted.
                (Action::Paste, _) => {
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(file) = crate::export::clipboard::file().filter(|file| !own(file)) {
                        panel.open(&file);
                        continue;
                    }
                    Command::Paste
                },
                (Action::Console, _) => {
                    panel.console.open();
                    continue;
                },
                _ => continue,
            };
            // None of these is refused: each acts on what is there, or
            // does nothing.
            let _ = editor.apply(command);
        }
        flying
    }
}
