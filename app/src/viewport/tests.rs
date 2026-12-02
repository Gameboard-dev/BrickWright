//! The view's tests: presses, drags and what is drawn, on an editor with
//! no window.

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1200.0, 800.0);

/// An editor with one selected cube, a camera on it, and the pieces a
/// frame needs. The mouse and keys are driven by `frame`.
struct Rig {
    context: egui::Context,
    viewport: Viewport,
    editor: Editor,
    fly: Fly,
    panel: Panel,
    controls: Controls,
    /// The time egui is told, which each frame moves on.
    clock: f64,
    /// The pointer the last frame asked for, and whether it asked for a
    /// picture of its own in its place.
    icon: egui::CursorIcon,
    picture: bool,
}

impl Rig {
    fn new() -> Rig {
        let editor = Editor::new(Document::of(Form::new("cube").unwrap()), Vec::new());
        let fly = Fly::framing(Vec3::splat(-10.0), Vec3::splat(25.0), [35.0, 30.0, 1.0]);
        Rig {
            context: egui::Context::default(),
            viewport: Viewport::default(),
            editor,
            fly,
            panel: Panel::default(),
            controls: Controls::default(),
            clock: 0.0,
            icon: egui::CursorIcon::Default,
            picture: false,
        }
    }

    fn view(&self) -> View {
        View::new(&self.fly.camera(), Vec2::new(SIZE.x, SIZE.y))
    }

    /// Where a point of the world is in the window.
    fn at(&self, world: Vec3) -> egui::Pos2 {
        let p = self.view().on_screen(world).expect("in view");
        egui::pos2(p.x, p.y)
    }

    /// One frame with these events and no others. Returns whether the
    /// view says the camera is flying.
    fn frame(&mut self, events: Vec<egui::Event>, shift: bool) -> bool {
        self.frame_with(events, egui::Modifiers { shift, ..Default::default() })
    }

    fn frame_with(&mut self, mut events: Vec<egui::Event>, modifiers: egui::Modifiers) -> bool {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        self.clock += 0.016;
        let time = Some(self.clock);
        let input = egui::RawInput { screen_rect: Some(rect), events, time, ..Default::default() };
        let stage = Stage::built(&self.editor);
        let Rig { context, viewport, editor, fly, panel, controls, icon, picture, .. } = self;
        let mut flying = false;
        let mut output = context.run_ui(input, |ui| {
            flying = viewport.show(ui.ctx(), rect, editor, &stage, fly, panel, controls, true, 0.016)
        });
        (*icon, *picture) = (output.platform_output.cursor_icon, output.platform_output.cursor_image.is_some());
        // No card here: the panel's textures are not made.
        output.textures_delta.clear();
        flying
    }

    /// Holds a key down from now on, or lets it go.
    fn key(&mut self, key: egui::Key, pressed: bool) -> bool {
        let event = egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        self.frame(vec![event], false)
    }

    /// Lets a third of a second go by: long enough that a key held
    /// is a hold and not a tap.
    fn wait(&mut self) {
        for _ in 0..20 {
            self.frame(Vec::new(), false);
        }
    }

    /// Presses at `from`, moves to `to` in steps, and lets go.
    fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, shift: bool) {
        self.drag_as(egui::PointerButton::Primary, from, to, shift)
    }

    fn drag_with(&mut self, button: egui::PointerButton, from: egui::Pos2, to: egui::Pos2) {
        self.drag_as(button, from, to, false)
    }

    fn drag_as(&mut self, with: egui::PointerButton, from: egui::Pos2, to: egui::Pos2, shift: bool) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: with,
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

    /// The form's settings, in its table's order.
    fn settings<const N: usize>(&self) -> [i64; N] {
        std::array::from_fn(|i| self.cube().form.get(i))
    }

    /// Drags the dot that `is` picks, `by` microbricks outward.
    fn pull(&mut self, is: impl Fn(&Handle) -> bool, by: f32, shift: bool) {
        let placed = self.cube();
        let handle = placed.handles().into_iter().find(is).expect("such a dot");
        let (dot, outward) = self.dot(&placed, handle);
        let (from, to) = (self.at(dot), self.at(dot + outward * by));
        self.drag(from, to, shift);
    }

    fn grid(&self) -> Grid {
        self.editor.document.grids()[0]
    }

    fn stand(&self) -> Stand {
        Stand::of(&self.grid(), &self.cube())
    }

    /// Where a handle's dot is drawn, and the way its side moves out.
    fn dot(&self, placed: &Placed, handle: Handle) -> (Vec3, Vec3) {
        let stand = self.stand();
        (stand.dot(&self.view(), placed, handle), stand.side(placed, handle).1)
    }

    /// The middle of what is on the cube's grid, in the world.
    fn centre(&self) -> Vec3 {
        hub(&self.editor.document, &self.grid()).unwrap().1
    }

    /// A point on the cube's top, in the world, clear of the white dot
    /// in the top's middle: a point of its bricks that the camera sees.
    fn top(&self) -> Vec3 {
        let high = vec3(self.cube().bounds().1);
        self.stand().point(Vec3::new(4.5, 3.5, high.z))
    }
}

/// A form carried from the panel's list and let go over the view is
/// added with its middle under the pointer: on the same grid, whether
/// or not a form is selected, or on a grid of its own where the panel
/// says a new grid. Until it is let go it is shown in that same place
/// and is not added, and one no longer held is carried no more.
#[test]
fn a_form_let_go_over_the_view_is_added_under_the_pointer() {
    for (selected, new_grid) in [(true, false), (false, false), (false, true)] {
        let mut rig = Rig::new();
        rig.panel.new_grid = new_grid;
        if !selected {
            rig.editor.apply(Command::Select(None)).unwrap();
        }
        let ground = Vec3::new(40.0, -30.0, 0.0);
        let over = egui::Event::PointerMoved(rig.at(ground));
        rig.panel.carried = Some(("circle", true));
        rig.frame(vec![over.clone()], false);
        let [_, added] = *rig.editor.document.forms() else { panic!("one form added") };
        let grid = *rig.editor.document.grid(added.grid).unwrap();
        assert_eq!(grid.id == rig.grid().id, !new_grid, "selected {selected}");
        let (low, high) = added.bounds();
        let middle = (vec3(low) + vec3(high)) / 2.0 + vec3(added.at);
        let stands = Vec3::from(grid.in_world([middle.x, middle.y, (low[2] + added.at[2]) as f32]));
        assert!((stands - ground).abs().max_element() <= 0.5, "{stands} is not {ground}");
        assert_eq!(rig.panel.carried, None);

        // Carried and not let go, it is shown there and not added: on
        // the same grid, set down on the one just added there.
        rig.panel.carried = Some(("circle", false));
        rig.frame(vec![over], false);
        let (shown, on) = rig.viewport.carried.expect("shown where it would stand");
        assert_eq!((shown.id, shown.form), (CARRIED, added.form));
        if new_grid {
            // A grid of its own again, on the ground, where it stands.
            assert_eq!((on.at, shown.at[2]), ([0.0; 3], 0));
        } else {
            assert_eq!(shown.at[..2], added.at[..2]);
            let depth = added.bounds().1[2] - added.bounds().0[2];
            assert_eq!(shown.at[2], added.at[2] + depth, "on top of the circle added there");
            assert_eq!((on.at, on.turn), (grid.at, grid.turn));
        }
        assert_eq!((rig.editor.document.forms().len(), rig.panel.carried), (2, None));
    }
}

/// A form carried over another on the grid it goes on is shown set
/// down on top of it, where it will be added, and not inside it.
#[test]
fn a_form_carried_over_another_is_shown_and_added_on_top_of_it() {
    let mut rig = Rig::new();
    let cube = rig.cube();
    let top = cube.at[2] + cube.bounds().1[2];
    let over = egui::Event::PointerMoved(rig.at(Vec3::new(8.0, 8.0, 0.0)));
    rig.panel.carried = Some(("circle", false));
    rig.frame(vec![over.clone()], false);
    let (shown, _) = rig.viewport.carried.expect("shown where it would stand");
    assert!(shown.at[2] + shown.bounds().0[2] >= top, "shown on top: {:?}", shown.at);
    rig.panel.carried = Some(("circle", true));
    rig.frame(vec![over], false);
    let added = *rig.editor.document.forms().last().unwrap();
    assert_eq!(added.at, shown.at, "added where it was shown");
}

