//! The view: the mouse and keys in it, and what is drawn over the scene.
//!
//! One place handles every click and drag in the view, so the camera, the
//! handles and picking never disagree about whose drag it is. A press on a
//! dot drags that dot. A press anywhere else turns the camera if it moves,
//! and is a click if it does not.
//!
//! The dots and rulers are drawn by egui over the scene, at the screen
//! places of points of the world. They are few, and always in front.

use crate::editor::{Command, Editor};
use crate::orbit::Orbit;
use crate::panel::Panel;
use crate::stage::Stage;
use crate::view::View;
use brickwright_core::document::Placed;
use brickwright_core::form::Handle;
use brickwright_render::glam::{Vec2, Vec3};

/// How near a press must be to a dot to take hold of it, in points.
const REACH: f32 = 10.0;
/// How far a press may move and still be a click, in points.
const CLICK: f32 = 4.0;

const YELLOW: egui::Color32 = egui::Color32::from_rgb(250, 210, 40);
const WHITE: egui::Color32 = egui::Color32::from_rgb(245, 245, 245);
const INK: egui::Color32 = egui::Color32::from_rgb(30, 30, 30);

/// What a press in the view has taken hold of.
#[derive(Clone, Copy, Default)]
enum Drag {
    #[default]
    Nothing,
    /// The camera, and how far the pointer has moved since the press.
    Camera { moved: f32 },
    /// A form by its yellow dot: along the ground, or up and down.
    Form { id: u32, upright: bool, from: Vec3, at: [i32; 3], begun: bool },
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

/// The box round a form where it stands: its low and high corners.
fn bounds(placed: &Placed) -> (Vec3, Vec3) {
    let (low, high) = placed.form.bounds();
    (vec3(low) + vec3(placed.at), vec3(high) + vec3(placed.at))
}

/// Where a form's yellow dot is: the middle of its box.
fn middle(placed: &Placed) -> Vec3 {
    let (low, high) = bounds(placed);
    (low + high) / 2.0
}

/// Where a handle's dot is, and the direction its side moves outward.
fn side(placed: &Placed, handle: Handle) -> (Vec3, Vec3) {
    let (low, high) = bounds(placed);
    let mut at = (low + high) / 2.0;
    at[handle.axis] = if handle.high { high[handle.axis] } else { low[handle.axis] };
    let mut outward = Vec3::ZERO;
    outward[handle.axis] = if handle.high { 1.0 } else { -1.0 };
    (at, outward)
}

impl Viewport {
    /// Handles this frame's mouse and keys in the view and draws the dots
    /// and rulers. `rect` is the part of the window the panel leaves.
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

        if !ctx.egui_wants_keyboard_input() {
            self.keys(ctx, editor, orbit, seconds);
        }
        if over_view {
            let scroll = ctx.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                orbit.zoom_by(scroll / 50.0);
            }
        }

        if let (true, Some(at)) = (pointer.primary_pressed() && over_view, at) {
            self.drag = self.press(editor, &view, at, ctx.input(|input| input.modifiers.shift));
        }
        if let (true, Some(at)) = (pointer.primary_down(), at) {
            let delta = pointer.delta();
            self.dragged(editor, &view, orbit, at, Vec2::new(delta.x, delta.y));
        }
        if pointer.primary_released() {
            if let (Drag::Camera { moved }, Some(at)) = (self.drag, at) {
                if moved < CLICK {
                    self.click(editor, stage, &view, panel, at);
                }
            }
            self.drag = Drag::Nothing;
        }
        if pointer.secondary_down() && over_view {
            let delta = pointer.delta() / screen.height();
            orbit.move_by(-delta.x, 0.0, 0.0);
            orbit.move_by(0.0, delta.y, 0.0);
        }

        let painter = ctx.layer_painter(egui::LayerId::background());
        if let Some(placed) = editor.selected() {
            draw(&painter, &view, placed, panel.rulers);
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

    /// What a press at `at` takes hold of: a dot of the selected form if
    /// one is near, and the camera if not.
    fn press(&self, editor: &Editor, view: &View, at: Vec2, shift: bool) -> Drag {
        let Some(placed) = editor.selected() else { return Drag::Camera { moved: 0.0 } };
        let near = |world: Vec3| view.on_screen(world).is_some_and(|p| (p - at).length() <= REACH);
        for handle in placed.form.handles() {
            let (dot, outward) = side(placed, handle);
            if near(dot) {
                return Drag::Side {
                    id: placed.id,
                    handle,
                    from: view.along(at, dot, outward),
                    was: *placed,
                    begun: false,
                };
            }
        }
        let dot = middle(placed);
        if near(dot) {
            // Along the ground from where the press meets the dot's level;
            // with Shift, up and down the upright through the dot.
            let from = if shift {
                Vec3::Z * view.along(at, dot, Vec3::Z)
            } else {
                view.on_level(at, dot.z).unwrap_or(dot)
            };
            return Drag::Form { id: placed.id, upright: shift, from, at: placed.at, begun: false };
        }
        Drag::Camera { moved: 0.0 }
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
        match &mut self.drag {
            Drag::Nothing => {}
            Drag::Camera { moved } => {
                *moved += delta.length();
                if *moved >= CLICK {
                    orbit.turn_by(delta.x, delta.y);
                }
            }
            Drag::Form { id, upright, from, at: start, begun } => {
                let Some(placed) = editor.document.get(*id).copied() else { return };
                let dot = middle(&Placed { at: *start, ..placed });
                let moved = if *upright {
                    Vec3::Z * view.along(at, dot, Vec3::Z) - *from
                } else {
                    view.on_level(at, dot.z).map_or(Vec3::ZERO, |now| now - *from)
                };
                let to: [i32; 3] = std::array::from_fn(|a| start[a] + moved[a].round() as i32);
                if to != placed.at {
                    change(editor, begun, Command::Move { id: *id, at: to });
                }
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
                    let mut to = was.at;
                    to[handle.axis] += slip;
                    change(editor, begun, Command::Move { id: *id, at: to });
                }
            }
        }
    }

