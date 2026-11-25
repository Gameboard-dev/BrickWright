//! The view: the mouse and keys in it, and what is drawn over the scene.
//!
//! One place handles every click and drag in the view, so the camera, the
//! forms and their handles never disagree about whose drag it is. A press
//! takes hold of the first of these it finds under it:
//!
//! 1. a ring of the gyroscope, shown while R is held: turns the form;
//! 2. an arrow, shown while M is held: moves the form along one axis;
//! 3. a white dot of the selected form: moves one side of it;
//! 4. a form: moves it along the ground, or up and down with Shift;
//! 5. nothing: turns the camera.
//!
//! A press that lets go without moving is a click, which selects.
//!
//! The arrows and rings are red, green and blue for x, y and z. They, the
//! dots and the rulers are drawn by egui over the scene, at the screen
//! places of points of the world. They are few, and always in front.

use crate::editor::{Command, Editor};
use crate::orbit::Orbit;
use crate::panel::Panel;
use crate::stage::Stage;
use crate::view::View;
use brickwright_core::document::{Placed, Turn};
use brickwright_core::form::Handle;
use brickwright_render::glam::{Quat, Vec2, Vec3};

/// How near a press must be to a dot, an arrow or a ring to take hold of
/// it, in points.
const REACH: f32 = 10.0;
/// How far a press may move and still be a click, in points.
const CLICK: f32 = 4.0;
/// The step a ring turns a form by: five degrees.
const STEP: f32 = std::f32::consts::PI / 36.0;
/// How long an arrow is, and how wide a ring, as a share of the distance
/// from the eye: they stay the same size on the screen at any zoom.
const ARROW: f32 = 0.13;
const RING: f32 = 0.10;

const WHITE: egui::Color32 = egui::Color32::from_rgb(245, 245, 245);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 30, 30);
/// Red for x, green for y, blue for z.
const AXIS: [egui::Color32; 3] = [
    egui::Color32::from_rgb(225, 65, 55),
    egui::Color32::from_rgb(70, 185, 75),
    egui::Color32::from_rgb(65, 120, 235),
];
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// What a press in the view has taken hold of.
#[derive(Clone, Copy, Default)]
enum Drag {
    #[default]
    Nothing,
    /// The camera, and how far the pointer has moved since the press.
    Camera { moved: f32 },
    /// A form by its bricks: along the ground, or up and down. `grab` is the
    /// point of it that was pressed, and `was` where it stood.
    Form { id: u32, upright: bool, grab: Vec3, from: f32, was: [i32; 3], moved: f32, begun: bool },
    /// A form by an arrow, along one axis.
    Arrow { id: u32, axis: usize, from: f32, was: Placed, begun: bool },
    /// A form by a ring, about one axis. `from` is the angle of the press.
    Ring { id: u32, axis: usize, from: f32, was: Placed, begun: bool },
    /// A side of a form by its white dot.
    Side { id: u32, handle: Handle, from: f32, was: Placed, begun: bool },
}

#[derive(Default)]
pub struct Viewport {
    drag: Drag,
}

fn vec3(v: [i32; 3]) -> Vec3 {
    Vec3::from(v.map(|c| c as f32))
}

fn turn(placed: &Placed) -> Quat {
    Quat::from_array(placed.turn)
}

/// A point of a form's own frame, in the world.
fn world(placed: &Placed, local: Vec3) -> Vec3 {
    turn(placed) * local + vec3(placed.at)
}

/// The box round a form in its own frame: its low and high corners.
fn bounds(placed: &Placed) -> (Vec3, Vec3) {
    let (low, high) = placed.form.bounds();
    (vec3(low), vec3(high))
}

/// The middle of a form's box, in its own frame.
fn middle(placed: &Placed) -> Vec3 {
    let (low, high) = bounds(placed);
    (low + high) / 2.0
}

/// Where a handle's dot is in the world, and the direction its side moves
/// outward.
fn side(placed: &Placed, handle: Handle) -> (Vec3, Vec3) {
    let (low, high) = bounds(placed);
    let mut at = (low + high) / 2.0;
    at[handle.axis] = if handle.high { high[handle.axis] } else { low[handle.axis] };
    let outward = AXES[handle.axis] * if handle.high { 1.0 } else { -1.0 };
    (world(placed, at), turn(placed) * outward)
}

