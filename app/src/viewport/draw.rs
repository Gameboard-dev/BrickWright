//! What is drawn over the scene each frame: the marks of the selected
//! form, the arrows and rings, the box of faces, and the frames of grids.

use super::*;

/// The twelve edges of a box on a grid, from `low` to `high`, as white
/// lines in the world.
pub(super) fn frame(grid: Grid, low: [i32; 3], high: [i32; 3]) -> impl Iterator<Item = Mark> {
    // Corner `c` is at the high side along each axis whose bit of `c` is set.
    let corner = move |c: usize| {
        let on_grid = [0, 1, 2].map(|a| microbricks(if c >> a & 1 == 1 { high[a] } else { low[a] }));
        Vec3::from(grid.in_world(on_grid))
    };
    // An edge joins two corners that differ along one axis.
    let edges = (0..8).flat_map(|c| (0..3).filter(move |a| c >> a & 1 == 0).map(move |a| (c, c | 1 << a)));
    edges.map(move |(a, b)| line(corner(a), corner(b), FRAME, [255; 3]))
}

/// How near the pointer is to a corner of a form's box, in points, for the
/// corner to be the place chosen for its picture; and, failing a corner,
/// to an edge for the edge to be. Failing both, the face it is over.
#[cfg(feature = "dev")]
pub(super) const CORNER_REACH: f32 = 16.0;
#[cfg(feature = "dev")]
pub(super) const EDGE_REACH: f32 = 10.0;

/// The colour of the place on a form's box the pointer is over while its
/// picture's place is chosen.
#[cfg(feature = "dev")]
pub(super) const GLOW: [u8; 3] = [255, 196, 64];

/// While the place the selected form's picture is taken from is chosen
/// (see [`crate::panel::previews`]): its box is drawn, the face, edge or corner
/// the pointer is over glows, and a click on it is the place. A click on
/// nothing, or Escape, stops. Returns whether the pointer is the
/// chooser's: the view does nothing else with it then.
#[expect(
    clippy::too_many_arguments,
    reason = "the view's painter, camera and the editor's state are each borrowed from a different owner for this call"
)]
#[cfg(feature = "dev")]
pub(super) fn choose_preview(
    ctx: &egui::Context,
    rect: egui::Rect,
    marks: &mut Vec<Mark>,
    editor: &mut Editor,
    panel: &mut Panel,
    view: &View,
    at: Option<Vec2>,
    pressed: bool,
) -> bool {
    let Some((placed, _, stand)) = selected(editor).filter(|_| panel.previewing) else {
        panel.previewing = false;
        return false;
    };
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        panel.previewing = false;
        return true;
    }
    let (low, high) = placed.bounds();
    let (middle, half) = ((vec3(low) + vec3(high)) / 2.0, (vec3(high) - vec3(low)) / 2.0);
    // A place's point, a box's corner or the middle of one of its edges
    // or faces, in the world and on the screen.
    let world = |place: [i8; 3]| stand.point(middle + half * Vec3::from(place.map(f32::from)));
    let screen = |place: [i8; 3]| view.on_screen(world(place));
    // The corners each place is between: an edge's two ends, and a face's
    // four corners in turn round it.
    let corners = |place: [i8; 3]| -> Vec<[i8; 3]> {
        let free: Vec<usize> = (0..3).filter(|a| place[*a] == 0).collect();
        let turn: &[(i8, i8)] = match free.len() {
            1 => &[(-1, 0), (1, 0)],
            _ => &[(-1, -1), (1, -1), (1, 1), (-1, 1)],
        };
        let corner = |&(u, w): &(i8, i8)| {
            let mut corner = place;
            corner[free[0]] = u;
            if let Some(&second) = free.get(1) {
                corner[second] = w;
            }
            corner
        };
        turn.iter().map(corner).collect()
    };
    let set = |place: &[i8; 3]| place.iter().filter(|way| **way != 0).count();
    let all: Vec<[i8; 3]> = crate::panel::previews::places().collect();
    let of = |count: usize| all.iter().copied().filter(move |place| set(place) == count);
    let nearest = |reach: f32, far: &dyn Fn([i8; 3], Vec2) -> Option<f32>, count: usize| {
        let at = at?;
        let near = of(count).filter_map(|place| Some((place, far(place, at)?)));
        near.filter(|(_, far)| *far < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(place, _)| place)
    };
    let to_corner = |place: [i8; 3], at: Vec2| Some(screen(place)?.distance(at));
    let to_edge = |place: [i8; 3], at: Vec2| {
        let ends = corners(place);
        Some(from_segment(at, screen(ends[0])?, screen(ends[1])?))
    };
    // A face the pointer is within, the nearest to the eye of those.
    let within = |place: [i8; 3], at: Vec2| {
        let round: Option<Vec<Vec2>> = corners(place).into_iter().map(screen).collect();
        let round = round?;
        let sides = (0..4).map(|k| (round[(k + 1) % 4] - round[k]).perp_dot(at - round[k]));
        let sides: Vec<f32> = sides.collect();
        let inside = sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
        inside.then(|| world(place).distance(view.eye))
    };
    let lit = nearest(CORNER_REACH, &to_corner, 3)
        .or_else(|| nearest(EDGE_REACH, &to_edge, 2))
        .or_else(|| nearest(f32::INFINITY, &within, 1));
    // The box, and the place glowing.
    for edge in of(2) {
        let ends = corners(edge);
        marks.push(line(world(ends[0]), world(ends[1]), FRAME, [255; 3]));
    }
    if let Some(place) = lit {
        let glow = |from, to| line(world(from), world(to), 3.0 * FRAME, GLOW);
        match set(&place) {
            3 => marks.push(ball(world(place), 4.0 * DOT, GLOW, 1.0)),
            2 => marks.push(glow(corners(place)[0], corners(place)[1])),
            _ => {
                let round = corners(place);
                marks.extend((0..4).map(|k| glow(round[k], round[(k + 1) % 4])));
                marks.extend([glow(round[0], round[2]), glow(round[1], round[3])]);
            },
        }
    }
    let corner = rect.left_bottom() + egui::vec2(14.0, -14.0);
    let words = egui::RichText::new(crate::text::console("preview_hint")).color(egui::Color32::WHITE);
    crate::ui::hint(ctx, egui::Align2::LEFT_BOTTOM, corner, words);
    if pressed {
        panel.previewing = false;
        if let Some(place) = lit {
            let (index, said) = crate::panel::previews::make(editor, place);
            panel.thumbs[index] = None;
            panel.notices.done(said);
        }
    }
    true
}

