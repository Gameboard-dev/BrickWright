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
            return Others {
                grids: grids.into_iter().filter(|g| Some(g.id) != grid).collect(),
                forms: Vec::new(),
            };
        }
        if !id.is_some_and(|id| chosen.contains(&id)) {
            return Others::default();
        }
        let back = |placed: &Placed| {
            let grid = editor.document.grid(placed.grid)?;
            Some((*placed, Quat::from_array(grid.turn).inverse()))
        };
        let forms = chosen.iter().filter(|other| Some(**other) != id);
        Others {
            forms: forms.filter_map(|id| back(editor.document.get(*id)?)).collect(),
            grids: Vec::new(),
        }
    }

    /// Each moved by `by` in the world from where it was: a form by whole
    /// microbricks along its grid, a grid anywhere. The forms go in one
    /// command with `main`, the form the drag has hold of, so that none is
    /// stopped by another moving with it; where one would overlap a form
    /// that is not moving, none of them moves.
    pub(super) fn moved(
        &self,
        editor: &mut Editor,
        begun: &mut bool,
        by: Vec3,
        main: Option<(u32, [i32; 3])>,
    ) {
        let others = self.forms.iter().map(|(placed, back)| {
            let to = (vec3(placed.at) + *back * by).round();
            (placed.id, [0, 1, 2].map(|a| to[a] as i32))
        });
        let moves: Vec<(u32, [i32; 3])> = main.into_iter().chain(others).collect();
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
            let to =
                kept(turn.to_array(), (centre + by * (Vec3::from(grid.at) - centre)).to_array());
            change(editor, begun, Command::MoveGrid { grid: grid.id, at: to });
        }
    }

    /// Each form resized evenly, `times` what it was: the settings that
    /// resize it with no stretch, which are those of its dot that changes
    /// the most of them with Shift, and its stretches. Where that dot
    /// keeps the opposite side, the form's middle stays where it was;
    /// otherwise it grows about its origin, as it does dragged itself.
    pub(super) fn resized(&self, editor: &mut Editor, begun: &mut bool, times: f64) {
        for (placed, _) in &self.forms {
            let handles = placed.handles();
            let Some(even) = handles.iter().max_by_key(|handle| handle.even.len()) else {
                continue;
            };
            let stretches = placed.form.settings().iter().enumerate();
            let stretches = stretches.filter(|(_, s)| matches!(s.kind, Kind::Plus { .. }));
            let settings = even.even.iter().map(|(setting, _)| *setting);
            let mut form = placed.form;
            for setting in settings.chain(stretches.map(|(i, _)| i)) {
                form.set(setting, (placed.form.get(setting) as f64 * times).round() as i64);
            }
            change(editor, begun, Command::Shape { id: placed.id, form });
            if even.anchored {
                let Some(grown) = editor.document.get(placed.id).copied() else { continue };
                let at = middle_kept(placed, &grown);
                change(editor, begun, Command::Move { id: placed.id, at });
            }
        }
    }
}