/// The flip key held shows the three axes where the pointer was, at
/// once, and a click on one flips the selected form along that axis of
/// its grid. Let go, the axes are gone: a click there is the view's
/// again. The key never moves the camera.
#[test]
fn the_flip_key_held_shows_the_axes_to_flip_along() {
    let mut rig = Rig::new();
    let camera = rig.fly.camera();
    rig.key(egui::Key::F, true);
    rig.key(egui::Key::F, false);
    assert!(!rig.panel.fit, "a tap does not fit");
    // Off the cube, where a click that misses the axes flips nothing,
    // and far enough from the edges for the axes to stand round it.
    let place = egui::pos2(SIZE.x / 2.0, 40.0);
    let click = |rig: &mut Rig| {
        for pressed in [true, false] {
            let button = egui::PointerButton::Primary;
            let modifiers = Default::default();
            let event = egui::Event::PointerButton { pos: place, button, pressed, modifiers };
            rig.frame(vec![event], false);
        }
    };
    rig.frame(vec![egui::Event::PointerMoved(place)], false);
    rig.key(egui::Key::F, true);
    // A frame for egui to lay the axes out, and they are there.
    rig.frame(Vec::new(), false);
    let before = rig.cube();
    // The middle of the three is Y.
    click(&mut rig);
    let Command::Fold { flip, .. } = crate::menus::console::flipped(&before, 1) else { panic!() };
    assert_eq!(rig.cube().flip, flip, "flipped along y");
    // Let go over the button just clicked: no second flip.
    rig.key(egui::Key::F, false);
    assert_eq!(rig.cube().flip, flip, "one flip for a click and a let go");
    assert!(!rig.panel.fit, "a hold does not fit");
    click(&mut rig);
    assert_eq!(rig.cube().flip, flip, "the axes are gone");
    // That click, on the view, let the cube go: chosen again, held
    // again with the pointer on Y, and let go, it flips back.
    rig.editor.apply(Command::Select(Some(before.id))).unwrap();
    rig.key(egui::Key::F, true);
    rig.frame(vec![egui::Event::PointerMoved(place)], false);
    // A few frames held, as a hand holds a key: egui finds what is
    // under the pointer from the frame before.
    rig.wait();
    rig.key(egui::Key::F, false);
    assert_eq!(rig.cube().flip, before.flip, "let go over Y, it flipped back");
    assert_eq!(rig.fly.camera().eye, camera.eye, "the camera stayed");
}

#[test]
fn dragging_a_form_moves_it_along_the_ground_as_one_undo() {
    let mut rig = Rig::new();
    let grab = rig.top();
    let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(10.0, -6.0, 0.0)));
    rig.drag(from, to, false);
    assert_eq!(rig.cube().at, [20, -12, 0], "10 and -6 microbricks, in cells");
    assert_eq!(rig.grid().at, [0.0; 3], "the form moved on its grid; the grid stood still");
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!(rig.cube().at, [0, 0, 0], "the whole drag is one step");
}

/// A spline's dot moves its point both ways, and however far it is
/// pulled the spline has the points it had: none is added or moved
/// but the one. Taking hold of the dot chooses its point. The wheel
/// then changes that point's pull, wherever the pointer is, and the
/// view stays where it is. A press on anything else lets the point
/// go, and the wheel moves the view as before.
#[test]
fn a_splines_point_is_chosen_by_its_dot_and_pulled_by_the_wheel() {
    let mut rig = Rig::new();
    rig.editor = Editor::new(Document::of(Form::new("spline").unwrap()), Vec::new());
    let before = rig.cube();
    rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
    // The second point's x, with its y after it and then its pull.
    let second = 6 + 3;
    let wheel = |notches: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, notches * NOTCH),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    };
    // Until a point is chosen, the wheel moves the view.
    let handle = before.handles().into_iter().find(|h| h.setting == second).unwrap();
    let at = rig.at(rig.dot(&before, handle).0);
    let eye = rig.view().eye;
    rig.frame(vec![egui::Event::PointerMoved(at)], false);
    rig.frame(vec![wheel(-2.0)], false);
    for _ in 0..30 {
        rig.frame(Vec::new(), false);
    }
    assert_eq!(rig.cube().form, before.form);
    assert_ne!(rig.view().eye, eye, "the view moved");
    // A pull of the dot moves the point alone, and chooses it.
    rig.pull(|h| h.setting == second, 12.0, false);
    let pulled = rig.cube();
    assert_eq!(pulled.form.get(5), 6, "as many points as it had");
    assert!(pulled.form.get(second) > before.form.get(second) + 8);
    let others = (0..6).filter(|point| *point != 1).flat_map(|point| [6 + 3 * point, 7 + 3 * point]);
    assert!(others.into_iter().all(|at| pulled.form.get(at) == before.form.get(at)));
    // The wheel at the chosen point's dot raises its pull. The camera
    // is put back round the form first: the pull took the point out
    // past the foot of the screen.
    let (low, high) = pulled.bounds();
    rig.fly = Fly::framing(vec3(low), vec3(high), [35.0, 30.0, 1.0]);
    let handle = pulled.handles().into_iter().find(|h| h.setting == second).unwrap();
    let at = rig.at(rig.dot(&pulled, handle).0);
    let eye = rig.view().eye;
    rig.frame(vec![egui::Event::PointerMoved(at)], false);
    rig.frame(vec![wheel(3.0)], false);
    for _ in 0..30 {
        rig.frame(Vec::new(), false);
    }
    let raised = rig.cube().form;
    assert!(raised.get(second + 2) > pulled.form.get(second + 2), "{}", raised.get(second + 2));
    assert_eq!((raised.get(second), rig.view().eye), (pulled.form.get(second), eye));
    // Turned back, it is lowered again.
    rig.frame(vec![wheel(-6.0)], false);
    for _ in 0..30 {
        rig.frame(Vec::new(), false);
    }
    assert!(rig.cube().form.get(second + 2) < pulled.form.get(second + 2));
    // Far from the point, the wheel is still its pull's.
    let low = rig.cube().form.get(second + 2);
    rig.frame(vec![egui::Event::PointerMoved(egui::pos2(40.0, 40.0))], false);
    rig.frame(vec![wheel(2.0)], false);
    for _ in 0..30 {
        rig.frame(Vec::new(), false);
    }
    assert!(rig.cube().form.get(second + 2) > low && rig.view().eye == eye);
    // The depth has a dot of its own. Taking hold of it lets the
    // point go: the wheel moves the view again.
    rig.pull(|h| h.sizing && h.setting == 1, 3.0, false);
    let form = rig.cube().form;
    assert_eq!(form.get(1), 4, "the depth, from 1");
    rig.frame(vec![wheel(2.0)], false);
    for _ in 0..30 {
        rig.frame(Vec::new(), false);
    }
    assert!(rig.cube().form == form && rig.view().eye != eye, "the view moved");
}

/// A Bezier path that is an arch through three anchors: the handle
/// the second leaves by is 12 along x from it.
fn arch_path() -> Form {
    let mut path = Form::new("bezier").unwrap();
    let anchors = [[-24, 0, 0, 0, 0, 12], [0, 16, -12, 0, 12, 0], [24, 0, 0, 12, 0, 0]];
    path.set(5, anchors.len() as i64);
    let settings = anchors.iter().flatten().enumerate();
    settings.for_each(|(at, value)| path.set(6 + at, *value));
    path
}

/// Over a dot that moves two ways, as a path's anchor does, the
/// pointer is the four arrows of a move, and stays so while the dot
/// is dragged. Over a dot with one setting it is the two arrows of a
/// resize.
#[test]
fn over_a_dot_that_moves_two_ways_the_pointer_is_the_move_arrows() {
    let mut rig = Rig::new();
    rig.editor = Editor::new(Document::of(arch_path()), Vec::new());
    let placed = rig.cube();
    rig.editor.apply(Command::Choose { ids: vec![placed.id], toggle: false }).unwrap();
    let resizes = [
        egui::CursorIcon::ResizeHorizontal,
        egui::CursorIcon::ResizeVertical,
        egui::CursorIcon::ResizeNwSe,
        egui::CursorIcon::ResizeNeSw,
    ];
    // The sizes' dots first: the drag at the end changes the form.
    let mut handles = placed.handles();
    handles.sort_by_key(|handle| handle.also.is_some());
    for handle in handles {
        let (dot, outward) = rig.dot(&placed, handle);
        let at = rig.at(dot);
        rig.frame(vec![egui::Event::PointerMoved(at)], false);
        rig.frame(Vec::new(), false);
        match handle.also {
            Some(_) => assert_eq!(rig.icon, egui::CursorIcon::Move, "a control point"),
            None => assert!(resizes.contains(&rig.icon), "a size: {:?}", rig.icon),
        }
        if handle.also.is_some() {
            let button = egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            };
            rig.frame(vec![button], false);
            rig.frame(vec![egui::Event::PointerMoved(rig.at(dot + outward * 2.0))], false);
            assert_eq!(rig.icon, egui::CursorIcon::Move, "while it is dragged");
            break;
        }
    }
}

