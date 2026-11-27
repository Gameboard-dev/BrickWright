//! The spline: a flat band along a smooth curve through control points,
//! lying on the ground. A winding wall, a path, and the outline of a pond
//! are splines. It is stood upright by turning it, as any form is.

use super::{form, Form, Handle, Kind};
use crate::curve::{self, Point};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

/// The most control points a spline has.
pub const MOST: usize = 8;

/// The place of the first control point's x in the table.
const FIRST: usize = 5;

// The control points are set by their dots: the panel does not list them.
const AT: Kind = Kind::Unseen { min: -(LONGEST as i64), max: LONGEST as i64 };

form! {
    /// A band along a smooth curve through control points.
    Spline, "spline", cut flat 2 {
        /// The band's width in the curve's plane, half of it either side
        /// of the curve.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// The band's depth across the plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 4,
        /// How many control points the curve goes through.
        points: Kind::Whole { min: 2, max: MOST as i64 } => 4,
        /// Whether the curve comes back from its last point to its first.
        closed: Kind::Flag => 0,
        /// Whether what a closed curve goes round is filled in.
        filled: Kind::Flag => 0; if |form| form.closed != 0,
        /// Where each control point is from the form's own middle, along
        /// x and along y. Those past the last in use are where it is.
        x_1: AT => -30,
        y_1: AT => -8,
        x_2: AT => -10,
        y_2: AT => 8,
        x_3: AT => 10,
        y_3: AT => -8,
        x_4: AT => 30,
        y_4: AT => 8,
        x_5: AT => 30,
        y_5: AT => 8,
        x_6: AT => 30,
        y_6: AT => 8,
        x_7: AT => 30,
        y_7: AT => 8,
        x_8: AT => 30,
        y_8: AT => 8,
    }
}

impl Spline {
    /// Every control point there is room for, in turn.
    fn all(&self) -> [[i64; 2]; MOST] {
        std::array::from_fn(|point| [0, 1].map(|part| self.get(FIRST + 2 * point + part)))
    }

    /// The control points in use, in turn.
    fn through(&self) -> Vec<Point> {
        self.all()[..self.points as usize].iter().map(|point| point.map(|v| v as f64)).collect()
    }

    /// The curve the band follows.
    fn curve(&self) -> Vec<Point> {
        curve::through(&self.through(), self.closed != 0)
    }

