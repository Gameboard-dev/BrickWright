//! Smooth curves by control points.

/// A point of a plane.
pub type Point = [f64; 2];

/// How many points of the curve are taken between two of its control
/// points. The curve between two of those is taken as straight.
pub const FINE: usize = 24;

/// The points of a smooth curve drawn towards `towards` in turn, each a
/// place and a weight: [`FINE`] to each piece of it, and its first.
/// `closed`, it comes back round, and its first point is given again at
/// its end. Control points in the same place as the one before them are
/// passed over.
///
/// The curve is a rational quadratic B-spline, the curve of a NURBS of
/// degree 2 with its knots evenly apart.
/// https://en.wikipedia.org/wiki/Non-uniform_rational_B-spline
/// Read plainly: join the control points in turn by straight lines. The
/// curve touches the middle of each line, heading along it, and between
/// two such middles it bends inside the control point they share, never
/// reaching it. So it has no corner, it stays within the outline of its
/// control points, and moving a point changes only the two pieces by it.
/// An open curve begins on its first control point and ends on its last.
///
/// Each piece is a conic: a quadratic Bezier curve from one middle to the
/// next, with the control point between as its handle, worked in
/// weighted places and then divided by the weight. A point's weight says
/// how hard it draws the curve towards itself: at 1 the piece is a
/// parabola, above 1 it comes nearer the point, and far above, to a
/// sharp bend at it; below 1 it lies flatter, nearer the straight line
/// between the two middles. With the weight that is the cosine of half
/// the angle the two lines turn through, the piece is an arc of a circle.
/// https://en.wikipedia.org/wiki/B%C3%A9zier_curve#Rational_B%C3%A9zier_curves
pub fn drawn(towards: &[[f64; 3]], closed: bool) -> Vec<Point> {
    let mut points: Vec<[f64; 3]> = towards.to_vec();
    points.dedup_by(|a, b| a[..2] == b[..2]);
    if closed && points.len() > 1 && points[0][..2] == points[points.len() - 1][..2] {
        points.pop();
    }
    let count = points.len();
    let closed = closed && count > 2;
    // A place with its weight: the place times the weight, and the weight.
    let weighted = |at: usize| {
        let [x, y, weight] = points[at % count];
        let weight = weight.max(1e-6);
        [x * weight, y * weight, weight]
    };
    let middle = |a: usize, b: usize| {
        let (a, b) = (weighted(a), weighted(b));
        [0, 1, 2].map(|part| (a[part] + b[part]) / 2.0)
    };
    // Each piece: where it begins, its handle, and where it ends.
    let pieces: Vec<[[f64; 3]; 3]> = match (count, closed) {
        (0 | 1, _) => return points.iter().map(|point| [point[0], point[1]]).collect(),
        (2, _) => vec![[weighted(0), middle(0, 1), weighted(1)]],
        (_, true) => (0..count)
            .map(|at| [middle(at + count - 1, at), weighted(at), middle(at, at + 1)])
            .collect(),
        (_, false) => (1..count - 1)
            .map(|at| {
                let from = if at == 1 { weighted(0) } else { middle(at - 1, at) };
                let to = if at == count - 2 { weighted(at + 1) } else { middle(at, at + 1) };
                [from, weighted(at), to]
            })
            .collect(),
    };
    let place = |weighted: [f64; 3]| [weighted[0] / weighted[2], weighted[1] / weighted[2]];
    let mut curve = vec![place(pieces[0][0])];
    for [from, handle, to] in pieces {
        for step in 1..FINE {
            let (t, s) = (step as f64 / FINE as f64, 1.0 - step as f64 / FINE as f64);
            let shares = [s * s, 2.0 * s * t, t * t];
            curve.push(place([0, 1, 2].map(|part| {
                shares[0] * from[part] + shares[1] * handle[part] + shares[2] * to[part]
            })));
        }
        // The piece ends where it is to, to the last digit.
        curve.push(place(to));
    }
    curve
}