/// A path's handles are put away until their anchor is chosen: a
/// drag where a handle's dot would be takes hold of no handle. With
/// the anchor chosen, by taking hold of its dot, the handle's dot is
/// there and moves the handle alone, and the anchor stays chosen. A
/// press on another dot puts the handles away again.
#[test]
fn a_paths_handles_are_shown_for_the_anchor_chosen() {
    let mut rig = Rig::new();
    rig.editor = Editor::new(Document::of(arch_path()), Vec::new());
    let before = rig.cube();
    rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
    // The second anchor's x, and the x of the handle it leaves by.
    let (anchor, leaves) = (6 + 6, 6 + 6 + 4);
    let handles = |rig: &Rig| -> [i64; 2] { [leaves, leaves + 1].map(|at| rig.cube().form.get(at)) };
    rig.pull(|h| h.setting == leaves, 6.0, false);
    assert_eq!(handles(&rig), [12, 0], "put away, it is not taken hold of");
    rig.editor = Editor::new(Document::of(before.form), Vec::new());
    let id = rig.cube().id;
    rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
    rig.pull(|h| h.setting == anchor, 3.0, false);
    assert_eq!(handles(&rig), [12, 0], "the anchor moved, and its handles with it");
    rig.pull(|h| h.setting == leaves, 6.0, false);
    let moved = handles(&rig);
    assert!(moved[0] > 14, "the handle moved: {moved:?}");
    rig.pull(|h| h.setting == leaves, 4.0, false);
    assert!(handles(&rig)[0] > moved[0], "its anchor is still the one chosen");
    // The depth's dot is no part of the anchor: the handles go away.
    rig.pull(|h| h.sizing && h.setting == 1, 2.0, false);
    let put_away = handles(&rig);
    rig.pull(|h| h.setting == leaves, 6.0, false);
    assert_eq!(handles(&rig), put_away);
}

/// With Shift, a torus's side resizes all of it in proportion, made
/// round first: its tube is then as deep as it is thick.
#[test]
fn with_shift_a_toruss_side_resizes_all_of_it() {
    let mut rig = Rig::new();
    let mut torus = Form::new("torus").unwrap();
    // Radius 24, a tube 8 across and 14 deep.
    [(0, 24), (1, 8), (2, 14), (5, brickwright_core::form::profile::TUBE)]
        .into_iter()
        .for_each(|(at, value)| torus.set(at, value));
    rig.editor = Editor::new(Document::of(torus), Vec::new());
    let id = rig.cube().id;
    rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
    rig.pull(|h| h.axis == 0 && h.high, 12.0, true);
    let after: [i64; 3] = std::array::from_fn(|setting| rig.cube().form.get(setting));
    assert!(after[0] > 30, "radius {}", after[0]);
    assert_eq!(after[1], after[2], "as deep as it is thick");
    let times = after[0] as f64 / 24.0;
    assert!((after[1] as f64 - 8.0 * times).abs() <= 0.5, "{after:?}");
}

/// With Shift, a revolve's dot resizes the whole of it: every point
/// moves out from the axis and up from the ground in proportion.
#[test]
fn with_shift_a_revolves_dot_resizes_the_whole_of_it() {
    let mut rig = Rig::new();
    // A hat: a crown on the axis, and a brim that dips and turns up.
    let mut hat = Form::new("revolve").unwrap();
    let points = [0, 30, 16, 4, 30, 7, 36, 12];
    points.into_iter().enumerate().for_each(|(at, value)| hat.set(at, value));
    rig.editor = Editor::new(Document::of(hat), Vec::new());
    let before = rig.cube();
    rig.editor.apply(Command::Choose { ids: vec![before.id], toggle: false }).unwrap();
    // The last point, at the brim's rim: 36 from the axis.
    rig.pull(|h| h.setting == 6, 18.0, true);
    let after = rig.cube().form;
    let times = after.get(6) as f64 / before.form.get(6) as f64;
    assert!(times > 1.3, "{times}");
    for setting in 0..8 {
        let wanted = before.form.get(setting) as f64 * times;
        assert!((after.get(setting) as f64 - wanted).abs() <= 0.5, "setting {setting}");
    }
    assert_eq!(after.get(9), before.form.get(9), "its wall is as thick as it was");
    // Dragged towards the point it grows from, the axis at the ground,
    // it is smaller, whichever way that is on the screen: its crown's
    // dot, on the axis up top, dragged down.
    let placed = rig.cube();
    let (low, high) = placed.bounds();
    let at = vec3(placed.at);
    rig.fly = Fly::framing(vec3(low) + at, vec3(high) + at, [35.0, 30.0, 1.2]);
    let crown = placed.handles().into_iter().find(|h| h.setting == 0).unwrap();
    let (dot, _) = rig.dot(&placed, crown);
    let ground = rig.stand().point(Vec3::ZERO);
    rig.drag(rig.at(dot), rig.at(dot + (ground - dot) * 0.3), true);
    let shrunk = rig.cube().form;
    assert!(shrunk.get(1) < placed.form.get(1) && shrunk.get(6) < placed.form.get(6), "smaller");
}

/// With Shift, a revolve's dot dragged down, towards the ground it
/// grows from, makes it smaller: the vase's lip, out from the axis and
/// high up, seen from above.
#[test]
fn with_shift_a_revolve_dragged_down_is_smaller() {
    let mut rig = Rig::new();
    let mut vase = Form::new("revolve").unwrap();
    [7, 2, 22, 32, 13, 48, 21, 60].into_iter().enumerate().for_each(|(at, v)| vase.set(at, v));
    rig.editor = Editor::new(Document::of(vase), Vec::new());
    let placed = rig.cube();
    let (low, high) = placed.bounds();
    let at = vec3(placed.at);
    rig.fly = Fly::framing(vec3(low) + at, vec3(high) + at, [35.0, 30.0, 1.2]);
    let lip = placed.handles().into_iter().find(|h| h.setting == 6).unwrap();
    let (dot, _) = rig.dot(&placed, lip);
    rig.drag(rig.at(dot), rig.at(dot - Vec3::Z * 12.0), true);
    let after = rig.cube().form;
    assert!(after.get(7) < 60 && after.get(6) < 21, "{} {}", after.get(6), after.get(7));
}

#[test]
fn with_shift_a_form_is_dragged_up_and_down() {
    let mut rig = Rig::new();
    let grab = rig.top();
    let (from, to) = (rig.at(grab), rig.at(grab + Vec3::Z * 7.0));
    rig.drag(from, to, true);
    assert_eq!(rig.cube().at, [0, 0, 14], "7 microbricks up, in cells");
}

#[test]
fn the_tool_selects_more_forms_by_a_click_or_a_rectangle() {
    let mut rig = Rig::new();
    let add = Command::Add { form: "cube".into(), grid: Some(0), at: None };
    let second = rig.editor.apply(add).unwrap().unwrap();
    rig.editor.apply(Command::Select(Some(0))).unwrap();
    let middle = |rig: &Rig, id: u32| {
        let placed = *rig.editor.document.get(id).unwrap();
        let (low, high) = placed.bounds();
        rig.at((vec3(low) + vec3(high)) / 2.0 + vec3(placed.at))
    };
    // With the tool on, a rectangle round the second cube's middle:
    // with the first. The tool is then off again.
    let at = middle(&rig, second);
    rig.panel.selecting = true;
    rig.drag(at - egui::vec2(30.0, 30.0), at + egui::vec2(30.0, 30.0), false);
    assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [0, second]);
    assert_eq!(rig.cube().at, [0; 3], "and nothing is moved");
    assert!(!rig.panel.selecting, "it is for the one rectangle");
    // With the tool on, a click on a form lets it go again, and the
    // tool stays for the next.
    rig.panel.selecting = true;
    rig.drag(at, at, false);
    assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [0]);
    assert!(rig.panel.selecting);
    // With it off, a click selects the one form.
    rig.panel.selecting = false;
    rig.drag(at, at, false);
    assert_eq!(rig.editor.chosen().into_iter().collect::<Vec<_>>(), [second]);
}