    /// Holds the settings to what can be built, and keeps the control
    /// points in step with how many there are to be.
    ///
    /// A closed curve goes through three points at least. The points past
    /// the last in use are kept where the last is, which is how a change
    /// in their number is told. If one of them is elsewhere, there were
    /// more points before: the curve they made is kept, and the points
    /// now in use are put along it at even distances. If two points in
    /// use are in one place, a point has been added, or dragged onto its
    /// neighbour: it is put half way along the longest stretch of the
    /// curve between two points instead, so that adding a point leaves
    /// the others where they are and the curve nearly as it was.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.closed != 0 {
            self.points = self.points.max(3);
        }
        let (count, all, closed) = (self.points as usize, self.all(), self.closed != 0);
        let real = |point: &[i64; 2]| point.map(|v| v as f64);
        let whole = |point: Point| point.map(|v| v.round() as i64);
        let mut points: Vec<[i64; 2]> = all[..count].to_vec();
        if let Some(extra) = (count..MOST).rev().find(|at| all[*at] != all[count - 1]) {
            let before: Vec<Point> = all[..=extra].iter().map(real).collect();
            let curve = curve::through(&before, closed);
            // A closed curve's last point is not its first again.
            let parts = if closed { count } else { count - 1 };
            let step = curve::length(&curve) / parts as f64;
            points = (0..count).map(|at| whole(curve::along(&curve, at as f64 * step))).collect();
        }
        for _ in 0..count {
            // A closed curve's last point is before its first.
            let before = |at: usize| (at + points.len() - 1) % points.len();
            let from = if closed { 0 } else { 1 };
            let Some(twin) = (from..points.len()).find(|at| points[*at] == points[before(*at)])
            else {
                break;
            };
            points.remove(twin);
            let kept: Vec<Point> = points.iter().map(real).collect();
            // The stretch of the curve after each point, and the longest.
            let curve = curve::through(&kept, closed);
            if curve.len() < 2 {
                // All in one place: one more, a thickness along x.
                points.push([points[0][0] + self.thickness.max(2), points[0][1]]);
                continue;
            }
            let stretch = |at: usize| &curve[at * curve::FINE..=(at + 1) * curve::FINE];
            let stretches = (curve.len() - 1) / curve::FINE;
            let longest = (0..stretches)
                .max_by(|a, b| curve::length(stretch(*a)).total_cmp(&curve::length(stretch(*b))))
                .expect("a curve has a stretch");
            let middle = curve::along(stretch(longest), curve::length(stretch(longest)) / 2.0);
            points.insert((longest + 1).min(points.len()), whole(middle));
        }
        for at in 0..MOST {
            let point = points[at.min(count - 1)];
            (0..2).for_each(|part| self.set(FIRST + 2 * at + part, point[part]));
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Spline> {
        None
    }

    /// A dot over each control point, which moves it along x and along y,
    /// and one on its top for the depth. The points' dots stand on the
    /// band's top, where they can be seen and taken hold of: at the
    /// height of the curve they would be inside the band.
    pub fn handles(&self) -> Vec<Handle> {
        let (low, high) = Form::Spline(*self).bounds();
        let point = |at: usize| {
            let [x, y] = self.all()[at];
            Handle {
                anchored: false,
                inset: high[0] as i64 - x,
                aside: Some((1, false, 2 * (y - low[1] as i64))),
                also: Some((FIRST + 2 * at + 1, 1, true)),
                stands: Some((2, true)),
                ..Handle::new(FIRST + 2 * at, 0, true)
            }
        };
        let depth = Handle { even: &[(1, 2)], ..Handle::new(1, 2, true) };
        (0..self.points as usize).map(point).chain([depth]).collect()
    }

    /// Its solid: its slab, less the blocks cut out of it.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let region = Region::Along {
            path: self.curve(),
            half: self.thickness as f64 / 2.0,
            filled: self.closed != 0 && self.filled != 0,
        };
        let slab = Slab { region, axis: 2, from: 0, to: self.depth as i32, colour };
        crate::solid::cut(Solid::of(vec![slab]), &self.blocks())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::build;
    use crate::Brick;

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// A spline through these points.
    fn made(points: &[[i64; 2]]) -> Spline {
        let mut made = Spline { points: points.len() as i64, ..Spline::default() };
        for at in 0..MOST {
            let point = points[at.min(points.len() - 1)];
            (0..2).for_each(|part| made.set(FIRST + 2 * at + part, point[part]));
        }
        made
    }

    /// The band has the volume of its curve's length by its thickness and
    /// its depth, and a straight one is a box exactly.
    #[test]
    fn the_band_is_as_thick_and_as_deep_as_asked_all_along() {
        let straight = Spline { thickness: 6, depth: 5, ..made(&[[-20, 0], [20, 0]]) };
        let bricks = build(&straight.solid([0; 4]));
        assert_eq!(volume(&bricks), 40.0 * 6.0 * 5.0);
        assert_eq!(Form::Spline(straight).bounds(), ([-20, -3, 0], [20, 3, 5]));
        for thickness in [3, 4, 9] {
            let bent = Spline { thickness, depth: 2, ..Spline::default() };
            let truly = curve::length(&bent.curve()) * thickness as f64 * 2.0;
            let share = volume(&build(&bent.solid([0; 4]))) / truly;
            assert!((0.95..1.05).contains(&share), "{thickness} thick: {share:.3}");
        }
    }

    /// Closed, it is a loop with a hole in it; filled, it has none, and
    /// its volume is that of what the curve goes round and half the band.
    #[test]
    fn a_closed_one_is_a_loop_and_a_filled_one_has_no_hole() {
        let corners = [[-20, -20], [20, -20], [20, 20], [-20, 20]];
        let ring = Spline { closed: 1, ..made(&corners) };
        let disc = Spline { filled: 1, ..ring };
        let holds = |spline: Spline, p: [i32; 3]| {
            build(&spline.solid([0; 4]))
                .iter()
                .any(|b| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]))
        };
        assert!(!holds(ring, [0, 0, 0]) && holds(disc, [0, 0, 0]));
        assert!(holds(ring, [20, 20, 0]) && holds(ring, [-20, 19, 0]));
        // It is its own mirror image, since its points are.
        let bricks = build(&ring.solid([0; 4]));
        let key = |b: &Brick| (b.min, b.ext, b.shape);
        let mut turned: Vec<Brick> = bricks.iter().map(|b| b.across(0, 0)).collect();
        let mut same = bricks.clone();
        turned.sort_by_key(key);
        same.sort_by_key(key);
        assert_eq!(turned, same);
    }

    /// With a point more, the points there were stay where they are and
    /// the new one is on the curve between two of them. With a point
    /// fewer, the ends stay and the curve is nearly what it was. A closed
    /// one has three points at least.
    #[test]
    fn points_are_added_and_taken_away_along_the_curve() {
        let mut spline = Spline::default();
        spline.settle();
        let (before, was) = (spline.through(), spline.curve());
        spline.points = 5;
        spline.settle();
        let after = spline.through();
        assert_eq!(after.len(), 5);
        assert!(before.iter().all(|point| after.contains(point)), "{after:?}");
        let off = |point: &Point, curve: &[Point]| {
            curve
                .iter()
                .map(|on| (on[0] - point[0]).hypot(on[1] - point[1]))
                .fold(f64::MAX, f64::min)
        };
        assert!(after.iter().all(|point| off(point, &was) < 1.0), "{after:?}");
        spline.points = 3;
        spline.settle();
        let fewer = spline.through();
        assert_eq!((fewer[0], fewer[2]), (after[0], after[4]));
        assert!(off(&fewer[1], &was) < 2.0, "{fewer:?}");
        // The points past the last are where it is.
        assert!(spline.all()[3..].iter().all(|point| *point == spline.all()[2]));
        let mut two = Spline { closed: 1, ..made(&[[0, 0], [20, 0]]) };
        two.settle();
        assert_eq!(two.points, 3);
        assert_eq!(two.through().len(), 3);
        // Two points in one place are parted.
        let mut one = made(&[[5, 5], [5, 5]]);
        one.settle();
        assert_ne!(one.through()[0], one.through()[1]);
    }

    /// Each point has a dot over it, on the band's top, which moves it
    /// both ways.
    #[test]
    fn each_point_has_a_dot_over_it() {
        let spline = Spline::default();
        let dots = spline.handles();
        assert_eq!(dots.len(), 5);
        let (low, high) = Form::Spline(spline).bounds();
        for (at, dot) in dots[..4].iter().enumerate() {
            let [x, y] = spline.all()[at];
            let Some((1, false, halves)) = dot.aside else { panic!("a dot has its y") };
            assert_eq!((high[0] as i64 - dot.inset, low[1] as i64 + halves / 2), (x, y));
            assert_eq!(
                (dot.setting, dot.also),
                (FIRST + 2 * at, Some((FIRST + 2 * at + 1, 1, true)))
            );
            assert_eq!(dot.stands, Some((2, true)));
        }
    }
}
