//! The handles a press can take hold of in the view: the dots, the
//! arrows and the rings, the box a form turns by, and where on the screen
//! each stands; and what a press or a click there does.

use super::*;

/// How a form stands in the world: its grid's turn, and where the form's
/// own origin is.
#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub(super) turn: Quat,
    pub(super) origin: Vec3,
}

impl Stand {
    pub(super) fn of(grid: &Grid, placed: &Placed) -> Stand {
        let turn = Quat::from_array(grid.turn);
        Stand { turn, origin: Vec3::from(grid.at) + turn * vec3(placed.at) }
    }

    /// A point of the form's own frame, in the world.
    pub(super) fn point(&self, local: Vec3) -> Vec3 {
        self.origin + self.turn * local
    }

    /// Where a handle's dot is in the world, the direction its side moves
    /// outward, and the direction it stands clear of the form in.
    pub(super) fn side(&self, placed: &Placed, handle: Handle) -> (Vec3, Vec3, Vec3) {
        let (low, high) = placed.bounds();
        let (low, high) = (vec3(low), vec3(high));
        let mut at = (low + high) / 2.0;
        let inset = handle.inset as f32;
        at[handle.axis] =
            if handle.high { high[handle.axis] - inset } else { low[handle.axis] + inset };
        if let Some((axis, end, halves)) = handle.aside {
            let inset = halves as f32 / 2.0;
            at[axis] = if end { high[axis] - inset } else { low[axis] + inset };
        }
        let out = |axis: usize, high: bool| AXES[axis] * if high { 1.0 } else { -1.0 };
        let outward = out(handle.axis, handle.high);
        let clear = handle.stands.map_or(outward, |(axis, end)| {
            at[axis] = if end { high[axis] } else { low[axis] };
            out(axis, end)
        });
        (self.point(at), self.turn * outward, self.turn * clear)
    }
}

impl Stand {
    /// The box drawn round the form while the turning key is held: its
    /// middle in the world, and half its size along each axis of the grid.
    /// It is the form's own box and a little more, so that it covers the
    /// form whatever the form's shape.
    pub(super) fn case(&self, placed: &Placed) -> (Vec3, Vec3) {
        let (low, high) = placed.bounds();
        let (low, high) = (vec3(low), vec3(high));
        (self.point((low + high) / 2.0), (high - low) / 2.0 + Vec3::splat(CASE))
    }

    /// Which way of the form's grid the cursor's ray chooses on that box.
    pub(super) fn face(&self, placed: &Placed, view: &View, ray: Vec3) -> usize {
        let (middle, half) = self.case(placed);
        let back = self.turn.inverse();
        face_at(back * (view.eye - middle), back * ray, half)
    }

    /// How far the pointer has pulled a handle's dot: along the dot's own
    /// axis, outward; along its second axis if it has one, towards where
    /// that makes its second setting more; and away from the point the
    /// form grows from (see [`Stand::grows_from`]).
    pub(super) fn pulled(
        &self,
        view: &View,
        placed: &Placed,
        handle: Handle,
        at: Vec2,
    ) -> [f32; 3] {
        let (dot, outward, _) = self.side(placed, handle);
        let second = handle.also.map_or(0.0, |(_, axis, more)| {
            let way = self.turn * AXES[axis] * if more { 1.0 } else { -1.0 };
            view.along(at, dot, way)
        });
        let away = (dot - self.grows_from()).try_normalize().unwrap_or(outward);
        [view.along(at, dot, outward), second, view.along(at, dot, away)]
    }

    /// The point a form grows from when it is resized in proportion: its
    /// own origin, which is a revolve's axis at the ground, and a circle's
    /// and a pyramid's middle at their foot.
    pub(super) fn grows_from(&self) -> Vec3 {
        self.point(Vec3::ZERO)
    }

    /// Where a handle's dot is: off the middle of its side, clear of the
    /// form, so that it is not half sunk in it nor mistaken for part of it.
    ///
    /// A control point's dot, one that moves two ways, is on its point,
    /// which is on the form's surface: it is drawn as far towards the eye
    /// from there. Along the line from the point to the eye it is over the
    /// point on the screen wherever the camera is, and in front of the
    /// surface, so it is seen and taken hold of. Pushed square to the
    /// surface it would stand off the point, too far where the surface
    /// curves and into the ground under a foot that leans out.
    pub(super) fn dot(&self, view: &View, placed: &Placed, handle: Handle) -> Vec3 {
        let (on_side, _, clear) = self.side(placed, handle);
        let clear = match handle.also {
            Some(_) => (view.eye - on_side).normalize_or_zero(),
            None => clear,
        };
        on_side + clear * DOT_OFF * view.span(on_side)
    }

