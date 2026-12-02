//! A drag in hand, and the forms it moves, turns or resizes with the one
//! taken hold of.

use super::*;

/// The other forms selected with the one a drag has hold of, or where
/// whole grids are worked on the other grids selected with its grid, as
/// they were when the drag began: the drag moves, turns or resizes them
/// all alike. Each form has the turn from the world to its grid with it.
/// A drag of a form or grid that is not selected has none with it.
#[derive(Default)]
pub(super) struct Others {
    pub(super) forms: Vec<(Placed, Quat)>,
    pub(super) grids: Vec<Grid>,
}

impl Others {
    /// Those with the form `id`, or with grid `grid` for whole grids.
    pub(super) fn of(editor: &Editor, whole: bool, id: Option<u32>, grid: Option<u32>) -> Others {
        let chosen = editor.chosen();
        if whole {
            let grids = chosen_grids(editor);
            if !grids.iter().any(|g| Some(g.id) == grid) {
                return Others::default();
            }
            return Others { grids: grids.into_iter().filter(|g| Some(g.id) != grid).collect(), forms: Vec::new() };
        }
        if !id.is_some_and(|id| chosen.contains(&id)) {
            return Others::default();
        }
        let back = |placed: &Placed| {
            let grid = editor.document.grid(placed.grid)?;
            Some((*placed, Quat::from_array(grid.turn).inverse()))
        };
        let forms = chosen.iter().filter(|other| Some(**other) != id);
        Others { forms: forms.filter_map(|id| back(editor.document.get(*id)?)).collect(), grids: Vec::new() }
    }

    /// Each moved by `by` in the world from where it was: a form to the
    /// nearest cell of its grid, a grid anywhere. The forms go in one
    /// command with `main`, the form the drag has hold of, so that none is
    /// stopped by another moving with it. With `climb`, as along the
    /// ground, they are raised together onto whatever they would meet
    /// ([`brickwright_core::document::overlap::lift`]); otherwise, where one would
    /// overlap a form that is not moving, none of them moves.
    pub(super) fn moved(
        &self,
        editor: &mut Editor,
        begun: &mut bool,
        by: Vec3,
        main: Option<(u32, [i32; 3])>,
        climb: bool,
    ) {
        let others = self.forms.iter().map(|(placed, back)| {
            let to = vec3(placed.at) + *back * by;
            (placed.id, to.to_array().map(|v| cells(f64::from(v))))
        });
        let mut moves: Vec<(u32, [i32; 3])> = main.into_iter().chain(others).collect();
        if climb {
            let document = &editor.document;
            let to: Vec<Placed> =
                moves.iter().filter_map(|&(id, at)| Some(Placed { at, ..*document.get(id)? })).collect();
            let up = brickwright_core::document::overlap::lift(document, &to);
            moves.iter_mut().for_each(|(_, at)| at[2] = at[2].saturating_add(up));
        }
        if !moves.is_empty() {
            change(editor, begun, Command::MoveMany(moves));
        }
        for grid in &self.grids {
            let to = kept(grid.turn, (Vec3::from(grid.at) + by).to_array());
            change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
        }
    }

    /// Each grid turned by `by` about `centre` in the world, from how it
    /// stood.
    pub(super) fn turned(&self, editor: &mut Editor, begun: &mut bool, by: Quat, centre: Vec3) {
        for grid in &self.grids {
            let turn = (by * Quat::from_array(grid.turn)).normalize();
            change(editor, begun, Command::TurnGrid { grid: grid.id, turn: turn.to_array() });
            let to = kept(turn.to_array(), (centre + by * (Vec3::from(grid.at) - centre)).to_array());
            change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
        }
    }

    /// Each form that has a dot like `dragged` resized as that dot pulled
    /// by `pull`, as if its own dot were dragged: the same microbricks
    /// added, or with Shift the same proportion, each form growing from
    /// its own anchor. A dot is like it if it is on the same side (axis
    /// and end) and changes a setting of the same key: two cubes' widths,
    /// or a cube's and a sphere's. A form with no such dot is left as it
    /// is: it has nothing that change means.
    pub(super) fn resized(&self, editor: &mut Editor, begun: &mut bool, key: &str, dragged: Handle, pull: Pull) {
        for (placed, _) in &self.forms {
            let like = |handle: &Handle| {
                (handle.axis, handle.high) == (dragged.axis, dragged.high)
                    && placed.form.settings()[handle.setting].key == key
            };
            if let Some(handle) = placed.handles().into_iter().find(like) {
                resize(editor, begun, placed, handle, pull);
            }
        }
    }
}