#[test]
fn a_drag_moves_a_form_on_its_grids_lattice_or_the_whole_grid_anywhere() {
    let mut rig = Rig::new();
    // The grid turned 30 degrees about z: its x now points up and aside.
    let turn = Quat::from_rotation_z(30f32.to_radians());
    rig.editor.apply(Command::TurnGrid { grid: 0, turn: turn.to_array() }).unwrap();
    // Within a grid, a form moves by cells along its axes.
    let grab = rig.top();
    let (from, to) = (rig.at(grab), rig.at(grab + turn * Vec3::new(10.0, 0.0, 0.0)));
    rig.drag(from, to, false);
    assert_eq!(rig.cube().at, [20, 0, 0], "10 microbricks along the grid's own x");
    // So do the arrows, which point along the grid's axes.
    let (low, high) = rig.cube().bounds();
    let middle = rig.stand().point((vec3(low) + vec3(high)) / 2.0);
    let tip = middle + turn * Vec3::Y * ARROW * (middle - rig.view().eye).length() * 0.8;
    let (from, to) = (rig.at(tip), rig.at(tip + turn * Vec3::Y * 4.0));
    rig.key(egui::Key::M, true);
    rig.drag(from, to, false);
    rig.key(egui::Key::M, false);
    assert_eq!(rig.cube().at, [20, 8, 0], "the arrow along the grid's y");
    // Whole grids: the grid goes where the pointer does, and the form
    // stays where it is on it.
    rig.panel.whole = true;
    let (grab, was) = (rig.top(), rig.grid().at);
    let (from, to) = (rig.at(grab), rig.at(grab + Vec3::new(10.0, 0.0, 0.0)));
    rig.drag(from, to, false);
    assert_eq!(rig.cube().at, [20, 8, 0]);
    let moved = Vec3::from(rig.grid().at) - Vec3::from(was);
    assert!((moved - Vec3::new(10.0, 0.0, 0.0)).length() < 0.2, "{moved:?}");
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
    assert_eq!((rig.editor.selected, rig.cube().at), (Some(0), [8, 0, 0]));
}

/// A form moves by cells, half a microbrick: dragged half a microbrick
/// along the ground, or along an arrow, it moves one cell.
#[test]
fn half_a_microbrick_dragged_is_one_cell() {
    let mut rig = Rig::new();
    let grab = rig.top();
    rig.drag(rig.at(grab), rig.at(grab + Vec3::new(0.5, 0.0, 0.0)), false);
    assert_eq!(rig.cube().at, [1, 0, 0], "along the ground");
    let (low, high) = rig.cube().bounds();
    let middle = rig.stand().point((vec3(low) + vec3(high)) / 2.0);
    let tip = middle + Vec3::Y * ARROW * (middle - rig.view().eye).length() * 0.8;
    rig.key(egui::Key::M, true);
    rig.drag(rig.at(tip), rig.at(tip + Vec3::Y * 0.5), false);
    rig.key(egui::Key::M, false);
    assert_eq!(rig.cube().at, [1, 1, 0], "along an arrow");
}

#[test]
fn the_arrows_work_only_while_their_key_is_held_and_move_the_grid_along_one_axis() {
    let mut rig = Rig::new();
    // Whole grids are worked on.
    rig.panel.whole = true;
    let centre = rig.centre();
    let size = (centre - rig.view().eye).length();
    // A point on the y arrow, dragged along y and a little aside.
    let on_arrow = centre + Vec3::Y * ARROW * size * 0.8;
    let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(1.5, 9.0, 0.0)));
    rig.key(egui::Key::M, true);
    rig.drag(from, to, false);
    let moved = rig.grid().at;
    assert!((7.0..=10.0).contains(&moved[1]), "moved along y: {moved:?}");
    assert_eq!((moved[0], moved[2]), (0.0, 0.0), "and along nothing else");
    assert_eq!(moved[1].fract() % 0.5, 0.0, "a level grid keeps to the world's cells: {moved:?}");
    assert_eq!(rig.cube().at, [0, 0, 0], "the grid moved, and the form with it");

    // Turned, the same grid stands anywhere: between microbricks too.
    let turn = Quat::from_rotation_z(0.4).to_array();
    rig.editor.apply(Command::TurnGrid { grid: 0, turn }).unwrap();
    let on_arrow = rig.centre() + Vec3::X * ARROW * size * 0.8;
    let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(4.3, 0.0, 0.0)));
    rig.drag(from, to, false);
    let freely = rig.grid().at[0] - moved[0];
    assert!((freely - 4.3).abs() < 0.2 && freely != freely.round(), "moved by {freely}");
}

#[test]
fn the_rings_work_only_while_their_key_is_held_and_turn_the_grid_by_any_angle() {
    let mut rig = Rig::new();
    // Whole grids are worked on.
    rig.panel.whole = true;
    let centre = rig.centre();
    let radius = RING * (centre - rig.view().eye).length();
    // Two points of the blue ring, 37 degrees apart, clear of where the
    // other rings cross it. 37 is no multiple of any step.
    let on_ring = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        centre + (Vec3::X * cos + Vec3::Y * sin) * radius
    };
    let (from, to) = (rig.at(on_ring(30.0)), rig.at(on_ring(67.0)));
    // With the key not held, the same drag is not a turn.
    rig.drag(from, to, false);
    assert!(rig.grid().is_level());
    rig.editor.apply(Command::Undo).unwrap();

    rig.key(egui::Key::R, true);
    rig.wait();
    rig.drag(from, to, false);
    let wanted = Quat::from_rotation_z(37f32.to_radians());
    let turned = Quat::from_array(rig.grid().turn);
    assert!(turned.angle_between(wanted) < 0.01, "37 degrees about z: {:?}", rig.grid().turn);
    let now = rig.centre();
    assert!((now - centre).length() < 0.01, "its middle stayed: {now:?} against {centre:?}");
    assert_eq!(rig.cube().quarter, brickwright_core::brick::shape::UPRIGHT, "the form did not turn on its grid");
    rig.editor.apply(Command::Undo).unwrap();
    assert!(rig.grid().is_level() && rig.grid().at == [0.0; 3], "one step of undo");
}

#[test]
fn a_ring_turns_every_form_on_the_grid_as_one() {
    let mut rig = Rig::new();
    // Whole grids are worked on.
    rig.panel.whole = true;
    rig.editor.apply(Command::Add { form: "cube".into(), grid: Some(0), at: None }).unwrap();
    rig.editor.apply(Command::Select(Some(0))).unwrap();
    let centre = rig.centre();
    let radius = RING * (centre - rig.view().eye).length();
    let on_ring = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        centre + (Vec3::X * cos + Vec3::Y * sin) * radius
    };
    let (from, to) = (rig.at(on_ring(30.0)), rig.at(on_ring(80.0)));
    let before = rig.editor.document.forms().to_vec();
    rig.key(egui::Key::R, true);
    rig.wait();
    rig.drag(from, to, false);
    assert!(!rig.grid().is_level());
    assert_eq!(rig.editor.document.forms(), before, "no form moved on the grid");
    assert!((rig.centre() - centre).length() < 0.01, "the grid turned about its middle");
}

#[test]
fn dragging_a_side_moves_that_side_and_leaves_the_opposite_one() {
    let mut rig = Rig::new();
    // As it stands, and turned a quarter on its grid: the dots must
    // follow the turn.
    for quarter in [false, true] {
        if quarter {
            rig.editor.apply(Command::Turn { id: 0, by: about_upright(false) }).unwrap();
        }
        let before = rig.cube();
        // The dot on the cube's high x side, pulled 5 microbricks outward.
        let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
        let (dot, outward) = rig.dot(&before, handle);
        let (from, to) = (rig.at(dot), rig.at(dot + outward * 5.0));
        rig.drag(from, to, false);
        let after = rig.cube();
        let ends = |placed: &Placed| {
            let (low, high) = placed.bounds();
            (low[0] + placed.at[0], high[0] + placed.at[0])
        };
        let grew = handle.setting;
        assert_eq!(after.form.get(grew), before.form.get(grew) + 5, "that size grew by 5");
        let others = (0..3).filter(|i| *i != grew);
        assert!(others.clone().all(|i| after.form.get(i) == before.form.get(i)), "and no other");
        assert_eq!(ends(&after).1, ends(&before).1 + 5 * CELLS, "the side dragged moved 5 microbricks");
        assert_eq!(ends(&after).0, ends(&before).0, "the opposite side stayed");
        rig.editor.apply(Command::Undo).unwrap();
        assert_eq!(rig.cube(), before, "the whole drag is one step");
    }
}

#[test]
fn with_shift_a_dot_resizes_the_form_evenly() {
    let mut rig = Rig::new();
    let before = rig.cube();
    let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
    let (dot, outward) = rig.dot(&before, handle);
    let (from, to) = (rig.at(dot), rig.at(dot + outward * 4.0));
    rig.drag(from, to, true);
    let after = rig.cube();
    assert_eq!([0, 1, 2].map(|i| after.form.get(i)), [25, 25, 25], "every side moved out by 4");
    let ends = |placed: &Placed| {
        let (low, high) = placed.bounds();
        [0, 1, 2].map(|a| (low[a] + placed.at[a], high[a] + placed.at[a]))
    };
    let (was, now) = (ends(&before), ends(&after));
    let out = 4 * CELLS;
    assert!((0..3).all(|a| now[a] == (was[a].0 - out, was[a].1 + out)), "{was:?} to {now:?}");
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!(rig.cube(), before, "the whole drag is one step");
}