    /// The handle whose dot is under a point of the screen, if it can be
    /// seen there: a dot behind the form is not taken hold of through it.
    /// Of several dots within reach it is the nearest, so that of a
    /// spline's dots close together the one pointed at is taken.
    pub(super) fn dot_under(
        &self,
        view: &View,
        stage: &Stage,
        placed: &Placed,
        chosen: Option<(u32, usize)>,
        at: Vec2,
    ) -> Option<Handle> {
        let off = |handle: &Handle| {
            let dot = self.dot(view, placed, *handle);
            let far = view.on_screen(dot).map(|p| (p - at).length())?;
            (far <= REACH.max(DOT) && !Stand::hidden(view, stage, dot)).then_some(far)
        };
        let within =
            dots(placed, chosen).into_iter().filter_map(|handle| Some((off(&handle)?, handle)));
        within.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, handle)| handle)
    }

    /// Whether a point of the world is hidden from the eye by a brick.
    pub(super) fn hidden(view: &View, stage: &Stage, at: Vec3) -> bool {
        let (ray, far) = ((at - view.eye).normalize(), (at - view.eye).length());
        // A dot sits on the form's own face, so a brick must be clearly
        // nearer than it to hide it.
        stage.pick(view.eye, ray).is_some_and(|hit| hit.far < far - 0.5) || under(view, at)
    }
}

/// Whether the ground hides a point from the eye: the point is under it
/// and the eye above. From under the ground, the ground is not drawn.
pub(super) fn under(view: &View, at: Vec3) -> bool {
    view.eye.z > 0.0 && at.z < -0.05
}

/// Every form selected, each with its grid and how it stands: the one
/// whose settings the panel shows last, so that it is drawn over the rest
/// and taken hold of first where two are under the pointer alike.
pub(super) fn active(editor: &Editor) -> Vec<(Placed, Grid, Stand)> {
    let others = editor.chosen().into_iter().filter(|id| Some(*id) != editor.selected);
    let stands = |id: u32| {
        let placed = *editor.document.get(id)?;
        let grid = *editor.document.grid(placed.grid)?;
        Some((placed, grid, Stand::of(&grid, &placed)))
    };
    others.chain(editor.selected).filter_map(stands).collect()
}

/// The selected form, its grid, and how it stands.
#[cfg(feature = "dev")]
pub(super) fn selected(editor: &Editor) -> Option<(Placed, Grid, Stand)> {
    let placed = *editor.selected()?;
    let grid = *editor.document.grid(placed.grid)?;
    Some((placed, grid, Stand::of(&grid, &placed)))
}

/// The middle of everything on a grid: on the grid, and in the world. The
/// arrows and rings stand here, and the rings turn the grid about it.
pub(super) fn hub(document: &Document, grid: &Grid) -> Option<(Vec3, Vec3)> {
    let (low, high) = document.grid_bounds(grid.id)?;
    let middle = (vec3(low) + vec3(high)) / 2.0;
    Some((middle, Vec3::from(grid.in_world(middle.to_array()))))
}

/// The dots of a form that are shown and can be taken hold of: all of
/// them, but that a dot folded away is there only while the dot it is
/// tied to is the one chosen.
pub(super) fn dots(placed: &Placed, chosen: Option<(u32, usize)>) -> Vec<Handle> {
    let shown = |handle: &Handle| {
        !handle.folded || handle.tied.is_some_and(|tied| chosen == Some((placed.id, tied)))
    };
    placed.handles().into_iter().filter(shown).collect()
}

/// The chosen control point's dot, if its form is one of those selected.
pub(super) fn chosen_dot(
    editor: &Editor,
    chosen: Option<(u32, usize)>,
) -> Option<(Placed, Stand, Handle)> {
    let (id, setting) = chosen?;
    let (placed, _, stand) = active(editor).into_iter().find(|(placed, ..)| placed.id == id)?;
    let is = |handle: &Handle| handle.setting == setting && handle.wheel.is_some();
    Some((placed, stand, placed.handles().into_iter().find(is)?))
}

/// The two heads of the double arrow over a control point's dot, in the
/// world. It lies along the line between the control points either side
/// of its own, which is the way the curve runs past the point, and is the
/// longer the more the point's pull.
pub(super) fn arrow(
    view: &View,
    placed: &Placed,
    stand: &Stand,
    handle: Handle,
) -> Option<[Vec3; 2]> {
    let points: Vec<Handle> =
        placed.handles().into_iter().filter(|handle| handle.wheel.is_some()).collect();
    let at = points.iter().position(|point| *point == handle)?;
    let dot = |at: usize| stand.dot(view, placed, points[at]);
    let along = dot((at + 1).min(points.len() - 1)) - dot(at.saturating_sub(1));
    let pull = placed.form.get(handle.wheel?.0) as f32;
    let reach = along.try_normalize().unwrap_or(Vec3::X) * (PULL_ARROW[0] + PULL_ARROW[1] * pull);
    Some([dot(at) - reach, dot(at) + reach])
}