/// Where a form resized evenly from `was` to `grown` stands so that its
/// middle stays where it was: every side moves out as far as the one
/// opposite it, the foot as far as the top.
pub(super) fn middle_kept(was: &Placed, grown: &Placed) -> [i32; 3] {
    let (before, after) = (was.bounds(), grown.bounds());
    std::array::from_fn(|a| {
        was.at[a] + (before.0[a] + before.1[a] - after.0[a] - after.1[a]).div_euclid(2)
    })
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
    Arrow {
        was: Grid,
        form: Option<Placed>,
        centre: Vec3,
        axis: usize,
        along: Vec3,
        from: f32,
        begun: bool,
    },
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
    pub(super) fn dragged(
        &mut self,
        editor: &mut Editor,
        view: &View,
        at: Vec2,
        delta: Vec2,
        shift: bool,
    ) {
        // A form's place on its grid is in whole microbricks.
        let whole = |v: Vec3| -> [i32; 3] { std::array::from_fn(|a| v[a].round() as i32) };
        match &mut self.drag {
            Drag::Nothing => {}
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
                    }
                    // The pointer's move in the world, as a move on the grid.
                    None => Some((*id, whole(vec3(*was) + *back * by))),
                };
                others.moved(editor, begun, by, main);
            }
            Drag::Arrow { was, form, centre, axis, along, from, begun } => {
                let far = view.along(at, *centre, *along) - *from;
                // Within its grid by whole microbricks; a grid to any
                // place at all, where a level grid then keeps to whole
                // microbricks. Those selected with it go as far.
                let far = if form.is_some() { far.round() } else { far };
                let main = form.map(|placed| {
                    let mut to = placed.at;
                    to[*axis] += far as i32;
                    (placed.id, to)
                });
                if main.is_none() {
                    let to = kept(was.turn, (Vec3::from(was.at) + *along * far).to_array());
                    change(editor, begun, Command::MoveGrid { grid: was.id, at: to });
                }
                self.others.moved(editor, begun, *along * far, main);
            }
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
            }
            Drag::Side { handle, from, was, stand, begun } => {
                let now = stand.pulled(view, was, *handle, at);
                let [cells, second] = [0, 1].map(|way| (now[way] - from[way]).round() as i64);
                // How far the dot is from the point the form grows from,
                // and how much further the pointer has taken it.
                let reach = (stand.side(was, *handle).0 - stand.grows_from()).length();
                let away = now[2] - from[2];
                // The dot's own setting, or with Shift the settings that
                // resize the form evenly: each by its own gain. They are
                // set together, so the form is settled once.
                let own = [(handle.setting, handle.gain)];
                let changed = if shift { handle.even } else { &own };
                // A dot whose own setting is not among those is a stretch:
                // resized evenly, the form is first as it is unstretched,
                // so a stretched circle becomes a circle and then grows.
                let stretch = changed.iter().all(|(setting, _)| *setting != handle.setting);
                let mut from = was.form.unstretched().filter(|_| stretch).unwrap_or(was.form);
                // And the settings that are to be alike are made so.
                for &setting in handle.alike.iter().filter(|_| shift) {
                    from.set(setting, from.get(handle.setting));
                }
                let mut form = from;
                if shift && handle.scaled {
                    // In proportion, about the point the form grows from:
                    // as many times what it was as the dot is now further
                    // from that point. A drag away from it is larger and
                    // towards it smaller, whichever way that is on the
                    // screen.
                    let times = ((reach + away) / reach.max(1.0)).max(0.05) as f64;
                    for &(setting, _) in changed {
                        form.set(setting, (from.get(setting) as f64 * times).round() as i64);
                    }
                } else {
                    for &(setting, gain) in changed {
                        form.set(setting, from.get(setting) + gain * cells);
                    }
                }
                if let Some((setting, ..)) = handle.also.filter(|_| !shift) {
                    form.set(setting, from.get(setting) + second);
                }
                let id = was.id;
                change(editor, begun, Command::Shape { id, form });
                let Some(grown) = editor.document.get(id).copied() else { return };
                let (before, after) = (was.bounds(), grown.bounds());
                if handle.anchored {
                    let to = match shift {
                        // Evenly: the middle of the form stays where it was.
                        true => middle_kept(was, &grown),
                        // The opposite side stays where it was: the form
                        // is moved by however far that side would have gone.
                        false => {
                            let (mut to, a) = (was.at, handle.axis);
                            to[a] += if handle.high {
                                before.0[a] - after.0[a]
                            } else {
                                before.1[a] - after.1[a]
                            };
                            to
                        }
                    };
                    change(editor, begun, Command::Move { id, at: to });
                }
                // With Shift, the forms selected with it are resized as
                // many times what they were as it is, along the dot's axis.
                if shift {
                    let a = handle.axis;
                    let size = |b: ([i32; 3], [i32; 3])| (b.1[a] - b.0[a]).max(1) as f64;
                    self.others.resized(editor, begun, size(after) / size(before));
                }
            }
        }
    }
}
