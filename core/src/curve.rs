//! Smooth curves by control points.

/// A point of a plane.
pub type Point = [f64; 2];

/// How many points of the curve are taken between two of its control
/// points. The curve between two of those is taken as straight.
pub const FINE: usize = 24;

/// The points of a smooth curve through `through` in turn: [`FINE`] to
/// each stretch from one control point to the next, and its first.
/// `closed`, it comes back from the last to the first, and its first
/// point is given again at its end. Control points in the same place as
/// the one before them are passed over.
///
/// The curve is a centripetal Catmull-Rom spline: its neighbours steer it
/// through each control point, each counted as far off as the square root
/// of its distance, so the curve has no loop and no cusp however unevenly
/// the points are spaced.
/// https://en.wikipedia.org/wiki/Centripetal_Catmull%E2%80%93Rom_spline
/// Each stretch of it is drawn as the cubic Bezier curve that is the same
/// curve: from one control point to the next, with a handle a third of
/// the way along the heading at each.
/// https://en.wikipedia.org/wiki/B%C3%A9zier_curve#Cubic_B%C3%A9zier_curves
///
/// An open curve has no control point before its first or after its
/// last: each is steered as if the curve carried straight on, by the
/// image of its neighbour in it.
pub fn spline(through: &[Point], closed: bool) -> Vec<Point> {
    let mut points: Vec<Point> = through.to_vec();
    points.dedup();
    if closed && points.len() > 1 && points[0] == points[points.len() - 1] {
        points.pop();
    }
    let count = points.len() as isize;
    if count < 2 {
        return points;
    }
    // The control point at a place that may be off either end.
    let at = |place: isize| -> Point {
        let image = |end: isize, next: isize| {
            let (end, next) = (points[end as usize], points[next as usize]);
            [2.0 * end[0] - next[0], 2.0 * end[1] - next[1]]
        };
        match (closed, place) {
            (true, _) => points[place.rem_euclid(count) as usize],
            (false, -1) => image(0, 1),
            (false, place) if place >= count => image(count - 1, count - 2),
            (false, place) => points[place as usize],
        }
    };
    // The way the curve heads through a control point, and how far its
    // neighbours before and after count as being from it.
    let heading = |place: isize| -> (Point, f64, f64) {
        let (a, b, c) = (at(place - 1), at(place), at(place + 1));
        let apart = |p: Point, q: Point| (p[0] - q[0]).hypot(p[1] - q[1]).sqrt().max(1e-6);
        let (before, after) = (apart(a, b), apart(b, c));
        let way = [0, 1].map(|k| {
            (before * before * (c[k] - b[k]) + after * after * (b[k] - a[k]))
                / (before * after * (before + after))
        });
        (way, before, after)
    };
    let stretches = if closed { count } else { count - 1 };
    let mut curve = vec![points[0]];
    for stretch in 0..stretches {
        let (from, to) = (at(stretch), at(stretch + 1));
        let ((leaving, _, after), (arriving, before, _)) = (heading(stretch), heading(stretch + 1));
        let handles = [
            from,
            [0, 1].map(|k| from[k] + leaving[k] * after / 3.0),
            [0, 1].map(|k| to[k] - arriving[k] * before / 3.0),
            to,
        ];
        for step in 1..FINE {
            let (t, s) = (step as f64 / FINE as f64, 1.0 - step as f64 / FINE as f64);
            let shares = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            curve.push([0, 1].map(|k| (0..4).map(|h| shares[h] * handles[h][k]).sum()));
        }
        // The stretch ends on its control point, to the last digit.
        curve.push(to);
    }
    curve
}

/// How long a run of points is, straight from each to the next.
pub fn length(curve: &[Point]) -> f64 {
    curve.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum()
}