#[test]
fn shift_pressed_part_way_through_a_drag_takes_effect_from_there() {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // A dot: 3 outward plain, then with Shift held, still 3 out.
    let mut rig = Rig::new();
    let before = rig.cube();
    let handle = before.handles().into_iter().find(|h| h.axis == 0 && h.high).unwrap();
    let (dot, outward) = rig.dot(&before, handle);
    let (from, to) = (rig.at(dot), rig.at(dot + outward * 3.0));
    rig.frame(vec![egui::Event::PointerMoved(from)], false);
    rig.frame(vec![button(from, true)], false);
    rig.frame(vec![egui::Event::PointerMoved(to)], false);
    assert_eq!([0, 1, 2].map(|i| rig.cube().form.get(i)), [20, 17, 17]);
    rig.frame(vec![egui::Event::PointerMoved(to + egui::vec2(0.5, 0.0))], true);
    assert_eq!([0, 1, 2].map(|i| rig.cube().form.get(i)), [23, 23, 23], "evenly, once Shift is down");
    rig.frame(vec![button(to, false)], true);
    // A form: along the ground, then with Shift up from where it is.
    let mut rig = Rig::new();
    let grab = rig.top();
    let (from, along) = (rig.at(grab), rig.at(grab + Vec3::new(8.0, 0.0, 0.0)));
    rig.frame(vec![egui::Event::PointerMoved(from)], false);
    rig.frame(vec![button(from, true)], false);
    rig.frame(vec![egui::Event::PointerMoved(along)], false);
    assert_eq!(rig.cube().at, [16, 0, 0], "8 microbricks along");
    rig.frame(vec![egui::Event::PointerMoved(along + egui::vec2(0.0, -1.0))], true);
    let up = rig.at(grab + Vec3::new(8.0, 0.0, 6.0));
    rig.frame(vec![egui::Event::PointerMoved(up)], true);
    let at = rig.cube().at;
    assert_eq!((at[0], at[1]), (16, 0), "it keeps the place it was dragged to");
    assert!((10..=14).contains(&at[2]), "and rises from there, 5 to 7 microbricks: {at:?}");
}

#[test]
fn a_circle_is_stretched_by_its_side_dots_and_grown_evenly_with_shift() {
    let mut rig = Rig::new();
    rig.editor = Editor::new(Document::of(Form::new("circle").unwrap()), Vec::new());
    let circle = |rig: &Rig| rig.settings::<5>();
    assert_eq!(circle(&rig), [24, 4, 4, 0, 0]);
    // The dot on its high x side, pulled 6 outward: longer along x.
    let pull = |rig: &mut Rig, axis: usize, by: f32, shift: bool| rig.pull(|h| h.axis == axis && h.high, by, shift);
    pull(&mut rig, 0, 6.0, false);
    assert_eq!(circle(&rig), [24, 4, 4, 6, 0], "stretched along x; thickness and depth as they were");
    let (low, high) = rig.cube().bounds();
    assert_eq!((low[0], high[0], low[1], high[1]), (-64, 64, -52, 52), "in cells");
    // With Shift, the same dot makes it a circle again, of its longer
    // side, and grows that evenly: the radius, with no stretch left.
    pull(&mut rig, 0, 5.0, true);
    assert_eq!(circle(&rig), [35, 4, 4, 0, 0]);
    pull(&mut rig, 2, 3.0, false);
    assert_eq!(circle(&rig), [35, 4, 7, 0, 0], "the top's dot is the depth");
    assert_eq!(rig.cube().at[2], 0, "its foot stays on the ground");
    // With Shift, the foot goes down as far as the top goes up.
    pull(&mut rig, 2, 2.0, true);
    assert_eq!(circle(&rig), [35, 4, 11, 0, 0]);
    assert_eq!(rig.cube().at[2], -2 * CELLS, "2 microbricks down");
}

/// Choosing where a form's picture is taken from: the corner the
/// pointer is near, else the edge, else the face it is over, is the
/// place, as the form's own frame has it; the chooser then stops. A
/// click on nothing stops it with nothing chosen.
#[cfg(feature = "dev")]
#[test]
fn a_pictures_place_is_chosen_on_the_forms_box() {
    let mut rig = Rig::new();
    let placed = rig.cube();
    let id = placed.id;
    rig.editor.apply(Command::Choose { ids: vec![id], toggle: false }).unwrap();
    let (low, high) = placed.bounds();
    let (middle, half) = ((vec3(low) + vec3(high)) / 2.0, (vec3(high) - vec3(low)) / 2.0);
    let place = |way: Vec3, rig: &Rig| rig.at(rig.stand().point(middle + half * way));
    let seen = |rig: &Rig| rig.editor.previews.view("cube", [0.0; 3], [2.0; 3]);
    for (way, view) in [
        // A corner, the middle of an edge, and a point well inside a face.
        (Vec3::new(1.0, -1.0, 1.0), [1, -1, 1]),
        (Vec3::new(1.0, -1.0, 0.0), [1, -1, 0]),
        (Vec3::new(1.0, 0.3, -0.2), [1, 0, 0]),
    ] {
        rig.panel.previewing = true;
        let at = place(way, &rig);
        rig.frame(vec![egui::Event::PointerMoved(at)], false);
        rig.drag(at, at, false);
        assert!(!rig.panel.previewing, "it stops once a place is chosen");
        let mut previews = rig.editor.previews.clone();
        previews.set(&placed.form, view);
        assert_eq!(seen(&rig), previews.view("cube", [0.0; 3], [2.0; 3]), "{way}");
        assert_eq!(rig.editor.selected, Some(id), "the click selects nothing else");
    }
    // A click on nothing stops it and changes nothing.
    rig.panel.previewing = true;
    let before = seen(&rig);
    rig.drag(egui::pos2(1150.0, 60.0), egui::pos2(1150.0, 60.0), false);
    assert!(!rig.panel.previewing);
    assert_eq!(seen(&rig), before);
}

/// The ground hides what is under it from an eye above it: a ruler's
/// numbers sunk into the ground are not shown. From under the ground
/// they are, since the ground is not drawn from there.
#[test]
fn the_ground_hides_what_is_under_it() {
    let above = View::new(
        &Fly::framing(Vec3::splat(-10.0), Vec3::splat(10.0), [35.0, 30.0, 1.0]).camera(),
        Vec2::new(800.0, 600.0),
    );
    let below = View::new(
        &Fly::framing(Vec3::splat(-10.0), Vec3::splat(10.0), [35.0, -30.0, 1.0]).camera(),
        Vec2::new(800.0, 600.0),
    );
    assert!(under(&above, Vec3::new(0.0, 0.0, -2.0)));
    assert!(!under(&above, Vec3::new(0.0, 0.0, 2.0)));
    assert!(!under(&below, Vec3::new(0.0, 0.0, -2.0)));
}

/// A control point's dot is over its point on the screen, wherever
/// the camera is, and in front of the surface the point is on: nearer
/// the eye than its point. So a vase's lowest point, where its wall
/// leans out over its foot, has its dot there to be seen and taken.
#[test]
fn a_control_points_dot_is_over_its_point_and_nearer_the_eye() {
    let mut rig = Rig::new();
    rig.editor = Editor::new(Document::of(Form::new("revolve").unwrap()), Vec::new());
    let placed = rig.cube();
    let (view, stand) = (rig.view(), rig.stand());
    for view in [
        view,
        View::new(
            &Fly::framing(Vec3::splat(-30.0), Vec3::splat(60.0), [-120.0, 5.0, 1.0]).camera(),
            Vec2::new(1600.0, 900.0),
        ),
    ] {
        for handle in placed.handles() {
            let (point, dot) = (stand.side(&placed, handle).0, stand.dot(&view, &placed, handle));
            let apart = view.on_screen(point).unwrap() - view.on_screen(dot).unwrap();
            assert!(apart.length() < 0.01, "{handle:?}: {apart} off its point on the screen");
            assert!(dot.distance(view.eye) < point.distance(view.eye) - 0.5, "{handle:?}");
        }
    }
}