/// The points of a Bezier path through `anchors` in turn, each an anchor
/// and its two handles, the one the curve arrives by and the one it
/// leaves by: [`FINE`] to each stretch from one anchor to the next, and
/// its first. `closed`, it comes back from the last anchor to the first.
///
/// Each stretch is a cubic Bezier curve: it leaves its first anchor
/// heading for that anchor's leaving handle and arrives at its second
/// from that anchor's arriving handle, and the farther off a handle is,
/// the longer the curve holds that heading. A handle on its anchor gives
/// none, and the curve heads straight for the next thing.
/// https://en.wikipedia.org/wiki/B%C3%A9zier_curve#Cubic_B%C3%A9zier_curves
pub fn path(anchors: &[[Point; 3]], closed: bool) -> Vec<Point> {
    let count = anchors.len();
    if count < 2 {
        return anchors.iter().map(|anchor| anchor[0]).collect();
    }
    let mut curve = vec![anchors[0][0]];
    for stretch in 0..count - !closed as usize {
        let (from, to) = (anchors[stretch], anchors[(stretch + 1) % count]);
        let handles = [from[0], from[2], to[1], to[0]];
        for step in 1..FINE {
            let (t, s) = (step as f64 / FINE as f64, 1.0 - step as f64 / FINE as f64);
            let shares = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            curve.push([0, 1].map(|k| (0..4).map(|h| shares[h] * handles[h][k]).sum()));
        }
        // The stretch ends on its anchor, to the last digit.
        curve.push(to[0]);
    }
    // A stretch between two anchors in one place, with no handles, is
    // one point and not many: every point of a path is asked about for
    // every cell near it.
    curve.dedup();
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

    /// Control points with an even weight.
    fn even(points: &[Point]) -> Vec<[f64; 3]> {
        points.iter().map(|point| [point[0], point[1], 1.0]).collect()
    }

    /// An open curve begins and ends on its end points and touches the
    /// middle of each line between two control points that are not ends.
    /// A closed one touches the middle of every line and comes back to
    /// where it began. It never leaves the outline of its points.
    #[test]
    fn it_is_drawn_towards_its_points() {
        let points = [[0.0, 0.0], [10.0, 20.0], [30.0, 20.0], [40.0, -10.0], [60.0, 0.0]];
        let open = drawn(&even(&points), false);
        assert_eq!(open.len(), 3 * FINE + 1);
        assert_eq!((open[0], open[3 * FINE]), (points[0], points[4]));
        assert_eq!((open[FINE], open[2 * FINE]), ([20.0, 20.0], [35.0, 5.0]));
        assert!(open.iter().all(|at| (-10.0..=20.0).contains(&at[1])), "within its points");
        let closed = drawn(&even(&points), true);
        assert_eq!(closed.len(), 5 * FINE + 1);
        assert_eq!((closed[0], closed[5 * FINE]), ([30.0, 0.0], [30.0, 0.0]));
        assert_eq!(closed[FINE], [5.0, 10.0]);
        // Two points are a straight line, and points in a line give one.
        let line = drawn(&even(&[[0.0, 0.0], [5.0, 5.0], [20.0, 20.0]]), false);
        assert!(line.iter().all(|point| (point[0] - point[1]).abs() < 1e-9));
        assert_eq!(drawn(&even(&points[..2]), false).len(), FINE + 1);
    }

    /// It has no corner where two pieces meet: there it heads along the
    /// line between the two control points, as both pieces do.
    #[test]
    fn it_has_no_corner_where_two_pieces_meet() {
        let points = [[0.0, 0.0], [10.0, 30.0], [45.0, 28.0], [50.0, -10.0], [20.0, -25.0]];
        let mut weights = even(&points);
        (weights[1][2], weights[3][2]) = (6.0, 0.2);
        for closed in [false, true] {
            let curve = drawn(&weights, closed);
            for joint in (FINE..curve.len() - 1).step_by(FINE) {
                let heading = |a: Point, b: Point| (b[1] - a[1]).atan2(b[0] - a[0]);
                let turn = heading(curve[joint], curve[joint + 1])
                    - heading(curve[joint - 1], curve[joint]);
                let turn = turn.rem_euclid(std::f64::consts::TAU);
                let turn = turn.min(std::f64::consts::TAU - turn).to_degrees();
                assert!(turn < 25.0, "closed {closed}: {turn:.1} degrees at {joint}");
            }
        }
    }

    /// A weight above 1 draws the curve nearer its point, and one below
    /// lets it lie flatter. With the cosine of half the turn for its
    /// weight, the piece is an arc of a circle.
    #[test]
    fn a_weight_draws_the_curve_towards_its_point() {
        let corner = [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let nearest = |weight: f64| {
            let towards = [[10.0, 0.0, 1.0], [10.0, 10.0, weight], [0.0, 10.0, 1.0]];
            let curve = drawn(&towards, false);
            curve.iter().map(|at| (at[0] - 10.0).hypot(at[1] - 10.0)).fold(f64::MAX, f64::min)
        };
        assert!(nearest(16.0) < 0.5 && nearest(4.0) < nearest(1.0) && nearest(1.0) < nearest(0.2));
        let arc = [corner[0], corner[1], corner[2]].map(|at| [at[0], at[1], 1.0]);
        let quarter = std::f64::consts::FRAC_PI_4.cos();
        let arc = drawn(&[arc[0], [10.0, 10.0, quarter], arc[2]], false);
        assert!(arc.iter().all(|at| (at[0].hypot(at[1]) - 10.0).abs() < 1e-9), "a quarter circle");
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