/// The point this far along a run of points, straight from each to the
/// next: its first point at nothing, and its last at its length or more.
pub fn along(curve: &[Point], mut far: f64) -> Point {
    for pair in curve.windows(2) {
        let step = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        if far <= step && step > 0.0 {
            return [0, 1].map(|part| pair[0][part] + (pair[1][part] - pair[0][part]) * far / step);
        }
        far -= step;
    }
    curve.last().copied().unwrap_or_default()
}

/// How far a point is from a path of points, and whether the point of the
/// path nearest it is an end that the point is beyond: past the line
/// across the path there.
pub fn off(path: &[Point], p: Point) -> (f64, bool) {
    let mut nearest = (f64::INFINITY, false);
    for (at, pair) in path.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let (step, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let long = step[0] * step[0] + step[1] * step[1];
        let along = (to[0] * step[0] + to[1] * step[1]) / long.max(1e-12);
        let on = along.clamp(0.0, 1.0);
        let far = (to[0] - on * step[0]).hypot(to[1] - on * step[1]);
        if far < nearest.0 {
            let beyond = (at == 0 && along < 0.0) || (at == path.len() - 2 && along > 1.0);
            nearest = (far, beyond);
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the curve turns at each of its points but its ends, in
    /// degrees.
    fn turns(curve: &[Point]) -> Vec<f64> {
        let heading = |pair: &[Point]| (pair[1][1] - pair[0][1]).atan2(pair[1][0] - pair[0][0]);
        let headings: Vec<f64> = curve.windows(2).map(heading).collect();
        let turn = |pair: &[f64]| {
            let turn = (pair[1] - pair[0]).abs();
            turn.min(std::f64::consts::TAU - turn).to_degrees()
        };
        headings.windows(2).map(turn).collect()
    }

    /// The curve goes through every point in turn, and a closed one comes
    /// back to its first. Points in a straight line give a straight line.
    #[test]
    fn it_goes_through_its_points() {
        let points = [[0.0, 0.0], [10.0, 6.0], [30.0, -4.0], [31.0, 20.0]];
        let open = spline(&points, false);
        assert_eq!(open.len(), 3 * FINE + 1);
        for (place, point) in points.iter().enumerate() {
            assert_eq!(open[place * FINE], *point);
        }
        let closed = spline(&points, true);
        assert_eq!(
            (closed.len(), closed[0], closed[4 * FINE]),
            (4 * FINE + 1, points[0], points[0])
        );
        let line = spline(&[[0.0, 0.0], [5.0, 5.0], [20.0, 20.0]], false);
        assert!(line.iter().all(|point| (point[0] - point[1]).abs() < 1e-9));
        // No step of it is far longer than its neighbours: no loop or cusp.
        let steps: Vec<f64> = open.windows(2).map(length).collect();
        assert!(steps.windows(2).all(|pair| pair[1] < 3.0 * pair[0] + 0.1), "{steps:?}");
    }

    /// The curve has no corner at a control point: it turns no more
    /// there than just before or just after, open or closed.
    #[test]
    fn it_has_no_corner_at_a_control_point() {
        let points = [[0.0, 0.0], [10.0, 30.0], [45.0, 28.0], [50.0, -10.0], [20.0, -25.0]];
        for closed in [false, true] {
            let turns = turns(&spline(&points, closed));
            for joint in (FINE..turns.len()).step_by(FINE) {
                let (at, beside) = (turns[joint - 1], turns[joint - 2].max(turns[joint]));
                assert!(at < 2.0 * beside + 1.0, "closed {closed}: {at:.1}");
            }
        }
    }

    #[test]
    fn a_place_along_it_is_found_by_its_length() {
        let run = [[0.0, 0.0], [3.0, 4.0], [3.0, 10.0]];
        assert_eq!(length(&run), 11.0);
        assert_eq!(
            (along(&run, 0.0), along(&run, 5.0), along(&run, 8.0)),
            ([0.0, 0.0], [3.0, 4.0], [3.0, 7.0])
        );
        assert_eq!(along(&run, 99.0), [3.0, 10.0]);
    }
}