/// The points of a ring about `axis` round `centre`, for drawing and for
/// finding whether the pointer is on it.
pub(super) fn ring(centre: Vec3, axis: usize, radius: f32) -> impl Iterator<Item = Vec3> {
    let (u, w) = across(axis);
    let (u, w) = (AXES[u], AXES[w]);
    (0..=48).map(move |k| {
        let (sin, cos) = (k as f32 * std::f32::consts::TAU / 48.0).sin_cos();
        centre + (u * cos + w * sin) * radius
    })
}

/// The angle of the pointer round `centre` about `axis`: where the ray
/// through it meets the ring's plane.
pub(super) fn angle(view: &View, at: Vec2, centre: Vec3, axis: usize) -> Option<f32> {
    let hit = view.on_plane(at, centre, AXES[axis])? - centre;
    let (u, w) = across(axis);
    Some(hit.dot(AXES[w]).atan2(hit.dot(AXES[u])))
}

/// How far a point of the screen is from a line between two others.
pub(super) fn from_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + (b - a) * along)).length()
}

/// Where the arrows stand and the three ways they point. For a whole grid
/// they stand at the middle of what is on it and point along the world's
/// axes. For a form within a grid they stand at the form's middle and
/// point along the grid's axes, which the form keeps to.
pub(super) fn pointers(
    editor: &Editor,
    whole: bool,
    placed: &Placed,
    grid: &Grid,
    stand: &Stand,
) -> Option<(Vec3, [Vec3; 3])> {
    if whole {
        return hub(&editor.document, grid).map(|(_, centre)| (centre, AXES));
    }
    let (low, high) = placed.bounds();
    Some((stand.point((vec3(low) + vec3(high)) / 2.0), AXES.map(|axis| stand.turn * axis)))
}

/// The pointer to show over a ring, an arrow or a dot: the resize arrows
/// that lie nearest the way it moves on the screen. An arrow moves along
/// a line, and so does a dot with one setting; a ring moves along itself,
/// round its middle. A dot that moves two ways, as a spline's control
/// point does, shows the four arrows of a move.
pub(super) fn pointer_for(view: &View, grip: &Drag, at: Option<Vec2>) -> Option<egui::CursorIcon> {
    let (from, along) = match *grip {
        Drag::Side { handle, .. } if handle.also.is_some() => return Some(egui::CursorIcon::Move),
        Drag::Side { handle, was, stand, .. } => {
            let (from, along, _) = stand.side(&was, handle);
            (from, along)
        }
        Drag::Arrow { centre, along, .. } => (centre, along),
        Drag::Ring { centre, axis, .. } => {
            let out = view.on_plane(at?, centre, AXES[axis])? - centre;
            (centre + out, AXES[axis].cross(out).normalize_or_zero())
        }
        _ => return None,
    };
    // A step along it that is small beside its distance, so that both of
    // its ends are in front of the eye.
    let step = along * (from - view.eye).length() * 0.05;
    let way = view.on_screen(from + step)? - view.on_screen(from)?;
    // The screen's y runs downward. Eighths of a turn, from level.
    let eighth = (way.y.atan2(way.x) / std::f32::consts::FRAC_PI_4).round() as i32;
    Some(match eighth.rem_euclid(4) {
        0 => egui::CursorIcon::ResizeHorizontal,
        1 => egui::CursorIcon::ResizeNwSe,
        2 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeNeSw,
    })
}