/// The points of a ring about `axis` round `centre`, for drawing and for
/// finding whether the pointer is on it.
fn ring(centre: Vec3, axis: usize, radius: f32) -> impl Iterator<Item = Vec3> {
    let (u, w) = (AXES[(axis + 1) % 3], AXES[(axis + 2) % 3]);
    (0..=48).map(move |k| {
        let (sin, cos) = (k as f32 * std::f32::consts::TAU / 48.0).sin_cos();
        centre + (u * cos + w * sin) * radius
    })
}

/// The angle of the pointer round `centre` about `axis`: where the ray
/// through it meets the ring's plane.
fn angle(view: &View, at: Vec2, centre: Vec3, axis: usize) -> Option<f32> {
    let hit = view.on_plane(at, centre, AXES[axis])? - centre;
    Some(hit.dot(AXES[(axis + 2) % 3]).atan2(hit.dot(AXES[(axis + 1) % 3])))
}

/// How far a point of the screen is from a line between two others.
fn from_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + (b - a) * along)).length()
}

impl Viewport {
    /// Handles this frame's mouse and keys in the view and draws what
    /// stands over the scene. `rect` is the part of the window the panel
    /// leaves.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        editor: &mut Editor,
        stage: &Stage,
        orbit: &mut Orbit,
        panel: &mut Panel,
        seconds: f32,
    ) {
        // The view is the whole window as the renderer draws it; the panel
        // covers its left edge.
        let screen = ctx.viewport_rect();
        let view = View::new(&orbit.camera(), Vec2::new(screen.width(), screen.height()));
        let pointer = ctx.input(|input| input.pointer.clone());
        let at = pointer.latest_pos().map(|p| Vec2::new(p.x, p.y));
        let over_view = pointer.latest_pos().is_some_and(|p| rect.contains(p))
            && !ctx.egui_wants_pointer_input();

        // The arrows show while M is held, and the gyroscope while R is.
        let typing = ctx.egui_wants_keyboard_input();
        let held = |key: egui::Key| !typing && ctx.input(|input| input.key_down(key));
        let (arrows, rings) = (held(egui::Key::M), held(egui::Key::R));
        if !typing {
            self.keys(ctx, editor, orbit, seconds);
        }
        if over_view {
            let scroll = ctx.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                orbit.zoom_by(scroll / 50.0);
            }
        }

        if let (true, Some(at)) = (pointer.primary_pressed() && over_view, at) {
            let shift = ctx.input(|input| input.modifiers.shift);
            self.drag = press(editor, stage, &view, at, shift, arrows, rings);
        }
        if let (true, Some(at)) = (pointer.primary_down(), at) {
            let delta = pointer.delta();
            self.dragged(editor, &view, orbit, at, Vec2::new(delta.x, delta.y));
        }
        if pointer.primary_released() {
            if let Some(at) = at {
                match self.drag {
                    Drag::Camera { moved } | Drag::Form { moved, .. } if moved < CLICK => {
                        click(editor, stage, &view, panel, at)
                    }
                    _ => {}
                }
            }
            self.drag = Drag::Nothing;
        }
        if pointer.secondary_down() && over_view {
            let delta = pointer.delta() / screen.height();
            orbit.move_by(-delta.x, 0.0, 0.0);
            orbit.move_by(0.0, delta.y, 0.0);
        }

        // Over the view and not over the panel.
        let painter = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(rect);
        if let Some(placed) = editor.selected() {
            draw(&painter, &view, placed, panel.rulers, arrows, rings);
        }
    }

    fn keys(&mut self, ctx: &egui::Context, editor: &mut Editor, orbit: &mut Orbit, seconds: f32) {
        use egui::Key;
        const FLY: [(Key, [f32; 3]); 6] = [
            (Key::D, [1.0, 0.0, 0.0]),
            (Key::A, [-1.0, 0.0, 0.0]),
            (Key::W, [0.0, 1.0, 0.0]),
            (Key::S, [0.0, -1.0, 0.0]),
            (Key::E, [0.0, 0.0, 1.0]),
            (Key::Q, [0.0, 0.0, -1.0]),
        ];
        ctx.input(|input| {
            // The fly keys move the camera by the time since the last
            // frame, so the speed does not depend on the frame rate.
            if !input.modifiers.command {
                for (_, [right, forward, up]) in FLY.iter().filter(|(key, _)| input.key_down(*key))
                {
                    let step = 0.6 * seconds;
                    orbit.move_by(right * step, forward * step, up * step);
                }
            }
        });
        let pressed = |key: Key, shift: bool| {
            ctx.input(|input| {
                input.modifiers.command && input.modifiers.shift == shift && input.key_pressed(key)
            })
        };
        // Refusals cannot happen here: undo, redo and removing the selected
        // form are always possible or do nothing.
        if pressed(Key::Z, false) {
            let _ = editor.apply(Command::Undo);
        }
        if pressed(Key::Y, false) || pressed(Key::Z, true) {
            let _ = editor.apply(Command::Redo);
        }
        if ctx.input(|input| input.key_pressed(Key::Delete)) {
            if let Some(id) = editor.selected {
                let _ = editor.apply(Command::Remove { id });
            }
        }
    }

    fn dragged(
        &mut self,
        editor: &mut Editor,
        view: &View,
        orbit: &mut Orbit,
        at: Vec2,
        delta: Vec2,
    ) {
        // The first change of a drag is a step of undo; the rest are more
        // of that step, so one undo takes back the whole drag.
        let change = |editor: &mut Editor, begun: &mut bool, command: Command| {
            let _ = if *begun { editor.apply_more(command) } else { editor.apply(command) };
            *begun = true;
        };
        // A form's place is in whole microbricks.
        let whole = |v: Vec3| -> [i32; 3] { std::array::from_fn(|a| v[a].round() as i32) };
        match &mut self.drag {
            Drag::Nothing => {}
            Drag::Camera { moved } => {
                *moved += delta.length();
                if *moved >= CLICK {
                    orbit.turn_by(delta.x, delta.y);
                }
            }
            Drag::Form { id, upright, grab, from, was, moved, begun } => {
                *moved += delta.length();
                if *moved < CLICK {
                    return;
                }
                // A form dragged is the form being edited.
                let _ = editor.apply(Command::Select(Some(*id)));
                let by = if *upright {
                    Vec3::Z * (view.along(at, *grab, Vec3::Z) - *from)
                } else {
                    view.on_level(at, grab.z).map_or(Vec3::ZERO, |now| now - *grab)
                };
                let to = whole(vec3(*was) + by);
                if editor.document.get(*id).is_some_and(|placed| placed.at != to) {
                    change(editor, begun, Command::Move { id: *id, at: to });
                }
            }
            Drag::Arrow { id, axis, from, was, begun } => {
                let centre = world(was, middle(was));
                let by = AXES[*axis] * (view.along(at, centre, AXES[*axis]) - *from);
                let to = whole(vec3(was.at) + by);
                if editor.document.get(*id).is_some_and(|placed| placed.at != to) {
                    change(editor, begun, Command::Move { id: *id, at: to });
                }
            }
            Drag::Ring { id, axis, from, was, begun } => {
                let centre = world(was, middle(was));
                let Some(now) = angle(view, at, centre, *axis) else { return };
                let by = ((now - *from) / STEP).round() * STEP;
                let turned = (Quat::from_axis_angle(AXES[*axis], by) * turn(was)).normalize();
                let turn: Turn = turned.to_array();
                if editor.document.get(*id).is_some_and(|placed| placed.turn == turn) {
                    return;
                }
                change(editor, begun, Command::Turn { id: *id, turn });
                // The form turns about its middle, not its origin: it is
                // moved so that its middle stays where it was.
                let to = whole(centre - turned * middle(was));
                change(editor, begun, Command::Move { id: *id, at: to });
            }
            Drag::Side { id, handle, from, was, begun } => {
                let (dot, outward) = side(was, *handle);
                let cells = (view.along(at, dot, outward) - *from).round() as i64;
                let setting = was.form.settings()[handle.setting];
                let value = setting.kind.clamp(was.form.get(handle.setting) + handle.gain * cells);
                let Some(now) = editor.document.get(*id).copied() else { return };
                if value == now.form.get(handle.setting) {
                    return;
                }
                change(
                    editor,
                    begun,
                    Command::Set { id: *id, key: setting.key.to_string(), value },
                );
                if handle.anchored {
                    // The opposite side stays where it was: the form is
                    // moved by however far that side would have gone.
                    let Some(grown) = editor.document.get(*id).copied() else { return };
                    let (before, after) = (was.form.bounds(), grown.form.bounds());
                    let slip = if handle.high {
                        before.0[handle.axis] - after.0[handle.axis]
                    } else {
                        before.1[handle.axis] - after.1[handle.axis]
                    };
                    let to = whole(vec3(was.at) + turn(was) * (AXES[handle.axis] * slip as f32));
                    change(editor, begun, Command::Move { id: *id, at: to });
                }
            }
        }
    }
}