#[test]
fn with_shift_a_pyramid_is_resized_in_proportion() {
    let mut rig = Rig::new();
    let mut form = Form::new("pyramid").unwrap();
    [(1, 40), (2, 24), (3, 16)].into_iter().for_each(|(at, size)| form.set(at, size));
    rig.editor = Editor::new(Document::of(form), Vec::new());
    assert_eq!(rig.settings::<4>(), [0, 40, 24, 16]);
    // A side's dot pulled out: all three sizes grow alike, so the
    // shape is kept, to the nearest microbrick.
    let kept = |sizes: [i64; 4]| {
        let times = sizes[1] as f64 / 40.0;
        [24.0, 16.0].iter().zip(&sizes[2..]).all(|(was, now)| (was * times - *now as f64).abs() <= 1.0)
    };
    rig.pull(|h| h.axis == 1 && h.high, 3.0, true);
    let grown = rig.settings::<4>();
    assert!(grown[1] > 40 && kept(grown), "{grown:?}");
    // The apex's dot: larger again, every way.
    rig.pull(|h| h.axis == 2, 2.0, true);
    let again = rig.settings::<4>();
    assert!(again[1] > grown[1] && again[3] > grown[3] && kept(again), "{again:?}");
    // Without Shift a side's dot is its own size alone.
    rig.pull(|h| h.axis == 0 && h.high, 4.0, false);
    assert_eq!(rig.settings::<4>(), [0, again[1] + 4, again[2], again[3]]);
}

#[test]
fn a_dot_under_either_leg_of_an_arch_is_the_length_of_both_legs() {
    let mut rig = Rig::new();
    rig.editor = Editor::default();
    rig.editor.apply(Command::Add { form: "arch".into(), grid: None, at: None }).unwrap();
    assert!(rig.cube().at[2] > 0, "set down above the ground, which would hide the dots");
    // Seen from low down: from above, each leg hides the dot under it.
    rig.fly = Fly::framing(Vec3::new(-25.0, -5.0, 0.0), Vec3::new(25.0, 5.0, 45.0), [35.0, -15.0, 1.0]);
    let top = |rig: &Rig| rig.cube().at[2] + rig.cube().bounds().1[2];
    let crown = top(&rig);
    for (high, by, legs) in [(true, 5.0, 5), (false, 3.0, 8), (true, -20.0, 0)] {
        rig.pull(|h| h.aside.is_some_and(|(_, end, _)| end == high), by, false);
        assert_eq!(rig.settings::<4>()[3], legs, "pulled down, longer; never less than none");
        assert_eq!(top(&rig), crown, "the crown stays where it is");
    }
}

#[test]
fn a_left_drag_on_nothing_changes_no_form_and_leaves_the_camera() {
    let mut rig = Rig::new();
    let (document, camera) = (rig.editor.document.clone(), rig.fly);
    rig.drag(egui::pos2(1100.0, 60.0), egui::pos2(1150.0, 100.0), false);
    assert_eq!(rig.editor.document, document);
    let stands = |fly: &Fly| (fly.eye, fly.heading, fly.tilt);
    assert_eq!(stands(&rig.fly), stands(&camera));
}

#[test]
fn the_right_button_turns_the_camera_and_the_middle_one_slides_it() {
    let mut rig = Rig::new();
    let (document, start) = (rig.editor.document.clone(), rig.fly);
    // Dragged up the screen again and again, it tilts up and stops at
    // straight up.
    let (low, high) = (egui::pos2(900.0, 700.0), egui::pos2(900.0, 100.0));
    for _ in 0..6 {
        rig.drag_with(egui::PointerButton::Secondary, low, high);
    }
    assert_eq!(rig.fly.eye, start.eye, "it turns where it stands");
    let straight_up = std::f32::consts::FRAC_PI_2;
    assert_eq!(rig.fly.tilt.abs(), straight_up, "it stops straight up or down: {}", rig.fly.tilt);

    // The middle button, pressed on the cube's top: that point follows
    // the pointer.
    let mut rig = Rig::new();
    let grab = rig.top();
    let (from, to) = (rig.at(grab), rig.at(grab) + egui::vec2(120.0, -80.0));
    rig.drag_with(egui::PointerButton::Middle, from, to);
    assert_eq!((rig.fly.heading, rig.fly.tilt), (start.heading, start.tilt), "it does not turn");
    let now = rig.at(grab);
    assert!((now - to).length() < 3.0, "the point grabbed is at {now:?}, the pointer at {to:?}");
    assert_eq!(rig.editor.document, document, "neither button changes a form");
}

#[test]
fn a_held_key_keeps_the_camera_flying_with_no_new_events() {
    let mut rig = Rig::new();
    let eye = |rig: &Rig| rig.view().eye;
    assert!(!rig.frame(Vec::new(), false), "still, with no key down");
    let start = eye(&rig);
    assert!(rig.key(egui::Key::W, true), "flying from the press");
    assert_eq!(eye(&rig), start, "the frame of the press only starts it: no jump");
    // The key sends nothing more while it is held: frames must follow
    // all the same, and each must move the camera, a little further
    // each time as it gathers speed.
    let mut steps = Vec::new();
    for _ in 0..4 {
        let before = eye(&rig);
        assert!(rig.frame(Vec::new(), false), "still flying");
        steps.push((eye(&rig) - before).length());
    }
    assert!(steps[0] > 0.0 && steps.windows(2).all(|pair| pair[1] > pair[0]), "{steps:?}");
    // Shift is four times the speed it is gathering.
    let slow = rig.fly;
    let mut fast = Rig::new();
    fast.key(egui::Key::W, true);
    for _ in 0..4 {
        fast.frame(Vec::new(), true);
    }
    let flown = |fly: &Fly| (fly.eye - start).length();
    assert!((flown(&fast.fly) / flown(&slow) - 4.0).abs() < 0.1, "with Shift held");
    // Let go, it comes to rest within a moment and then asks no more.
    rig.key(egui::Key::W, false);
    let mut frames = 0;
    while rig.frame(Vec::new(), false) {
        frames += 1;
        assert!(frames < 100, "it never came to rest");
    }
}

#[test]
fn ctrl_z_undoes_and_does_not_turn_the_form() {
    let mut rig = Rig::new();
    rig.editor.apply(Command::Move { id: 0, at: [5, 0, 0] }).unwrap();
    let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
    let z = egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: ctrl };
    rig.frame_with(vec![z], ctrl);
    let cube = rig.cube();
    assert_eq!((cube.at, cube.quarter), ([0, 0, 0], brickwright_core::brick::shape::UPRIGHT));
    assert!(rig.editor.can_redo());
}

/// Ctrl+A selects every form, and A alone with Ctrl held flies nowhere.
#[test]
fn ctrl_a_selects_every_form() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    let second = rig
        .editor
        .apply(Command::Add { form: "cube".into(), grid: Some(0), at: Some([40, 0, 0]) })
        .unwrap()
        .unwrap();
    rig.editor.apply(Command::Select(None)).unwrap();
    let eye = rig.fly.eye;
    let ctrl = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
    let a = egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: ctrl };
    rig.frame_with(vec![a], ctrl);
    assert_eq!(rig.editor.chosen(), [first, second].into_iter().collect());
    assert_eq!(rig.fly.eye, eye, "Ctrl+A is not a fly key");
}

/// Shift and a click on a second form selects it with the first, and
/// shows its settings; the dots of both are there to take hold of,
/// and a tap of the turning key turns both. A click without Shift
/// selects the one clicked alone.
#[test]
fn forms_selected_together_each_have_their_dots_and_turn_together() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    rig.editor.apply(Command::Choose { ids: vec![first], toggle: false }).unwrap();
    let second = rig
        .editor
        .apply(Command::Add { form: "cube".into(), grid: Some(0), at: Some([40, 0, 0]) })
        .unwrap()
        .unwrap();
    rig.editor.apply(Command::Select(Some(first))).unwrap();
    let middle = |rig: &Rig, id: u32| {
        let placed = *rig.editor.document.get(id).unwrap();
        let (low, high) = placed.bounds();
        rig.at(Stand::of(&rig.grid(), &placed).point((vec3(low) + vec3(high)) / 2.0))
    };
    let at = middle(&rig, second);
    rig.drag(at, at, true);
    assert_eq!(rig.editor.chosen(), [first, second].into_iter().collect());
    assert_eq!(rig.editor.selected, Some(second), "the latest is the one shown");
    // The first form's side dot, though its settings are not shown.
    let width = rig.cube().form.get(0);
    rig.pull(|h| h.axis == 0 && h.high, 4.0, false);
    assert_eq!(rig.cube().form.get(0), width + 4, "the first form's dot takes hold");
    assert_eq!(rig.editor.chosen().len(), 2, "still both");
    rig.key(egui::Key::R, true);
    rig.key(egui::Key::R, false);
    for id in [first, second] {
        assert_eq!(rig.editor.document.get(id).unwrap().quarter, about_upright(true), "{id}");
    }
    let at = middle(&rig, first);
    rig.drag(at, at, false);
    assert_eq!(rig.editor.chosen(), [first].into_iter().collect());
}