/// The ring, arrow or dot of the selected form that a press at `at` takes
/// hold of, if it is on one.
pub(super) fn grip(
    editor: &Editor,
    stage: &Stage,
    view: &View,
    chosen: Option<(u32, usize)>,
    at: Vec2,
    whole: bool,
    arrows: bool,
    rings: bool,
) -> Option<Drag> {
    let on_screen = |world: Vec3| view.on_screen(world);
    let all = active(editor);
    let &(_, grid, _) = all.last()?;
    // Of the rings, or of the arrows, the one nearest the press is taken:
    // two of them often cross on the screen.
    let nearest = |distances: [Option<f32>; 3]| {
        let within = distances.into_iter().enumerate().filter_map(|(axis, d)| Some((axis, d?)));
        within.filter(|(_, d)| *d <= REACH).min_by(|a, b| a.1.total_cmp(&b.1))
    };
    // The rings turn the selected form's grid.
    if let Some((middle, centre)) = hub(&editor.document, &grid).filter(|_| rings) {
        let size = (centre - view.eye).length();
        let distance = |axis: usize| {
            let points: Vec<Vec2> = ring(centre, axis, RING * size).filter_map(on_screen).collect();
            points.windows(2).map(|pair| from_segment(at, pair[0], pair[1])).min_by(f32::total_cmp)
        };
        if let Some((axis, _)) = nearest([0, 1, 2].map(distance)) {
            if let Some(from) = angle(view, at, centre, axis) {
                return Some(Drag::Ring { was: grid, middle, centre, axis, from, begun: false });
            }
        }
    }
    // The arrows of the selected form's grid, or within a grid those of
    // every form selected: the nearest.
    let forms = if whole { &all[all.len() - 1..] } else { &all[..] };
    if arrows {
        let near = forms.iter().filter_map(|(placed, grid, stand)| {
            let (centre, ways) = pointers(editor, whole, placed, grid, stand)?;
            let size = (centre - view.eye).length();
            let distance = |axis: usize| {
                let (a, b) = (on_screen(centre)?, on_screen(centre + ways[axis] * ARROW * size)?);
                Some(from_segment(at, a, b))
            };
            let (axis, far) = nearest([0, 1, 2].map(distance))?;
            let (along, form) = (ways[axis], (!whole).then_some(*placed));
            let from = view.along(at, centre, along);
            Some((far, Drag::Arrow { was: *grid, form, centre, axis, along, from, begun: false }))
        });
        if let Some((_, drag)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some(drag);
        }
    }
    // A whole grid has no dots: they are a form's. Of the dots of every
    // form selected, the nearest.
    if whole {
        return None;
    }
    let near = all.iter().filter_map(|(placed, _, stand)| {
        let handle = stand.dot_under(view, stage, placed, chosen, at)?;
        let far = on_screen(stand.dot(view, placed, handle))?.distance(at);
        let from = stand.pulled(view, placed, handle, at);
        Some((far, Drag::Side { handle, from, was: *placed, stand: *stand, begun: false }))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, drag)| drag)
}

/// What a press at `at` takes hold of (see the top of this file).
pub(super) fn press(
    editor: &Editor,
    stage: &Stage,
    view: &View,
    chosen: Option<(u32, usize)>,
    at: Vec2,
    shift: bool,
    whole: bool,
    arrows: bool,
    rings: bool,
) -> Drag {
    if let Some(grip) = grip(editor, stage, view, chosen, at, whole, arrows, rings) {
        return grip;
    }
    let ray = view.ray(at);
    let hit = stage.pick(view.eye, ray).and_then(|hit| {
        let placed = editor.document.get(hit.id)?;
        Some((placed, editor.document.grid(placed.grid)?, hit.far))
    });
    match hit {
        Some((placed, grid, far)) => {
            let grab = view.eye + ray * far;
            Drag::Form {
                id: placed.id,
                upright: shift,
                grab,
                from: view.along(at, grab, Vec3::Z),
                was: placed.at,
                back: Quat::from_array(grid.turn).inverse(),
                alone: whole.then_some(*grid),
                moved: 0.0,
                begun: false,
            }
        }
        None => Drag::Empty { moved: 0.0 },
    }
}

/// Whether a file on the clipboard is the prefab this editor put there by
/// its own Copy: then what was copied is pasted as forms, beside where it
/// was copied from, and the file is not opened over them.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn own(file: &std::path::Path) -> bool {
    crate::export::clipboard::prefab_path().is_ok_and(|ours| ours == file)
}

/// A click in the view: on a form, selects it, or takes its colour for the
/// selected form if the panel's pick is on; on nothing, selects nothing.
/// With the panel's tool on, or Shift held, the form is selected with
/// those that are, and is the one whose settings the panel shows; or, if
/// it was selected, no longer. Where whole grids are worked on, a form
/// stands for every form on its grid.
pub(super) fn click(
    editor: &mut Editor,
    stage: &Stage,
    view: &View,
    panel: &mut Panel,
    at: Vec2,
    shift: bool,
) {
    let more = panel.selecting || shift;
    let hit = stage.pick(view.eye, view.ray(at)).map(|hit| hit.id);
    let colour = hit.and_then(|id| editor.document.get(id)).map(|placed| placed.colour);
    let group = hit.map(|id| editor.group(id, panel.whole));
    let command = match (std::mem::take(&mut panel.picking), editor.selected, colour, group) {
        (true, Some(id), Some(colour), _) => Command::Paint { id, colour },
        (_, _, _, Some(ids)) if more => Command::Choose { ids, toggle: true },
        // With the tool, a click on nothing leaves what is selected.
        (_, _, _, None) if more => return,
        _ => Command::Select(hit),
    };
    let _ = editor.apply(command);
    // A whole grid: the rest of its forms with the one clicked.
    if let Some(ids) = hit.filter(|_| !more && panel.whole).map(|id| editor.group(id, true)) {
        let _ = editor.apply(Command::Choose { ids, toggle: false });
    }
}
