//! Smooth curves through points.

/// A point of a plane.
pub type Point = [f64; 2];

/// How many points of the curve are taken between two of the points it
/// goes through. The curve between two of those is taken as straight.
pub const FINE: usize = 24;

/// The points of a smooth curve through `through` in turn, the first and
/// the last of them included. `closed`, it comes back from the last to the
/// first, and its first point is given again at its end. Points that are
/// the same as the one before them are passed over.
///
/// It is a centripetal Catmull-Rom spline: between two points it is a
/// cubic that is steered by the point before and the point after, each
/// counted as far off as the square root of its distance. Counted so, the
/// curve has no loop and no cusp however unevenly the points are spaced,
/// which the plain rule (every point one step off) does not promise.
/// https://en.wikipedia.org/wiki/Centripetal_Catmull%E2%80%93Rom_spline
///
/// An open curve has no point before its first or after its last: each is
/// steered as if the curve carried straight on, by the image of its
/// neighbour in it.
pub fn through(through: &[Point], closed: bool) -> Vec<Point> {
    let mut points: Vec<Point> = through.to_vec();
    points.dedup();
    if closed && points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    let count = points.len();
    if count < 2 {
        return points;
    }
    // The point at a place that may be off either end.
    let at = |place: isize| -> Point {
        let last = count as isize - 1;
        match (closed, place) {
            (true, _) => points[place.rem_euclid(count as isize) as usize],
            (false, -1) => [0, 1].map(|part| 2.0 * points[0][part] - points[1][part]),
            (false, place) if place > last => {
                let (end, before) = (points[count - 1], points[count - 2]);
                [0, 1].map(|part| 2.0 * end[part] - before[part])
            }
            (false, place) => points[place as usize],
        }
    };
    let spans = if closed { count } else { count - 1 };
    let mut curve = vec![points[0]];
    for span in 0..spans as isize {
        let p = [at(span - 1), at(span), at(span + 1), at(span + 2)];
        // Each point's place along the curve's own measure.
        let apart = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]).sqrt().max(1e-6);
        let t1 = apart(p[0], p[1]);
        let t2 = t1 + apart(p[1], p[2]);
        let t3 = t2 + apart(p[2], p[3]);
        // A point part way from one to another, by their places.
        let mix = |a: Point, b: Point, from: f64, to: f64, t: f64| -> Point {
            [0, 1].map(|part| (a[part] * (to - t) + b[part] * (t - from)) / (to - from))
        };
        for step in 1..=FINE {
            let t = t1 + (t2 - t1) * step as f64 / FINE as f64;
            let a = [
                mix(p[0], p[1], 0.0, t1, t),
                mix(p[1], p[2], t1, t2, t),
                mix(p[2], p[3], t2, t3, t),
            ];
            let b = [mix(a[0], a[1], 0.0, t2, t), mix(a[1], a[2], t1, t3, t)];
            curve.push(mix(b[0], b[1], t1, t2, t));
        }
        // The span ends on its point, to the last digit.
        *curve.last_mut().expect("it has points") = p[2];
    }
    curve
}

/// `count` points of the Bézier curve that `pulled` are the handles of, its
/// first and its last among them: a curve that begins at the first handle
/// and ends at the last, and between is drawn towards the others in turn
/// without passing through them. However the handles zigzag, it is one
/// smooth sweep.
///
/// Each point is found by de Casteljau's rule: a point part way along
/// every line from a handle to the next, then the same with those points,
/// until one is left. It is exact at every degree, where adding up the
/// terms of the curve's polynomial is not for many handles.
/// https://en.wikipedia.org/wiki/De_Casteljau%27s_algorithm
pub fn bezier(pulled: &[Point], count: usize) -> Vec<Point> {
    let at = |t: f64| {
        let mut points = pulled.to_vec();
        for level in (1..points.len()).rev() {
            for i in 0..level {
                points[i] =
                    [0, 1].map(|part| points[i][part] * (1.0 - t) + points[i + 1][part] * t);
            }
        }
        points.first().copied().unwrap_or_default()
    };
    (0..count).map(|step| at(step as f64 / (count.max(2) - 1) as f64)).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The curve goes through every point in turn, and a closed one comes
    /// back to its first. Points in a straight line give a straight line.
    #[test]
    fn it_goes_through_its_points() {
        let points = [[0.0, 0.0], [10.0, 6.0], [30.0, -4.0], [31.0, 20.0]];
        let open = through(&points, false);
        assert_eq!(open.len(), 3 * FINE + 1);
        for (place, point) in points.iter().enumerate() {
            assert_eq!(open[place * FINE], *point);
        }
        let closed = through(&points, true);
        assert_eq!(
            (closed.len(), closed[0], closed[4 * FINE]),
            (4 * FINE + 1, points[0], points[0])
        );
        let line = through(&[[0.0, 0.0], [5.0, 5.0], [20.0, 20.0]], false);
        assert!(line.iter().all(|point| (point[0] - point[1]).abs() < 1e-9));
        // No step of it is far longer than its neighbours: no loop or cusp.
        let steps: Vec<f64> = open.windows(2).map(length).collect();
        assert!(steps.windows(2).all(|pair| pair[1] < 3.0 * pair[0] + 0.1), "{steps:?}");
    }

    /// A Bézier curve begins and ends on its first and last handles, is
    /// drawn towards the others without reaching them, and with two
    /// handles is the straight line between them.
    #[test]
    fn a_bezier_curve_is_pulled_towards_its_handles() {
        let curve = bezier(&[[0.0, 0.0], [10.0, 20.0], [20.0, 0.0]], 5);
        assert_eq!((curve[0], curve[4]), ([0.0, 0.0], [20.0, 0.0]));
        // Half way, a curve of three handles is half way to the middle one.
        assert_eq!(curve[2], [10.0, 10.0]);
        assert_eq!(bezier(&[[0.0, 0.0], [8.0, 4.0]], 3), [[0.0, 0.0], [4.0, 2.0], [8.0, 4.0]]);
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