    /// A click in the view: on a form, selects it, or takes its colour for
    /// the selected form if the panel's pick is on; on nothing, selects
    /// nothing.
    fn click(
        &mut self,
        editor: &mut Editor,
        stage: &Stage,
        view: &View,
        panel: &mut Panel,
        at: Vec2,
    ) {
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
}

/// The selected form's dots, and its rulers if they are on.
fn draw(painter: &egui::Painter, view: &View, placed: &Placed, rulers: bool) {
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    let dot = |world: Vec3, fill: egui::Color32| {
        if let Some(at) = point(world) {
            painter.circle(at, 6.0, fill, egui::Stroke::new(1.5, INK));
        }
    };
    if rulers {
        // Three lines from the box's low corner, each as long as the box
        // along its axis, with the length in microbricks beside it.
        let (low, high) = bounds(placed);
        for axis in 0..3 {
            let mut end = low;
            end[axis] = high[axis];
            if let (Some(a), Some(b)) = (point(low), point(end)) {
                painter.line_segment([a, b], egui::Stroke::new(2.0, YELLOW));
                let label = format!("{}", (high[axis] - low[axis]) as i32);
                let at = a + (b - a) / 2.0;
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(15.0),
                    INK,
                );
            }
        }
    }
    for handle in placed.form.handles() {
        dot(side(placed, handle).0, WHITE);
    }
    dot(middle(placed), YELLOW);
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickwright_core::document::Document;
    use brickwright_core::form::Form;

    const SIZE: egui::Vec2 = egui::vec2(1200.0, 800.0);

    /// An editor with one selected cube, a camera on it, and the pieces a
    /// frame needs. The mouse is driven by `frame`.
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
            let stage = Stage::default();
            let Rig { context, viewport, editor, orbit, panel } = self;
            let _ = context.run_ui(input, |ui| {
                viewport.show(ui.ctx(), rect, editor, &stage, orbit, panel, 0.016)
            });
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
            for step in 1..=4 {
                let pos = from + (to - from) * (step as f32 / 4.0);
                self.frame(vec![egui::Event::PointerMoved(pos)], shift);
            }
            self.frame(vec![button(to, false)], shift);
        }

        fn cube(&self) -> Placed {
            self.editor.document.forms()[0]
        }
    }

    #[test]
    fn dragging_the_yellow_dot_moves_the_form_along_the_ground_as_one_undo() {
        let mut rig = Rig::new();
        let dot = middle(&rig.cube());
        let (from, to) = (rig.at(dot), rig.at(dot + Vec3::new(10.0, -6.0, 0.0)));
        rig.drag(from, to, false);
        assert_eq!(rig.cube().at, [10, -6, 0]);
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube().at, [0, 0, 0], "the whole drag is one step");
    }

    #[test]
    fn with_shift_the_yellow_dot_moves_the_form_up_and_down() {
        let mut rig = Rig::new();
        let dot = middle(&rig.cube());
        let (from, to) = (rig.at(dot), rig.at(dot + Vec3::Z * 7.0));
        rig.drag(from, to, true);
        assert_eq!(rig.cube().at, [0, 0, 7]);
    }

    #[test]
    fn dragging_a_side_moves_that_side_and_leaves_the_opposite_one() {
        let mut rig = Rig::new();
        let before = bounds(&rig.cube());
        // The dot on the cube's high x side, pulled 5 microbricks outward.
        let handle = rig.cube().form.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
        let (dot, outward) = side(&rig.cube(), handle);
        let (from, to) = (rig.at(dot), rig.at(dot + outward * 5.0));
        rig.drag(from, to, false);
        let after = bounds(&rig.cube());
        assert_eq!(rig.cube().form.get(0), 22, "the width grew by 5");
        assert_eq!(after.1.x, before.1.x + 5.0, "the side dragged moved");
        assert_eq!(after.0.x, before.0.x, "the opposite side stayed");
        assert_eq!((after.0.y, after.1.y, after.1.z), (before.0.y, before.1.y, before.1.z));
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(bounds(&rig.cube()), before, "the whole drag is one step");
    }

    #[test]
    fn a_drag_on_nothing_turns_the_camera_and_changes_no_form() {
        let mut rig = Rig::new();
        let (document, turn) = (rig.editor.document.clone(), rig.orbit.turn);
        rig.drag(egui::pos2(900.0, 100.0), egui::pos2(1000.0, 140.0), false);
        assert_eq!(rig.editor.document, document);
        assert!(rig.orbit.turn != turn, "the camera turned");
    }
}