/// A form's box: its low corner and its high one, in microbricks.
type Box3 = ([i32; 3], [i32; 3]);

/// How far a dot has been pulled, in the terms each form it resizes
/// takes it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pull {
    /// The dot's own setting by its gain for each of `steps`, whole
    /// microbricks, and its second setting, if it has one, by `second`.
    By { steps: i64, second: i64 },
    /// With Shift: the settings that resize the form evenly, each by its
    /// own gain for each of `steps`.
    Even { steps: i64 },
    /// With Shift: the settings that resize the form evenly, each `times`
    /// what it was.
    Times(f64),
}

/// Resizes the form `was` as its dot `handle` pulled by `pull` makes it,
/// from how it was when the drag began, and moves it so that it grows
/// from its anchor: where the dot is anchored, the opposite side stays,
/// or with Shift the middle; otherwise it grows about its origin. The
/// form goes through its own table's limits and is settled
/// ([`brickwright_core::document::Document::change`]). Returns its box
/// before and after, or `None` if it is gone.
///
/// The one way a dot resizes a form: the form dragged and each form
/// selected with it ([`Others::resized`]) go through here.
pub(super) fn resize(
    editor: &mut Editor,
    begun: &mut bool,
    was: &Placed,
    handle: Handle,
    pull: Pull,
) -> Option<(Box3, Box3)> {
    let shift = !matches!(pull, Pull::By { .. });
    // The dot's own setting, or with Shift the settings that resize the
    // form evenly: each by its own gain. They are set together, so the
    // form is settled once.
    let own = [(handle.setting, handle.gain)];
    let changed = if shift { handle.even } else { &own };
    // A dot whose own setting is not among those is a stretch: resized
    // evenly, the form is first as it is unstretched, so a stretched
    // circle becomes a circle and then grows.
    let stretch = changed.iter().all(|(setting, _)| *setting != handle.setting);
    let mut from = was.form.unstretched().filter(|_| stretch).unwrap_or(was.form);
    // And the settings that are to be alike are made so.
    for &setting in handle.alike.iter().filter(|_| shift) {
        from.set(setting, from.get(handle.setting));
    }
    let mut form = from;
    match pull {
        Pull::Times(times) => {
            for &(setting, _) in changed {
                form.set(setting, (from.get(setting) as f64 * times).round() as i64);
            }
        },
        Pull::By { steps, .. } | Pull::Even { steps } => {
            for &(setting, gain) in changed {
                form.set(setting, from.get(setting) + gain * steps);
            }
        },
    }
    if let (Pull::By { second, .. }, Some((setting, ..))) = (pull, handle.also) {
        form.set(setting, from.get(setting) + second);
    }
    let id = was.id;
    change(editor, begun, Command::Shape { id, form });
    let grown = editor.document.get(id).copied()?;
    let (before, after) = (was.bounds(), grown.bounds());
    if handle.anchored {
        let to = match shift {
            // Evenly: the middle of the form stays where it was.
            true => middle_kept(was, &grown),
            // The opposite side stays where it was: the form is moved by
            // however far that side would have gone.
            false => {
                let (mut to, a) = (was.at, handle.axis);
                to[a] += if handle.high { before.0[a] - after.0[a] } else { before.1[a] - after.1[a] };
                to
            },
        };
        change(editor, begun, Command::Move { id, at: to });
    }
    Some((before, after))
}

/// Where a form resized evenly from `was` to `grown` stands so that its
/// middle stays where it was: every side moves out as far as the one
/// opposite it, the foot as far as the top.
pub(super) fn middle_kept(was: &Placed, grown: &Placed) -> [i32; 3] {
    let (before, after) = (was.bounds(), grown.bounds());
    std::array::from_fn(|a| was.at[a] + (before.0[a] + before.1[a] - after.0[a] - after.1[a]).div_euclid(2))
}