/// What a press at `at` takes hold of (see the top of this file).
fn press(
    editor: &Editor,
    stage: &Stage,
    view: &View,
    at: Vec2,
    shift: bool,
    arrows: bool,
    rings: bool,
) -> Drag {
    let on_screen = |world: Vec3| view.on_screen(world);
    if let Some(placed) = editor.selected() {
        let (id, was) = (placed.id, *placed);
        let centre = world(placed, middle(placed));
        let size = (centre - view.eye).length();
        // Of the rings, or of the arrows, the one nearest the press is
        // taken: two of them often cross on the screen.
        let nearest = |distances: [Option<f32>; 3]| {
            let within = distances.into_iter().enumerate().filter_map(|(axis, d)| Some((axis, d?)));
            within
                .filter(|(_, d)| *d <= REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(axis, _)| axis)
        };
        if rings {
            let distance = |axis: usize| {
                let points: Vec<Vec2> =
                    ring(centre, axis, RING * size).filter_map(on_screen).collect();
                points
                    .windows(2)
                    .map(|pair| from_segment(at, pair[0], pair[1]))
                    .min_by(f32::total_cmp)
            };
            if let Some(axis) = nearest([0, 1, 2].map(distance)) {
                if let Some(from) = angle(view, at, centre, axis) {
                    return Drag::Ring { id, axis, from, was, begun: false };
                }
            }
        }
        if arrows {
            let distance = |axis: usize| {
                let (a, b) = (on_screen(centre)?, on_screen(centre + AXES[axis] * ARROW * size)?);
                Some(from_segment(at, a, b))
            };
            if let Some(axis) = nearest([0, 1, 2].map(distance)) {
                let from = view.along(at, centre, AXES[axis]);
                return Drag::Arrow { id, axis, from, was, begun: false };
            }
        }
        for handle in placed.form.handles() {
            let (dot, outward) = side(placed, handle);
            if on_screen(dot).is_some_and(|p| (p - at).length() <= REACH) {
                return Drag::Side {
                    id,
                    handle,
                    from: view.along(at, dot, outward),
                    was,
                    begun: false,
                };
            }
        }
    }
    let ray = view.ray(at);
    let hit = stage.pick(view.eye, ray).and_then(|(id, far)| Some((editor.document.get(id)?, far)));
    match hit {
        Some((placed, far)) => {
            let grab = view.eye + ray * far;
            let from = view.along(at, grab, Vec3::Z);
            Drag::Form {
                id: placed.id,
                upright: shift,
                grab,
                from,
                was: placed.at,
                moved: 0.0,
                begun: false,
            }
        }
        None => Drag::Camera { moved: 0.0 },
    }
}