/// Forms selected together go together: a drag of one moves them all
/// and leaves them selected, and with Shift a dot of one resizes every
/// one in proportion. Each drag is one step of undo. Over a form the
/// pointer is the move arrows.
#[test]
fn forms_selected_together_move_and_resize_together() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    // 30 microbricks along y: 60 cells.
    let add = Command::Add { form: "cube".into(), grid: Some(0), at: Some([0, 60, 0]) };
    let second = rig.editor.apply(add).unwrap().unwrap();
    rig.editor.apply(Command::Set { id: second, key: "width".into(), value: 10 }).unwrap();
    rig.editor.apply(Command::Choose { ids: vec![first, second], toggle: false }).unwrap();
    let at = |rig: &Rig, id| rig.editor.document.get(id).unwrap().at;
    let sizes = |rig: &Rig, id| {
        let form = rig.editor.document.get(id).unwrap().form;
        [0, 1, 2].map(|i| form.get(i))
    };
    let grab = rig.top();
    rig.frame(vec![egui::Event::PointerMoved(rig.at(grab))], false);
    rig.frame(Vec::new(), false);
    assert_eq!(rig.icon, egui::CursorIcon::Move, "over a form");
    rig.drag(rig.at(grab), rig.at(grab + Vec3::new(10.0, -6.0, 0.0)), false);
    assert_eq!((at(&rig, first), at(&rig, second)), ([20, -12, 0], [20, 48, 0]), "10 and -6 microbricks");
    assert_eq!(rig.editor.chosen(), [first, second].into_iter().collect(), "both still");
    assert_eq!(rig.editor.selected, Some(first), "the one dragged is shown");
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!((at(&rig, first), at(&rig, second)), ([0, 0, 0], [0, 60, 0]), "one step");
    // With Shift the first cube's dot, 4 out, makes it 25 from 17 every
    // way, and the second as many times what it was, about its middle.
    let middle = |rig: &Rig, id| {
        let placed = *rig.editor.document.get(id).unwrap();
        let (low, high) = placed.bounds();
        [0, 1, 2].map(|a| low[a] + high[a] + 2 * placed.at[a])
    };
    let (was, started) = (middle(&rig, second), sizes(&rig, second));
    rig.pull(|h| h.axis == 0 && h.high, 4.0, true);
    let times = started.map(|size| (size as f64 * 25.0 / 17.0).round() as i64);
    assert_eq!((sizes(&rig, first), sizes(&rig, second)), ([25; 3], times));
    let now = middle(&rig, second);
    assert!((0..3).all(|a| (now[a] - was[a]).abs() <= 1), "{was:?} to {now:?}");
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!(sizes(&rig, second), started, "one step");
}

/// Two cubes selected together: a side dot of one, dragged out, adds
/// the same microbricks to the other's size on that side, and each
/// keeps its own opposite side where it was. The drag is one step of
/// undo for both.
#[test]
fn a_side_of_one_of_two_selected_cubes_resizes_both_by_as_much() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    // 30 microbricks along y: 60 cells.
    let add = Command::Add { form: "cube".into(), grid: Some(0), at: Some([0, 60, 0]) };
    let second = rig.editor.apply(add).unwrap().unwrap();
    rig.editor.apply(Command::Set { id: second, key: "width".into(), value: 10 }).unwrap();
    rig.editor.apply(Command::Choose { ids: vec![first, second], toggle: false }).unwrap();
    // The low x side of each, and its sizes.
    let low = |rig: &Rig, id| {
        let placed = *rig.editor.document.get(id).unwrap();
        (placed.bounds().0[0] + placed.at[0], [0, 1, 2].map(|i| placed.form.get(i)))
    };
    let was = [low(&rig, first), low(&rig, second)];
    rig.pull(|h| h.axis == 0 && h.high, 5.0, false);
    let now = [low(&rig, first), low(&rig, second)];
    for (was, now) in was.iter().zip(&now) {
        assert_eq!(now.1, [was.1[0] + 5, was.1[1], was.1[2]], "5 wider, and no other size");
        assert_eq!(now.0, was.0, "the opposite side stayed");
    }
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!([low(&rig, first), low(&rig, second)], was, "one step");
}

/// A form selected with the one whose dot is dragged takes the change
/// only if it has a dot for a setting of the same key on that side: a
/// sphere has a width, as a cube has, and a circle has none. With
/// Shift, a sphere grows in the same proportion, and the circle is
/// still left as it was.
#[test]
fn a_selected_form_without_the_dots_setting_is_left_as_it_is() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    let add = |rig: &mut Rig, form: &str, at| {
        let add = Command::Add { form: form.into(), grid: Some(0), at: Some(at) };
        rig.editor.apply(add).unwrap().unwrap()
    };
    // 40 and 60 microbricks aside, in cells.
    let sphere = add(&mut rig, "sphere", [0, 80, 0]);
    let circle = add(&mut rig, "circle", [0, -120, 0]);
    let all = vec![first, sphere, circle];
    rig.editor.apply(Command::Choose { ids: all, toggle: false }).unwrap();
    let form = |rig: &Rig, id| rig.editor.document.get(id).unwrap().form;
    let (round, ring) = (form(&rig, sphere), form(&rig, circle));
    rig.pull(|h| h.axis == 0 && h.high, 4.0, false);
    assert_eq!(form(&rig, sphere).get(0), round.get(0) + 4, "the sphere is 4 wider");
    assert_eq!(form(&rig, circle), ring, "the circle has no width");
    let (round, ring) = (form(&rig, sphere), form(&rig, circle));
    let cube = form(&rig, first).get(0);
    rig.pull(|h| h.axis == 0 && h.high, 4.0, true);
    let times = form(&rig, first).get(0) as f64 / cube as f64;
    let grown = form(&rig, sphere);
    for setting in 0..3 {
        // Made round first, from its width, and then grown.
        let wanted = round.get(0) as f64 * times;
        assert!((grown.get(setting) as f64 - wanted).abs() <= 0.5, "{setting}: {grown:?}");
    }
    assert_eq!(form(&rig, circle), ring, "the circle is left as it was");
}

/// The slice tool: the pointer over the form puts an X plane at its
/// middle, which a click keeps; the side under the pointer is then
/// darkened, and a click cuts it out and ends the tool. A right click
/// passes over a plane; Escape, or a click off the form, leaves.
#[test]
fn the_slice_tool_puts_a_plane_and_cuts_the_side_chosen() {
    let mut rig = Rig::new();
    let whole = rig.cube().bricks();
    rig.panel.slicing = true;
    let at = rig.at(rig.top());
    rig.frame(vec![egui::Event::PointerMoved(at)], false);
    rig.frame(Vec::new(), false);
    let (low, high, _) = rig.cube().cutting();
    let middle = (low[0] as f32 + 0.5 * (high[0] - low[0]) as f32).round();
    let (id, shown) = rig.viewport.sliced.expect("the form is shown sliced");
    assert_eq!((id, shown.planes, shown.shade), (0, [Some(middle), None, None], None));
    assert!(rig.picture, "while a plane is put, the pointer is the mouse with its wheel");
    let click = |rig: &mut Rig| {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        rig.frame(vec![button(true)], false);
        rig.frame(vec![button(false)], false);
    };
    click(&mut rig);
    rig.frame(Vec::new(), false);
    let (_, shown) = rig.viewport.sliced.unwrap();
    let (shade_low, _) = shown.shade.expect("the part under the pointer is darkened");
    assert!(!rig.picture && rig.icon == egui::CursorIcon::Crosshair, "a cross while a part is chosen");
    assert_eq!(shade_low.x, middle, "the high side of the plane, where the pointer is");
    assert_eq!(rig.cube().form.cuts(), 0, "nothing is cut until the part is clicked");
    click(&mut rig);
    assert_eq!(rig.cube().form.cuts(), 1);
    assert!(!rig.panel.slicing && rig.viewport.slicing.is_none(), "the tool is done");
    rig.frame(Vec::new(), false);
    assert!(!rig.picture, "and the usual pointer is back");
    let bricks = rig.cube().bricks();
    // The plane is in microbricks, as the form is cut; the bricks are in
    // cells.
    assert!(bricks.iter().all(|b| b.max()[0] as f32 <= middle * CELLS as f32), "the high side is gone");
    assert!(!bricks.is_empty() && bricks != whole);
    // A right click passes over the X plane: the Y plane is put next.
    // Escape leaves the tool.
    rig.editor.apply(Command::Undo).unwrap();
    rig.panel.slicing = true;
    rig.frame(Vec::new(), false);
    let right = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Default::default(),
    };
    rig.frame(vec![right(true)], false);
    rig.frame(vec![right(false)], false);
    assert!(rig.panel.slicing, "still on");
    assert!(rig.viewport.slicing.as_ref().unwrap().words(&rig.editor).contains("Box Cut Y"));
    rig.key(egui::Key::Escape, true);
    assert!(!rig.panel.slicing, "Escape leaves it");
    assert_eq!(rig.cube().form.cuts(), 0, "with nothing cut");
    // A click on the ground leaves it too, and selects nothing, as any
    // click there does.
    rig.panel.slicing = true;
    rig.frame(Vec::new(), false);
    let ground = egui::pos2(SIZE.x - 40.0, SIZE.y - 40.0);
    rig.drag(ground, ground, false);
    assert!(!rig.panel.slicing && rig.editor.selected.is_none());
    assert_eq!(rig.cube().form.cuts(), 0);
}

