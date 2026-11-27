//! The spline: a flat band along a smooth curve through control points,
//! lying on the ground. A winding wall, a path, and the outline of a pond
//! are splines. It is stood upright by turning it, as any form is.

use super::{form, Form, Handle, Kind};
use crate::curve::{self, Point};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

/// The most control points a spline has.
pub const MOST: usize = 64;

/// The longest a stretch of the curve between two control points is left
/// when a drag ends: a longer one is given points along it.
const LONGEST_STRETCH: f64 = 24.0;

/// The place of the first control point's x in the table.
const FIRST: usize = 6;

// The control points are set by their dots: the panel does not list them,
// nor how many there are.
const AT: Kind = Kind::Unseen { min: -(LONGEST as i64), max: LONGEST as i64 };

form! {
    /// A band along a smooth curve through control points.
    Spline, "spline", cut flat 2 {
        /// The band's width in the curve's plane, half of it either side
        /// of the curve.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 8,
        /// The band's depth across the plane. It starts as wide and as
        /// shallow as a footpath.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 1,
        /// Whether the curve comes back from its last point to its first.
        closed: Kind::Flag => 0,
        /// Whether what a closed curve goes round is filled in.
        filled: Kind::Flag => 0; if |form| form.closed != 0,
        /// How far the curve is let off going through its points, in
        /// hundredths: at 0 it goes through every one, and at 100 it is
        /// one smooth sweep that the points only draw towards them.
        smoothing: Kind::Whole { min: 0, max: 100 } => 0,
        /// How many control points the curve goes through.
        points: Kind::Unseen { min: 2, max: MOST as i64 } => 4,
        /// Where each control point is from the form's own middle, along
        /// x and along y. Those past the last in use are where it is.
        x_1: AT => -20,
        y_1: AT => 0,
        x_2: AT => -8,
        y_2: AT => 12,
        x_3: AT => 8,
        y_3: AT => 4,
        x_4: AT => 20,
        y_4: AT => 16,
        x_5: AT => 20,
        y_5: AT => 16,
        x_6: AT => 20,
        y_6: AT => 16,
        x_7: AT => 20,
        y_7: AT => 16,
        x_8: AT => 20,
        y_8: AT => 16,
        x_9: AT => 20,
        y_9: AT => 16,
        x_10: AT => 20,
        y_10: AT => 16,
        x_11: AT => 20,
        y_11: AT => 16,
        x_12: AT => 20,
        y_12: AT => 16,
        x_13: AT => 20,
        y_13: AT => 16,
        x_14: AT => 20,
        y_14: AT => 16,
        x_15: AT => 20,
        y_15: AT => 16,
        x_16: AT => 20,
        y_16: AT => 16,
        x_17: AT => 20,
        y_17: AT => 16,
        x_18: AT => 20,
        y_18: AT => 16,
        x_19: AT => 20,
        y_19: AT => 16,
        x_20: AT => 20,
        y_20: AT => 16,
        x_21: AT => 20,
        y_21: AT => 16,
        x_22: AT => 20,
        y_22: AT => 16,
        x_23: AT => 20,
        y_23: AT => 16,
        x_24: AT => 20,
        y_24: AT => 16,
        x_25: AT => 20,
        y_25: AT => 16,
        x_26: AT => 20,
        y_26: AT => 16,
        x_27: AT => 20,
        y_27: AT => 16,
        x_28: AT => 20,
        y_28: AT => 16,
        x_29: AT => 20,
        y_29: AT => 16,
        x_30: AT => 20,
        y_30: AT => 16,
        x_31: AT => 20,
        y_31: AT => 16,
        x_32: AT => 20,
        y_32: AT => 16,
        x_33: AT => 20,
        y_33: AT => 16,
        x_34: AT => 20,
        y_34: AT => 16,
        x_35: AT => 20,
        y_35: AT => 16,
        x_36: AT => 20,
        y_36: AT => 16,
        x_37: AT => 20,
        y_37: AT => 16,
        x_38: AT => 20,
        y_38: AT => 16,
        x_39: AT => 20,
        y_39: AT => 16,
        x_40: AT => 20,
        y_40: AT => 16,
        x_41: AT => 20,
        y_41: AT => 16,
        x_42: AT => 20,
        y_42: AT => 16,
        x_43: AT => 20,
        y_43: AT => 16,
        x_44: AT => 20,
        y_44: AT => 16,
        x_45: AT => 20,
        y_45: AT => 16,
        x_46: AT => 20,
        y_46: AT => 16,
        x_47: AT => 20,
        y_47: AT => 16,
        x_48: AT => 20,
        y_48: AT => 16,
        x_49: AT => 20,
        y_49: AT => 16,
        x_50: AT => 20,
        y_50: AT => 16,
        x_51: AT => 20,
        y_51: AT => 16,
        x_52: AT => 20,
        y_52: AT => 16,
        x_53: AT => 20,
        y_53: AT => 16,
        x_54: AT => 20,
        y_54: AT => 16,
        x_55: AT => 20,
        y_55: AT => 16,
        x_56: AT => 20,
        y_56: AT => 16,
        x_57: AT => 20,
        y_57: AT => 16,
        x_58: AT => 20,
        y_58: AT => 16,
        x_59: AT => 20,
        y_59: AT => 16,
        x_60: AT => 20,
        y_60: AT => 16,
        x_61: AT => 20,
        y_61: AT => 16,
        x_62: AT => 20,
        y_62: AT => 16,
        x_63: AT => 20,
        y_63: AT => 16,
        x_64: AT => 20,
        y_64: AT => 16,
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
    ///
    /// With no smoothing it is the smooth curve through the control
    /// points in turn. With all of it, it is the Bézier curve the points
    /// are the handles of: it begins and ends on the first and the last,
    /// and is drawn towards the others without passing through them, so
    /// it does not wind as the points do. Between the two, each point of
    /// the curve is that far along the straight line from its place on
    /// the one to its place on the other, as a curved arch is between
    /// its curves. A closed curve's handles are its points and its first
    /// again.
    fn curve(&self) -> Vec<Point> {
        let (mut through, closed) = (self.through(), self.closed != 0);
        let exact = curve::through(&through, closed);
        if self.smoothing == 0 {
            return exact;
        }
        through.extend(closed.then_some(through[0]));
        let (pulled, share) = (curve::bezier(&through, exact.len()), self.smoothing as f64 / 100.0);
        let between =
            |(on, off): (&Point, &Point)| [0, 1].map(|p| on[p] + (off[p] - on[p]) * share);
        exact.iter().zip(&pulled).map(between).collect()
    }

    /// Holds the settings to what can be built, and keeps the control
    /// points in step with how many there are to be.
    ///
    /// A closed curve goes through three points at least. The points past
    /// the last in use are kept where the last is, so with a point more
    /// there are two in one place. Wherever two points in use are in one
    /// place, whether one was added or dragged onto its neighbour, one of
    /// them is put half way along the longest stretch of the curve
    /// between two points instead: adding a point leaves the others where
    /// they are and the curve nearly as it was. With fewer points, the
    /// last are let go.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.closed != 0 {
            self.points = self.points.max(3);
        }
        let (count, all, closed) = (self.points as usize, self.all(), self.closed != 0);
        let real = |point: &[i64; 2]| point.map(|v| v as f64);
        let whole = |point: Point| point.map(|v| v.round() as i64);
        let mut points: Vec<[i64; 2]> = all[..count].to_vec();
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

    /// The spline as it is left when a drag of one of its dots ends: each
    /// stretch of the curve between two control points that is longer
    /// than [`LONGEST_STRETCH`] is given points on the curve itself,
    /// evenly along it, so that none is longer. A spline pulled out long
    /// then has dots all the way along it to bend it by. The closing
    /// stretch of a closed one counts too. No more are added than there
    /// is room for, the longest stretches first.
    ///
    /// Not where the curve is smoothed. It is done when the drag ends and not as it goes, so that dots do
    /// not appear under the pointer. A point added on the curve moves it
    /// a little, since each stretch bends by the points either side.
    pub fn spaced(&self) -> Spline {
        // A smoothed curve passes through none of its points, and one
        // more anywhere would change the whole of it.
        if self.smoothing != 0 {
            return *self;
        }
        let (through, closed) = (self.through(), self.closed != 0);
        let curve = curve::through(&through, closed);
        let stretches = (curve.len().max(1) - 1) / curve::FINE;
        // A point passed over as a twin of its neighbour would put the
        // stretches out of step with the points.
        if stretches != through.len() - !closed as usize {
            return *self;
        }
        let stretch = |at: usize| &curve[at * curve::FINE..=(at + 1) * curve::FINE];
        let short = |at: usize| {
            ((curve::length(stretch(at)) / LONGEST_STRETCH).ceil() as usize).saturating_sub(1)
        };
        let mut wanted: Vec<(usize, usize)> = (0..stretches).map(|at| (at, short(at))).collect();
        wanted.sort_by_key(|(at, more)| (std::cmp::Reverse(*more), *at));
        let mut room = MOST - through.len();
        for (_, more) in &mut wanted {
            *more = (*more).min(room);
            room -= *more;
        }
        wanted.sort_by_key(|(at, _)| *at);
        let mut points: Vec<[i64; 2]> = Vec::new();
        for (at, more) in wanted {
            points.push(self.all()[at]);
            let long = curve::length(stretch(at));
            let added =
                (1..=more).map(|k| curve::along(stretch(at), long * k as f64 / (more + 1) as f64));
            points.extend(added.map(|point| point.map(|v| v.round() as i64)));
        }
        if !closed {
            points.push(self.all()[through.len() - 1]);
        }
        let mut spaced = Spline { points: points.len() as i64, ..*self };
        for at in 0..MOST {
            let point = points[at.min(points.len() - 1)];
            (0..2).for_each(|part| spaced.set(FIRST + 2 * at + part, point[part]));
        }
        spaced
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Spline> {
        None
    }

    /// A dot over each control point, which moves it along x and along y.
    /// The dots stand on the band's top, where they can be seen and taken
    /// hold of: at the height of the curve they would be inside the band.
    /// The depth has no dot: among the points' dots it would be taken for
    /// one of them, so it is set in the panel.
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
        (0..self.points as usize).map(point).collect()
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
        assert!(points.len() <= MOST);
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
            assert!((0.9..1.1).contains(&share), "{thickness} thick: {share:.3}");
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
    /// the new one is on the curve between two of them. With fewer, the
    /// last are let go. Moving the last point moves nothing else. A
    /// closed one has three points at least.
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
        assert_eq!(spline.through(), after[..3]);
        let mut moved = spline;
        moved.set(FIRST + 4, 77);
        moved.settle();
        assert_eq!(
            (moved.through()[..2].to_vec(), moved.through()[2][0]),
            (after[..2].to_vec(), 77.0)
        );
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

    /// A spline that doubles back close beside itself is still built of
    /// large bricks: the slot between its two legs is too narrow for the
    /// long wedges each side of it wants, and its outline is then filled
    /// with less done to it, not left as single cells.
    #[test]
    fn a_hairpin_is_not_left_as_single_cells() {
        let out = [[-60, 0], [-40, 20], [-20, 0], [10, -10], [40, -20], [70, -30], [100, -40]];
        let back = [[71, -27], [41, -17], [11, -7], [-10, 20], [10, 40], [40, 45], [70, 40]];
        let points: Vec<[i64; 2]> = out.into_iter().chain(back).collect();
        let bricks = build(&made(&points).solid([0; 4]));
        assert!(bricks.len() < 400, "{} bricks", bricks.len());
    }

    /// Smoothed all the way, the curve begins and ends on its first and
    /// last points and passes inside the others: it is shorter, and it
    /// does not reach the points it bends towards. Half way, it is
    /// between. A smoothed spline is given no points when a drag ends.
    #[test]
    fn smoothing_lets_the_curve_off_its_points() {
        let zigzag = made(&[[0, 0], [20, 30], [40, -30], [60, 0]]);
        let smooth = |smoothing| Spline { smoothing, ..zigzag }.curve();
        let (exact, half, pulled) = (smooth(0), smooth(50), smooth(100));
        for curve in [&half, &pulled] {
            assert_eq!((curve[0], curve[curve.len() - 1]), ([0.0, 0.0], [60.0, 0.0]));
        }
        let highest = |curve: &[Point]| curve.iter().map(|point| point[1]).fold(f64::MIN, f64::max);
        assert!(highest(&exact) >= 30.0 && highest(&pulled) < 12.0, "{}", highest(&pulled));
        assert!(highest(&half) < highest(&exact) && highest(&half) > highest(&pulled));
        assert!(curve::length(&pulled) < curve::length(&half));
        assert!(curve::length(&half) < curve::length(&exact));
        let long = Spline { smoothing: 40, ..made(&[[0, 0], [100, 0], [100, 30]]) };
        assert_eq!(long.spaced(), long);
    }

    /// When a drag ends, a stretch longer than the longest allowed is given
    /// points along it, on the curve, and the points there were stay. A
    /// spline with no long stretch is left as it is, and no more points
    /// are added than there is room for.
    #[test]
    fn a_long_stretch_is_given_points_when_a_drag_ends() {
        let short = Spline::default();
        assert_eq!(short.spaced(), short);
        let long = made(&[[0, 0], [100, 0], [100, 30]]);
        let spaced = long.spaced();
        // 100 long: four more, 20 apart. 30 long: one more.
        let through: Vec<[i64; 2]> = spaced.all()[..spaced.points as usize].to_vec();
        assert_eq!(spaced.points, 8, "{through:?}");
        assert_eq!((through[0], through[5], through[7]), ([0, 0], [100, 0], [100, 30]));
        let (was, now) = (long.curve(), spaced.through());
        let off = |point: &Point| {
            was.iter().map(|on| (on[0] - point[0]).hypot(on[1] - point[1])).fold(f64::MAX, f64::min)
        };
        assert!(now.iter().all(|point| off(point) < 2.5), "{now:?}");
        // Done again, it adds nothing.
        assert_eq!(spaced.spaced(), spaced);
        let ring = Spline { closed: 1, ..made(&[[0, 0], [60, 0], [60, 60], [0, 60]]) };
        assert!(ring.spaced().points > 8, "the closing stretch has points too");
        let far = made(&[[0, 0], [8000, 0]]);
        assert_eq!(far.spaced().points, MOST as i64);
    }

    /// Each point has a dot over it, on the band's top, which moves it
    /// both ways.
    #[test]
    fn each_point_has_a_dot_over_it() {
        let spline = Spline::default();
        let dots = spline.handles();
        assert_eq!(dots.len(), 4, "one for each point, and none for the depth");
        let (low, high) = Form::Spline(spline).bounds();
        for (at, dot) in dots.iter().enumerate() {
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