/// A click in the view: on a form, selects it, or takes its colour for the
/// selected form if the panel's pick is on; on nothing, selects nothing.
fn click(editor: &mut Editor, stage: &Stage, view: &View, panel: &mut Panel, at: Vec2) {
    let hit = stage.pick(view.eye, view.ray(at)).map(|(id, _)| id);
    let colour = hit.and_then(|id| editor.document.get(id)).map(|placed| placed.colour);
    match (std::mem::take(&mut panel.picking), editor.selected, colour) {
        (true, Some(id), Some(colour)) => {
            let _ = editor.apply(Command::Paint { id, colour });
        }
        _ => {
            let _ = editor.apply(Command::Select(hit));
        }
    }
}

/// What stands over the selected form: its white dots, its rulers if they
/// are on, and the arrows and rings while their keys are held.
fn draw(
    painter: &egui::Painter,
    view: &View,
    placed: &Placed,
    rulers: bool,
    arrows: bool,
    rings: bool,
) {
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    if rulers {
        let (low, high) = placed.form.bounds();
        crate::ruler::draw(painter, |local| point(world(placed, local)), low, high);
    }
    for handle in placed.form.handles() {
        if let Some(at) = point(side(placed, handle).0) {
            painter.circle(at, 6.0, WHITE, egui::Stroke::new(1.5, INK));
        }
    }
    let centre = world(placed, middle(placed));
    let size = (centre - view.eye).length();
    if arrows {
        for axis in 0..3 {
            let (Some(a), Some(b)) = (point(centre), point(centre + AXES[axis] * ARROW * size))
            else {
                continue;
            };
            painter.line_segment([a, b], egui::Stroke::new(5.0, INK));
            painter.line_segment([a, b], egui::Stroke::new(3.0, AXIS[axis]));
            // The head: a triangle at the far end, pointing along the arrow.
            let along = (b - a).normalized();
            let across = egui::vec2(-along.y, along.x);
            let head = vec![b + along * 12.0, b + across * 6.0, b - across * 6.0];
            painter.add(egui::Shape::convex_polygon(head, AXIS[axis], egui::Stroke::new(1.0, INK)));
        }
    }
    if rings {
        for axis in 0..3 {
            let points: Vec<egui::Pos2> =
                ring(centre, axis, RING * size).filter_map(point).collect();
            painter.add(egui::Shape::line(points.clone(), egui::Stroke::new(5.0, INK)));
            painter.add(egui::Shape::line(points, egui::Stroke::new(3.0, AXIS[axis])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::document::{Document, UPRIGHT};
    use brickwright_core::form::Form;

    const SIZE: egui::Vec2 = egui::vec2(1200.0, 800.0);

    /// An editor with one selected cube, a camera on it, and the pieces a
    /// frame needs. The mouse and keys are driven by `frame`.
    struct Rig {
        context: egui::Context,
        viewport: Viewport,
        editor: Editor,
        orbit: Orbit,
        panel: Panel,
    }

    impl Rig {
        fn new() -> Rig {
            let editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
            let orbit = Orbit::framing(Vec3::splat(-10.0), Vec3::splat(25.0), [35.0, 30.0, 1.0]);
            Rig {
                context: egui::Context::default(),
                viewport: Viewport::default(),
                editor,
                orbit,
                panel: Panel::default(),
            }
        }

        fn view(&self) -> View {
            View::new(&self.orbit.camera(), Vec2::new(SIZE.x, SIZE.y))
        }

        /// Where a point of the world is in the window.
        fn at(&self, world: Vec3) -> egui::Pos2 {
            let p = self.view().on_screen(world).expect("in view");
            egui::pos2(p.x, p.y)
        }

        /// One frame with these events and no others.
        fn frame(&mut self, mut events: Vec<egui::Event>, shift: bool) {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            let modifiers = egui::Modifiers { shift, ..Default::default() };
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
            let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let stage = Stage::built(&self.editor);
            let Rig { context, viewport, editor, orbit, panel } = self;
            let _ = context.run_ui(input, |ui| {
                viewport.show(ui.ctx(), rect, editor, &stage, orbit, panel, 0.016)
            });
        }

        /// Holds a key down from now on, or lets it go.
        fn key(&mut self, key: egui::Key, pressed: bool) {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            self.frame(vec![event], false);
        }

        /// Presses at `from`, moves to `to` in steps, and lets go.
        fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, shift: bool) {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers { shift, ..Default::default() },
            };
            self.frame(vec![egui::Event::PointerMoved(from)], shift);
            self.frame(vec![button(from, true)], shift);
            for step in 1..=8 {
                let pos = from + (to - from) * (step as f32 / 8.0);
                self.frame(vec![egui::Event::PointerMoved(pos)], shift);
            }
            self.frame(vec![button(to, false)], shift);
        }

        fn cube(&self) -> Placed {
            self.editor.document.forms()[0]
        }

        /// A point on the cube's top, in the world, clear of the white dot
        /// in the top's middle: a point of its bricks that the camera sees.
        fn top(&self) -> Vec3 {
            let cube = self.cube();
            let (_, high) = bounds(&cube);
            world(&cube, Vec3::new(4.5, 3.5, high.z))
        }
    }

    #[test]
    fn dragging_a_form_moves_it_along_the_ground_as_one_undo() {
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(10.0, -6.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!(rig.cube().at, [10, -6, 0]);
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube().at, [0, 0, 0], "the whole drag is one step");
    }

    #[test]
    fn with_shift_a_form_is_dragged_up_and_down() {
        let mut rig = Rig::new();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::Z * 7.0));
        rig.drag(from, to, true);
        assert_eq!(rig.cube().at, [0, 0, 7]);
    }

    #[test]
    fn a_click_selects_and_a_click_on_nothing_selects_nothing() {
        let mut rig = Rig::new();
        let (on_it, off_it) = (rig.at(rig.top()), egui::pos2(1150.0, 40.0));
        rig.drag(off_it, off_it, false);
        assert_eq!(rig.editor.selected, None);
        rig.drag(on_it, on_it, false);
        assert_eq!(rig.editor.selected, Some(0));
        assert_eq!(rig.cube().at, [0, 0, 0], "a click moves nothing");
    }

    #[test]
    fn a_form_not_selected_is_selected_by_dragging_it() {
        let mut rig = Rig::new();
        rig.editor.apply(Command::Select(None)).unwrap();
        let grab = rig.top();
        let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(4.0, 0.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!((rig.editor.selected, rig.cube().at), (Some(0), [4, 0, 0]));
    }

    #[test]
    fn the_arrows_work_only_while_m_is_held_and_move_along_one_axis() {
        let mut rig = Rig::new();
        let cube = rig.cube();
        let centre = world(&cube, middle(&cube));
        let size = (centre - rig.view().eye).length();
        // A point on the y arrow, dragged along y and a little aside.
        let on_arrow = centre + Vec3::Y * ARROW * size * 0.8;
        let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(1.5, 9.0, 0.0)));
        rig.key(egui::Key::M, true);
        rig.drag(from, to, false);
        let moved = rig.cube().at;
        assert!((7..=10).contains(&moved[1]), "moved along y: {moved:?}");
        assert_eq!((moved[0], moved[2]), (0, 0), "and along nothing else");
    }

    #[test]
    fn the_rings_work_only_while_r_is_held_and_turn_about_the_middle() {
        let mut rig = Rig::new();
        let cube = rig.cube();
        let centre = world(&cube, middle(&cube));
        let radius = RING * (centre - rig.view().eye).length();
        // Two points of the blue ring, a quarter of the way round apart,
        // clear of where the other rings cross it.
        let on_ring = |degrees: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            centre + (Vec3::X * cos + Vec3::Y * sin) * radius
        };
        let (from, to) = (rig.at(on_ring(30.0)), rig.at(on_ring(120.0)));
        // With R not held, the same drag is not a turn.
        rig.drag(from, to, false);
        assert_eq!(rig.cube().turn, UPRIGHT);
        rig.editor.apply(Command::Undo).unwrap();

        rig.key(egui::Key::R, true);
        rig.drag(from, to, false);
        let turned = rig.cube();
        let quarter = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        assert!(
            turn(&turned).angle_between(quarter) < 0.01,
            "a quarter turn about z: {:?}",
            turned.turn
        );
        let now = world(&turned, middle(&turned));
        assert!((now - centre).length() < 1.0, "its middle stayed: {now:?} against {centre:?}");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!((rig.cube().turn, rig.cube().at), (UPRIGHT, [0, 0, 0]), "one step of undo");
    }

    #[test]
    fn dragging_a_side_moves_that_side_and_leaves_the_opposite_one() {
        let mut rig = Rig::new();
        let before = rig.cube();
        // The dot on the cube's high x side, pulled 5 microbricks outward.
        let handle = before.form.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
        let (dot, outward) = side(&before, handle);
        let (from, to) = (rig.at(dot), rig.at(dot + outward * 5.0));
        rig.drag(from, to, false);
        let after = rig.cube();
        let ends = |placed: &Placed| {
            let (low, high) = bounds(placed);
            (world(placed, low), world(placed, high))
        };
        assert_eq!(after.form.get(0), 22, "the width grew by 5");
        assert_eq!(ends(&after).1.x, ends(&before).1.x + 5.0, "the side dragged moved");
        assert_eq!(ends(&after).0, ends(&before).0, "the opposite side stayed");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube(), before, "the whole drag is one step");
    }

    #[test]
    fn a_drag_on_nothing_turns_the_camera_and_changes_no_form() {
        let mut rig = Rig::new();
        let (document, turn) = (rig.editor.document.clone(), rig.orbit.turn);
        rig.drag(egui::pos2(1100.0, 60.0), egui::pos2(1150.0, 100.0), false);
        assert_eq!(rig.editor.document, document);
        assert!(rig.orbit.turn != turn, "the camera turned");
    }
}