/// What a press in the view has taken hold of.
#[derive(Clone, Copy, Default)]
pub(super) enum Drag {
    #[default]
    Nothing,
    /// Nothing, and how far the pointer has moved since the press: a
    /// press that does not move is a click on nothing.
    Empty { moved: f32 },
    /// A rectangle drawn with the panel's tool, from where it was pressed:
    /// the forms in it are selected with those that are.
    Box { from: Vec2, moved: f32 },
    /// A form by its bricks: along the ground, or up and down. `grab` is the
    /// point of it that was pressed, `was` where it stood on its grid, and
    /// `back` the turn from the world to its grid.
    Form {
        id: u32,
        upright: bool,
        grab: Vec3,
        from: f32,
        was: [i32; 3],
        back: Quat,
        /// Its grid as it was, where whole grids are worked on: the drag
        /// then moves the grid.
        alone: Option<Grid>,
        moved: f32,
        begun: bool,
    },
    /// A grid by an arrow, along one axis of the world. `was` is the grid
    /// at the press and `centre` where the arrows stood.
    /// `along` is the way the arrow points in the world. With `form`, the
    /// arrow moves that form along its grid's axis by whole microbricks;
    /// with none, it moves the grid.
    Arrow { was: Grid, form: Option<Placed>, centre: Vec3, axis: usize, along: Vec3, from: f32, begun: bool },
    /// A grid by a ring, about one axis of the world through `centre`.
    /// `middle` is that centre on the grid, and `from` the angle of the press.
    Ring { was: Grid, middle: Vec3, centre: Vec3, axis: usize, from: f32, begun: bool },
    /// A side of a form by its blue dot. With Shift held, the form is
    /// resized evenly. `from` is where along the dot's axis it was taken
    /// hold of, and where along its second axis if it has one.
    Side { handle: Handle, from: [f32; 3], was: Placed, stand: Stand, begun: bool },
}

/// Hands the editor one change of a drag. The first that changes anything
/// is a step of undo; the rest are more of that step, so one undo takes
/// back the whole drag.
pub(super) fn change(editor: &mut Editor, begun: &mut bool, command: Command) {
    let before = editor.document.clone();
    // A drag's commands are made from what is there, so none is refused.
    let _ = if *begun { editor.apply_more(command) } else { editor.apply(command) };
    *begun |= editor.document != before;
}

