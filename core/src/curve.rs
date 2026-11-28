//! Smooth curves by control points.

/// A point of a plane.
pub type Point = [f64; 2];

/// A control point: where it is, and how far the curve is let off going
/// through it, from 0 (through it) to 1 (only drawn towards it).
pub type Knot = [f64; 3];

/// How many points of the curve are taken between two of its control
/// points. The curve between two of those is taken as straight.
pub const FINE: usize = 24;

/// The points of a smooth curve by `knots` in turn: [`FINE`] to each
/// stretch from one knot to the next, and its first. `closed`, it comes
/// back from the last knot to the first, and its first point is given
/// again at its end. Knots in the same place as the one before them are
/// passed over.
///
/// The curve is a chain of cubic Bézier curves, one to a stretch, which
/// meet without a corner. Each knot gives the chain three things: the
/// joint where two of the curves meet, the way the chain heads there, and
/// how far each curve's handle is from the joint along that way. A knot
/// that is not let off (0) gives those of a centripetal Catmull-Rom
/// spline: the joint is on the knot, and the neighbours steer it each
/// counted as far off as the square root of its distance, so the curve
/// has no loop and no cusp however unevenly the knots are spaced.
/// https://en.wikipedia.org/wiki/Centripetal_Catmull%E2%80%93Rom_spline
/// A knot let off all the way (1) gives those of a uniform cubic B-spline,
/// whose joint is a sixth of the way to each neighbour: the bend there is
/// rounded off inside the knot, which is a Bézier handle and no longer a
/// point of the curve.
/// https://en.wikipedia.org/wiki/B-spline#Cubic_B-Splines
/// Between, each of the three is that far from the one to the other. Both
/// handles at a joint lie along the one way, whatever the knot is let
/// off, so the chain has no corner anywhere.
///
/// An open curve has no knot before its first or after its last: each is
/// steered as if the curve carried straight on, by the image of its
/// neighbour in it, and the curve begins and ends on it.
pub fn spline(knots: &[Knot], closed: bool) -> Vec<Point> {
    let same = |a: &Knot, b: &Knot| a[..2] == b[..2];
    let mut knots: Vec<Knot> = knots.to_vec();
    knots.dedup_by(|a, b| same(a, b));
    if closed && knots.len() > 1 && same(&knots[0], &knots[knots.len() - 1]) {
        knots.pop();
    }
    let count = knots.len() as isize;
    if count < 2 {
        return knots.iter().map(|knot| [knot[0], knot[1]]).collect();
    }
    // The knot at a place that may be off either end.
    let at = |place: isize| -> Knot {
        let image = |end: isize, next: isize| {
            let (end, next) = (knots[end as usize], knots[next as usize]);
            [2.0 * end[0] - next[0], 2.0 * end[1] - next[1], 0.0]
        };
        match (closed, place) {
            (true, _) => knots[place.rem_euclid(count) as usize],
            (false, -1) => image(0, 1),
            (false, place) if place >= count => image(count - 1, count - 2),
            (false, place) => knots[place as usize],
        }
    };
    // What a knot gives the chain: its joint, the way the chain heads
    // there, and how far the handles before and after it are along that.
    let joint = |place: isize| -> (Point, Point, f64, f64) {
        let (a, b, c) = (at(place - 1), at(place), at(place + 1));
        let off = b[2].clamp(0.0, 1.0);
        let apart = |p: Knot, q: Knot| (p[0] - q[0]).hypot(p[1] - q[1]).sqrt().max(1e-6);
        let (before, after) = (apart(a, b), apart(b, c));
        let on = [0, 1].map(|k| b[k] + off * (a[k] - 2.0 * b[k] + c[k]) / 6.0);
        let way = [0, 1].map(|k| {
            let through = (before * before * (c[k] - b[k]) + after * after * (b[k] - a[k]))
                / (before * after * (before + after));
            through + off * ((c[k] - a[k]) / 2.0 - through)
        });
        (on, way, before + off * (1.0 - before), after + off * (1.0 - after))
    };
    let stretches = if closed { count } else { count - 1 };
    let mut curve = vec![joint(0).0];
    for stretch in 0..stretches {
        let ((from, leaving, _, after), (to, arriving, before, _)) =
            (joint(stretch), joint(stretch + 1));
        let handles = [
            from,
            [0, 1].map(|k| from[k] + leaving[k] * after / 3.0),
            [0, 1].map(|k| to[k] - arriving[k] * before / 3.0),
            to,
        ];
        for step in 1..FINE {
            let (t, s) = (step as f64 / FINE as f64, 1.0 - step as f64 / FINE as f64);
            // https://en.wikipedia.org/wiki/B%C3%A9zier_curve#Cubic_B%C3%A9zier_curves
            let shares = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            curve.push([0, 1].map(|k| (0..4).map(|h| shares[h] * handles[h][k]).sum()));
        }
        // The stretch ends on its joint, to the last digit.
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

    /// Knots at these points, all let off the same.
    fn knots(points: &[Point], off: f64) -> Vec<Knot> {
        points.iter().map(|point| [point[0], point[1], off]).collect()
    }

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
        let open = spline(&knots(&points, 0.0), false);
        assert_eq!(open.len(), 3 * FINE + 1);
        for (place, point) in points.iter().enumerate() {
            assert_eq!(open[place * FINE], *point);
        }
        let closed = spline(&knots(&points, 0.0), true);
        assert_eq!(
            (closed.len(), closed[0], closed[4 * FINE]),
            (4 * FINE + 1, points[0], points[0])
        );
        let line = spline(&knots(&[[0.0, 0.0], [5.0, 5.0], [20.0, 20.0]], 0.0), false);
        assert!(line.iter().all(|point| (point[0] - point[1]).abs() < 1e-9));
        // No step of it is far longer than its neighbours: no loop or cusp.
        let steps: Vec<f64> = open.windows(2).map(length).collect();
        assert!(steps.windows(2).all(|pair| pair[1] < 3.0 * pair[0] + 0.1), "{steps:?}");
    }

    /// Let off all the way, the curve is the cubic B-spline of its knots:
    /// its joints are a sixth of the way from each knot to each neighbour,
    /// it still begins and ends on its end knots, and it is inside every
    /// bend. Half let off, it is between.
    #[test]
    fn let_off_it_is_drawn_towards_its_knots() {
        let points = [[0.0, 0.0], [20.0, 30.0], [40.0, -30.0], [60.0, 0.0]];
        let [exact, half, pulled] = [0.0, 0.5, 1.0].map(|off| spline(&knots(&points, off), false));
        assert_eq!((pulled[0], pulled[3 * FINE]), (points[0], points[3]));
        assert_eq!(pulled[FINE], [20.0, (0.0 + 4.0 * 30.0 - 30.0) / 6.0]);
        // A B-spline's handles are a third and two thirds of the way from
        // a knot to the next, so its middle is known.
        let middle = pulled[FINE + FINE / 2];
        assert!((middle[0] - 30.0).abs() < 1e-9 && middle[1].abs() < 1e-9, "{middle:?}");
        let highest = |curve: &[Point]| curve.iter().map(|point| point[1]).fold(f64::MIN, f64::max);
        assert!(highest(&exact) >= 30.0 && highest(&pulled) < 18.0, "{}", highest(&pulled));
        assert!(highest(&half) < highest(&exact) && highest(&half) > highest(&pulled));
        assert!(length(&pulled) < length(&half) && length(&half) < length(&exact));
    }

    /// One knot let off rounds its own bend and leaves the curve on the
    /// other knots. However the knots are let off, the chain has no
    /// corner where two of its curves meet: it turns no more there than
    /// just before or just after.
    #[test]
    fn each_knot_is_let_off_on_its_own() {
        let points = [[0.0, 0.0], [10.0, 30.0], [45.0, 28.0], [50.0, -10.0], [20.0, -25.0]];
        let mut mixed = knots(&points, 0.0);
        mixed[2][2] = 1.0;
        let curve = spline(&mixed, false);
        for place in [0, 1, 3, 4] {
            assert_eq!(curve[place * FINE], points[place]);
        }
        assert_ne!(curve[2 * FINE], points[2]);
        for offs in [[0.0, 0.3, 1.0, 0.6, 0.0], [1.0, 0.0, 1.0, 0.0, 1.0], [0.5; 5]] {
            let knots: Vec<Knot> =
                points.iter().zip(offs).map(|(point, off)| [point[0], point[1], off]).collect();
            for closed in [false, true] {
                let turns = turns(&spline(&knots, closed));
                for joint in (FINE..turns.len()).step_by(FINE) {
                    let (at, beside) = (turns[joint - 1], turns[joint - 2].max(turns[joint]));
                    assert!(at < 2.0 * beside + 1.0, "{offs:?} closed {closed}: {at:.1}");
                }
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