/// What is drawn over the selected form.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    /// Whether whole grids are worked on, and not the forms within one.
    pub(super) whole: bool,
    pub(super) rulers: bool,
    /// The one brick the rulers are along, if not the whole form.
    pub(super) brick: Option<Hit>,
    pub(super) arrows: bool,
    pub(super) rings: bool,
    /// The control point chosen, by its form and its dot's setting: a
    /// double arrow shows its pull, and the dots folded away with it are
    /// shown.
    pub(super) picked: Option<(u32, usize)>,
}

/// What stands over the selected form: its white dots, its rulers if they
/// are on, and its grid's arrows and rings while their keys are held.
#[expect(
    clippy::too_many_arguments,
    reason = "the view's painter, camera and the editor's state are each borrowed from a different owner for this call"
)]
pub(super) fn draw(
    painter: &egui::Painter,
    marks: &mut Vec<Mark>,
    scale: f32,
    lit: Option<(u32, Handle)>,
    view: &View,
    editor: &Editor,
    stage: &Stage,
    shown: Shown,
) {
    let Shown { whole, rulers, brick, arrows, rings, picked } = shown;
    let all = active(editor);
    let Some(&(placed, grid, stand)) = all.last() else { return };
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    if rulers {
        // Along the whole form, or along the one brick being measured.
        // The ruler reads in microbricks, from points of the view; a
        // brick's own frame is in cells.
        let (low, high) = brick.map_or(placed.bounds(), |hit| (hit.brick.min, hit.brick.max()));
        let world = |local: Vec3| match brick {
            Some(hit) => hit.model.transform_point3(local * CELLS as f32),
            None => stand.point(local),
        };
        let place = |local: Vec3| point(world(local));
        // Only the numbers are asked about one at a time: a ray each.
        let seen = |local: Vec3| {
            let at = world(local);
            point(at).filter(|_| !Stand::hidden(view, stage, at))
        };
        crate::tools::ruler::draw(painter, marks, scale, world, place, seen, view.eye, vec3(low), vec3(high));
    }
    // The dots of every form selected: balls the card draws, and hides
    // where a form is in front. The one under the pointer is lit.
    for (placed, _, stand) in all.iter().filter(|_| !whole) {
        let dots = dots(placed, picked);
        for handle in &dots {
            let looks = if handle.sizing { SIZING_LOOKS } else { DOT_LOOKS };
            let (colour, opaque) = looks[(Some((placed.id, *handle)) == lit) as usize];
            marks.push(ball(stand.dot(view, placed, *handle), 2.0 * DOT * scale, colour, opaque));
        }
        // The thin lines that tie one dot to another: a spline's control
        // points in turn, which its curve is drawn towards and not
        // through, and a path's handles to their anchors.
        let dot = |handle: &Handle| point(stand.dot(view, placed, *handle));
        for handle in &dots {
            let other = dots.iter().find(|other| Some(other.setting) == handle.tied);
            if let Some((from, to)) = other.and_then(|other| Some((dot(handle)?, dot(other)?))) {
                painter.line_segment([from, to], egui::Stroke::new(1.0, WHITE.gamma_multiply(0.6)));
            }
        }
    }
    // The chosen point's double arrow.
    if let Some((placed, stand, handle)) = chosen_dot(editor, picked).filter(|_| !whole) {
        let middle = point(stand.dot(view, &placed, handle));
        let heads = middle.zip(arrow(view, &placed, &stand, handle));
        if let Some((middle, [from, to])) = heads {
            for head in [from, to].into_iter().filter_map(point) {
                painter.arrow(middle, head - middle, egui::Stroke::new(2.5, WHITE));
            }
        }
    }
    // The arrows of the selected form's grid, or within a grid those of
    // every form selected.
    let forms = if whole { &all[all.len() - 1..] } else { &all[..] };
    for (placed, grid, stand) in forms.iter().filter(|_| arrows) {
        let Some((centre, ways)) = pointers(editor, whole, placed, grid, stand) else { continue };
        let size = (centre - view.eye).length();
        for axis in 0..3 {
            let (Some(a), Some(b)) = (point(centre), point(centre + ways[axis] * ARROW * size)) else {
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
    let Some((_, centre)) = hub(&editor.document, &grid) else { return };
    let size = (centre - view.eye).length();
    if rings {
        for (axis, &colour) in AXIS.iter().enumerate() {
            let points: Vec<egui::Pos2> = ring(centre, axis, RING * size).filter_map(point).collect();
            painter.add(egui::Shape::line(points.clone(), egui::Stroke::new(5.0, INK)));
            painter.add(egui::Shape::line(points, egui::Stroke::new(3.0, colour)));
        }
    }
}

/// The box of faces, drawn round the selected form while the turning key
/// is held: a face for each of the six ways the form's top may face in its
/// grid, the one the cursor chooses lit and named, the one it
/// faces now outlined.
pub(super) fn faces(painter: &egui::Painter, view: &View, editor: &Editor, ray: Option<Vec3>) {
    for (placed, _, stand) in active(editor) {
        faces_of(painter, view, &placed, &stand, ray);
    }
}

/// The box of faces round one form (see [`faces`]).
pub(super) fn faces_of(painter: &egui::Painter, view: &View, placed: &Placed, stand: &Stand, ray: Option<Vec3>) {
    let placed = *placed;
    let (middle, half) = stand.case(&placed);
    // With no cursor in the view, the way it faces now is the one chosen.
    let now = up_of(placed.quarter);
    let chosen = ray.map_or(now, |ray| stand.face(&placed, view, ray));
    // A face's middle and its four corners, in the world.
    let face = |f: usize| {
        let (_, _, u, v) = axes_of(f as u8);
        let (n, u, v) = (along(f), Vec3::AXES[u], Vec3::AXES[v]);
        let at = |a: f32, b: f32| middle + stand.turn * ((n + u * a + v * b) * half);
        (at(0.0, 0.0), [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, b)| at(a, b)))
    };
    let point = |world: Vec3| view.on_screen(world).map(|p| egui::pos2(p.x, p.y));
    // The far faces first, so that the near ones are painted over them.
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|a, b| {
        let far = |f: &usize| (face(*f).0 - view.eye).length_squared();
        far(b).total_cmp(&far(a))
    });
    for f in order {
        let Some(corners) = face(f).1.iter().map(|c| point(*c)).collect::<Option<Vec<_>>>() else {
            continue;
        };
        let fill = if f == chosen { CHOSEN } else { OTHER };
        let stroke = if f == now { egui::Stroke::new(2.5, NOW) } else { egui::Stroke::new(1.0, WHITE) };
        painter.add(egui::Shape::convex_polygon(corners, fill, stroke));
    }
    if let Some(at) = point(face(chosen).0) {
        let face = face_name(chosen);
        let said = match chosen == now {
            true => crate::text::words!("turning", "already", face = face),
            false => crate::text::words!("turning", "let_go", face = face),
        };
        // A dark copy under the light one reads against bricks and sky alike.
        let font = egui::FontId::proportional(14.0);
        let above = egui::Align2::CENTER_BOTTOM;
        painter.text(at + egui::vec2(1.0, 1.0), above, &said, font.clone(), INK);
        painter.text(at, above, said, font, WHITE);
    }
}