/// Forms on one grid do not overlap. A form dragged along the ground
/// over another climbs onto it, and comes down again past it; the other
/// stays where it is. A form resized into another pushes it clear, in
/// the same step of undo.
#[test]
fn a_dragged_form_climbs_over_others_and_a_grown_one_pushes_them() {
    let mut rig = Rig::new();
    let first = rig.cube().id;
    // 20 microbricks along x: 40 cells. Every place below is in cells.
    let add = Command::Add { form: "cube".into(), grid: Some(0), at: Some([40, 0, 0]) };
    let second = rig.editor.apply(add).unwrap().unwrap();
    let at = |rig: &Rig, id| rig.editor.document.get(id).unwrap().at;
    let grab = rig.top();
    // Part way, over the second cube: the first is on top of it.
    let top = rig.editor.document.get(second).unwrap().bounds().1[2];
    rig.drag(rig.at(grab), rig.at(grab + Vec3::new(16.0, 0.0, 0.0)), false);
    assert_eq!(at(&rig, first), [32, 0, top], "on top of it");
    assert_eq!(at(&rig, second), [40, 0, 0], "the other stays");
    // Past it, clear again: there.
    rig.editor.apply(Command::Move { id: first, at: [0, 0, 0] }).unwrap();
    rig.drag(rig.at(grab), rig.at(grab + Vec3::new(40.0, 0.0, 0.0)), false);
    assert_eq!((at(&rig, first), at(&rig, second)), ([80, 0, 0], [40, 0, 0]));
    // Resized into it, the first pushes the second clear.
    rig.editor.apply(Command::Move { id: first, at: [0, 0, 0] }).unwrap();
    rig.editor.apply(Command::Move { id: second, at: [28, 0, 0] }).unwrap();
    let get = |rig: &Rig, id| *rig.editor.document.get(id).unwrap();
    assert!(!brickwright_core::document::overlap::overlap(&get(&rig, first), &get(&rig, second)));
    rig.pull(|h| h.axis == 0 && h.high, 4.0, true);
    let (a, b) = (get(&rig, first), get(&rig, second));
    assert!(!brickwright_core::document::overlap::overlap(&a, &b), "pushed clear");
    assert!(b.at[0] > 28 && b.at[1] == 0 && b.at[2] == 0, "along x: {:?}", b.at);
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!(at(&rig, second), [28, 0, 0], "one step takes back the push too");
}

/// Where whole grids are worked on, the grids selected together are
/// each framed by their box, and an arrow moves them all as far.
#[test]
fn grids_selected_together_move_together() {
    let mut rig = Rig::new();
    rig.panel.whole = true;
    let first = rig.cube().id;
    // A grid of its own 40 microbricks along y: 80 cells.
    let add = Command::Add { form: "cube".into(), grid: None, at: Some([0, 80, 0]) };
    let second = rig.editor.apply(add).unwrap().unwrap();
    let grid_of = |rig: &Rig, id| *rig.editor.document.grid(rig.editor.document.get(id).unwrap().grid).unwrap();
    assert_ne!(grid_of(&rig, first).id, grid_of(&rig, second).id, "a grid each");
    let before = grid_of(&rig, second).at;
    rig.editor.apply(Command::Choose { ids: vec![second, first], toggle: false }).unwrap();
    rig.frame(Vec::new(), false);
    let framed = rig.viewport.marks.len();
    rig.editor.apply(Command::Select(Some(first))).unwrap();
    rig.frame(Vec::new(), false);
    assert!(framed > rig.viewport.marks.len(), "two boxes, then one");
    rig.editor.apply(Command::Choose { ids: vec![second, first], toggle: false }).unwrap();
    let size = (rig.centre() - rig.view().eye).length();
    let on_arrow = rig.centre() + Vec3::Y * ARROW * size * 0.8;
    let (from, to) = (rig.at(on_arrow), rig.at(on_arrow + Vec3::new(0.0, 9.0, 0.0)));
    rig.key(egui::Key::M, true);
    rig.drag(from, to, false);
    let moved = grid_of(&rig, first).at;
    assert!((7.0..=10.0).contains(&moved[1]), "moved along y: {moved:?}");
    let other = grid_of(&rig, second).at;
    assert_eq!([other[0] - before[0], other[1] - before[1], other[2] - before[2]], moved);
}

#[test]
fn a_tap_of_the_turning_key_is_a_quarter_turn_about_the_upright() {
    let mut rig = Rig::new();
    rig.editor.apply(Command::Set { id: 0, key: "width".into(), value: 6 }).unwrap();
    let wide = |rig: &Rig| {
        let (low, high) = rig.cube().bounds();
        [0, 1, 2].map(|a| (high[a] - low[a]) / CELLS)
    };
    assert_eq!(wide(&rig), [6, 17, 17]);
    rig.key(egui::Key::R, true);
    rig.key(egui::Key::R, false);
    assert_eq!(wide(&rig), [17, 6, 17], "a quarter turn about z");
    assert_eq!(rig.cube().quarter, about_upright(true), "clockwise seen from above");
    assert!(rig.grid().is_level(), "the form turned on its grid; the grid did not turn");
    // With Shift, the other way: back where it was.
    rig.frame_with(vec![key(egui::Key::R, true)], shift());
    rig.frame_with(vec![key(egui::Key::R, false)], shift());
    assert_eq!(rig.cube().quarter, brickwright_core::brick::shape::UPRIGHT);
    rig.editor.apply(Command::Undo).unwrap();
    assert_eq!(rig.cube().quarter, about_upright(true), "each tap is a step of undo");
}

fn key(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
}

fn shift() -> egui::Modifiers {
    egui::Modifiers { shift: true, ..Default::default() }
}

#[test]
fn held_the_turning_key_stands_the_form_the_way_the_cursor_chooses() {
    let mut rig = Rig::new();
    // The cursor to the +x side of the form's middle, off the cube.
    let (low, high) = rig.cube().bounds();
    let middle = rig.stand().point((vec3(low) + vec3(high)) / 2.0);
    let beside = rig.at(middle + Vec3::X * 40.0);
    rig.frame(vec![egui::Event::PointerMoved(beside)], false);
    rig.key(egui::Key::R, true);
    rig.wait();
    assert_eq!(rig.cube().quarter, brickwright_core::brick::shape::UPRIGHT, "nothing until let go");
    rig.key(egui::Key::R, false);
    assert_eq!(up_of(rig.cube().quarter), 0, "its top faces +x");
    // Held again with the cursor above it: stood up again.
    let above = rig.at(middle + Vec3::Z * 40.0);
    rig.frame(vec![egui::Event::PointerMoved(above)], false);
    rig.key(egui::Key::R, true);
    rig.wait();
    rig.key(egui::Key::R, false);
    assert_eq!(up_of(rig.cube().quarter), 4, "its top faces up");
}

#[test]
fn keys_do_nothing_while_a_menu_reads_them() {
    let mut rig = Rig::new();
    rig.editor.apply(Command::Move { id: 0, at: [3, 0, 0] }).unwrap();
    let before = rig.cube();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
    let press = egui::Event::Key {
        key: egui::Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let input = egui::RawInput { screen_rect: Some(rect), events: vec![press], ..Default::default() };
    let stage = Stage::built(&rig.editor);
    let Rig { context, viewport, editor, fly, panel, controls, .. } = &mut rig;
    let mut output = context.run_ui(input, |ui| {
        viewport.show(ui.ctx(), rect, editor, &stage, fly, panel, controls, false, 0.016);
    });
    output.textures_delta.clear();
    assert_eq!(rig.cube(), before);
}