impl Viewport {
    /// One frame of the drag in hand. `shift` is whether Shift is down now:
    /// it is read every frame, so pressing it or letting it go part-way
    /// through a drag takes effect from there.
    pub(super) fn dragged(&mut self, editor: &mut Editor, view: &View, at: Vec2, delta: Vec2, shift: bool) {
        // A form's place on its grid is in cells: a point of the view, in
        // microbricks, goes to the nearest.
        let nearest = |v: Vec3| -> [i32; 3] { v.to_array().map(|v| cells(f64::from(v))) };
        match &mut self.drag {
            Drag::Nothing => {},
            Drag::Empty { moved } | Drag::Box { moved, .. } => *moved += delta.length(),
            Drag::Form { id, upright, grab, from, was, back, alone, moved, begun } => {
                *moved += delta.length();
                if *moved < CLICK {
                    return;
                }
                // A form dragged is the form being edited. Dragged with
                // others selected, it is shown, and they stay selected.
                let others = &mut self.others;
                let together = !others.forms.is_empty() || !others.grids.is_empty();
                let _ = match together {
                    true => editor.apply(Command::Choose { ids: vec![*id], toggle: false }),
                    false => editor.apply(Command::Select(Some(*id))),
                };
                if *upright != shift {
                    // Those with it go on from where they are now, too.
                    for (placed, _) in &mut others.forms {
                        *placed = editor.document.get(placed.id).copied().unwrap_or(*placed);
                    }
                    for grid in &mut others.grids {
                        *grid = editor.document.grid(grid.id).copied().unwrap_or(*grid);
                    }
                    // Shift changed: the drag goes on from where the form
                    // is now, the other way. The point held has moved with
                    // the form.
                    let now = editor.document.get(*id).map_or(*was, |placed| placed.at);
                    *grab += back.inverse() * (vec3(now) - vec3(*was));
                    if let Some(grid) = alone {
                        let now = editor.document.grid(grid.id).map_or(grid.at, |grid| grid.at);
                        *grab += Vec3::from(now) - Vec3::from(grid.at);
                        grid.at = now;
                    }
                    (*was, *upright, *from) = (now, shift, view.along(at, *grab, Vec3::Z));
                    if !shift {
                        // Along the ground, the pointer is where it holds
                        // the form from here on.
                        *grab = view.on_level(at, grab.z).unwrap_or(*grab);
                    }
                }
                let by = if *upright {
                    Vec3::Z * (view.along(at, *grab, Vec3::Z) - *from)
                } else {
                    view.on_level(at, grab.z).map_or(Vec3::ZERO, |now| now - *grab)
                };
                let main = match alone {
                    // A whole grid goes where the pointer does in the
                    // world, with everything on it.
                    Some(grid) => {
                        let to = kept(grid.turn, (Vec3::from(grid.at) + by).to_array());
                        change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
                        None
                    },
                    // The pointer's move in the world, as a move on the grid.
                    None => Some((*id, nearest(vec3(*was) + *back * by))),
                };
                // Along the ground, a form climbs onto what it meets.
                others.moved(editor, begun, by, main, !*upright);
            },
            Drag::Arrow { was, form, centre, axis, along, from, begun } => {
                let far = view.along(at, *centre, *along) - *from;
                // Within its grid by cells; a grid to any place at all,
                // where a level grid then keeps to cells. Those selected
                // with it go as far.
                let far = if form.is_some() { microbricks(cells(f64::from(far))) } else { far };
                let main = form.map(|placed| {
                    let mut to = placed.at;
                    to[*axis] += cells(f64::from(far));
                    (placed.id, to)
                });
                if main.is_none() {
                    let to = kept(was.turn, (Vec3::from(was.at) + *along * far).to_array());
                    change(editor, begun, Command::MoveGrid { grid: was.id, at: to });
                }
                self.others.moved(editor, begun, *along * far, main, false);
            },
            Drag::Ring { was, middle, centre, axis, from, begun } => {
                let Some(now) = angle(view, at, *centre, *axis) else { return };
                let by = Quat::from_axis_angle(AXES[*axis], now - *from);
                let turn = (by * Quat::from_array(was.turn)).normalize();
                change(editor, begun, Command::TurnGrid { grid: was.id, turn: turn.to_array() });
                // The grid turns about the middle of what is on it, not
                // about its origin: it is moved so that the middle stays.
                let to = kept(turn.to_array(), (*centre - turn * *middle).to_array());
                change(editor, begun, Command::MoveGrid { grid: was.id, at: to });
                // The grids selected with it turn as far about the same
                // centre.
                self.others.turned(editor, begun, by, *centre);
            },
            Drag::Side { handle, from, was, stand, begun } => {
                let now = stand.pulled(view, was, *handle, at);
                let [steps, second] = [0, 1].map(|way| (now[way] - from[way]).round() as i64);
                let pull = match (shift, handle.scaled) {
                    (false, _) => Pull::By { steps, second },
                    (true, false) => Pull::Even { steps },
                    // In proportion, about the point the form grows from:
                    // as many times what it was as the dot is now further
                    // from that point. A drag away from it is larger and
                    // towards it smaller, whichever way that is on the
                    // screen.
                    (true, true) => {
                        let reach = (stand.side(was, *handle).0 - stand.grows_from()).length();
                        let away = now[2] - from[2];
                        Pull::Times(((reach + away) / reach.max(1.0)).max(0.05) as f64)
                    },
                };
                let Some((before, after)) = resize(editor, begun, was, *handle, pull) else {
                    return;
                };
                // The forms selected with it take the same change, each
                // by its own dot on that side. With Shift that is the same
                // proportion: as many times what it was as this form is
                // now along the dot's axis, where the dot adds by gains.
                let a = handle.axis;
                let size = |b: ([i32; 3], [i32; 3])| (b.1[a] - b.0[a]).max(1) as f64;
                let carried = match pull {
                    Pull::Even { .. } => Pull::Times(size(after) / size(before)),
                    pull => pull,
                };
                let key = was.form.settings()[handle.setting].key;
                self.others.resized(editor, begun, key, *handle, carried);
            },
        }
    }
}
