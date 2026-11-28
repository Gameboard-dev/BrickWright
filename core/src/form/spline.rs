//! The spline: a flat band along a smooth curve by control points, lying
//! on the ground. A winding wall, a path, and the outline of a pond are
//! splines. It is stood upright by turning it, as any form is.

use super::rounding::{self, layers, STEPPED};
use super::{form, Form, Handle, Kind};
use crate::curve::{self, Knot, Point};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::{Slab, Solid};

/// The most control points a spline has.
pub const MOST: usize = 64;

/// The fewest an open spline is left with when a drag ends: enough to
/// bend it both ways.
const FEWEST: usize = 4;

/// The longest a stretch of the curve between two control points is left
/// when a drag ends.
const LONGEST_STRETCH: f64 = 24.0;

/// How far the curve may be moved by setting its points evenly along it,
/// in microbricks: where it would move farther, as at a tight bend that
/// falls between two points, it is given more points.
const DRIFT: f64 = 1.5;

/// How much one notch of the wheel smooths the point whose dot is held.
const NOTCH: i64 = 10;

/// The place of the first control point's x in the table, and how many
/// settings each point has: its x, its y, and its smoothing.
const FIRST: usize = 6;
const EACH: usize = 3;

// The control points are set by their dots: the panel does not list them,
// nor how many there are.
const AT: Kind = Kind::Unseen { min: -(LONGEST as i64), max: LONGEST as i64 };
const SMOOTH: Kind = Kind::Unseen { min: 0, max: 100 };

form! {
    /// A band along a smooth curve by control points.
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
        /// How the band's section is rounded.
        rounding: Kind::Choice(STEPPED) => rounding::NONE,
        /// How many control points the curve has.
        points: Kind::Unseen { min: 2, max: MOST as i64 } => 4,
        /// Where each control point is from the form's own middle, along
        /// x and along y, and how far the curve is let off going through
        /// it, in hundredths: at 0 the curve goes through the point, and
        /// at 100 the point is a Bézier handle that the curve is only
        /// drawn towards, so its bend is rounded off. Those past the last
        /// in use are where it is.
        x_1: AT => -20,
        y_1: AT => 0,
        smooth_1: SMOOTH => 0,
        x_2: AT => -8,
        y_2: AT => 12,
        smooth_2: SMOOTH => 0,
        x_3: AT => 8,
        y_3: AT => 4,
        smooth_3: SMOOTH => 0,
        x_4: AT => 20,
        y_4: AT => 16,
        smooth_4: SMOOTH => 0,
        x_5: AT => 20,
        y_5: AT => 16,
        smooth_5: SMOOTH => 0,
        x_6: AT => 20,
        y_6: AT => 16,
        smooth_6: SMOOTH => 0,
        x_7: AT => 20,
        y_7: AT => 16,
        smooth_7: SMOOTH => 0,
        x_8: AT => 20,
        y_8: AT => 16,
        smooth_8: SMOOTH => 0,
        x_9: AT => 20,
        y_9: AT => 16,
        smooth_9: SMOOTH => 0,
        x_10: AT => 20,
        y_10: AT => 16,
        smooth_10: SMOOTH => 0,
        x_11: AT => 20,
        y_11: AT => 16,
        smooth_11: SMOOTH => 0,
        x_12: AT => 20,
        y_12: AT => 16,
        smooth_12: SMOOTH => 0,
        x_13: AT => 20,
        y_13: AT => 16,
        smooth_13: SMOOTH => 0,
        x_14: AT => 20,
        y_14: AT => 16,
        smooth_14: SMOOTH => 0,
        x_15: AT => 20,
        y_15: AT => 16,
        smooth_15: SMOOTH => 0,
        x_16: AT => 20,
        y_16: AT => 16,
        smooth_16: SMOOTH => 0,
        x_17: AT => 20,
        y_17: AT => 16,
        smooth_17: SMOOTH => 0,
        x_18: AT => 20,
        y_18: AT => 16,
        smooth_18: SMOOTH => 0,
        x_19: AT => 20,
        y_19: AT => 16,
        smooth_19: SMOOTH => 0,
        x_20: AT => 20,
        y_20: AT => 16,
        smooth_20: SMOOTH => 0,
        x_21: AT => 20,
        y_21: AT => 16,
        smooth_21: SMOOTH => 0,
        x_22: AT => 20,
        y_22: AT => 16,
        smooth_22: SMOOTH => 0,
        x_23: AT => 20,
        y_23: AT => 16,
        smooth_23: SMOOTH => 0,
        x_24: AT => 20,
        y_24: AT => 16,
        smooth_24: SMOOTH => 0,
        x_25: AT => 20,
        y_25: AT => 16,
        smooth_25: SMOOTH => 0,
        x_26: AT => 20,
        y_26: AT => 16,
        smooth_26: SMOOTH => 0,
        x_27: AT => 20,
        y_27: AT => 16,
        smooth_27: SMOOTH => 0,
        x_28: AT => 20,
        y_28: AT => 16,
        smooth_28: SMOOTH => 0,
        x_29: AT => 20,
        y_29: AT => 16,
        smooth_29: SMOOTH => 0,
        x_30: AT => 20,
        y_30: AT => 16,
        smooth_30: SMOOTH => 0,
        x_31: AT => 20,
        y_31: AT => 16,
        smooth_31: SMOOTH => 0,
        x_32: AT => 20,
        y_32: AT => 16,
        smooth_32: SMOOTH => 0,
        x_33: AT => 20,
        y_33: AT => 16,
        smooth_33: SMOOTH => 0,
        x_34: AT => 20,
        y_34: AT => 16,
        smooth_34: SMOOTH => 0,
        x_35: AT => 20,
        y_35: AT => 16,
        smooth_35: SMOOTH => 0,
        x_36: AT => 20,
        y_36: AT => 16,
        smooth_36: SMOOTH => 0,
        x_37: AT => 20,
        y_37: AT => 16,
        smooth_37: SMOOTH => 0,
        x_38: AT => 20,
        y_38: AT => 16,
        smooth_38: SMOOTH => 0,
        x_39: AT => 20,
        y_39: AT => 16,
        smooth_39: SMOOTH => 0,
        x_40: AT => 20,
        y_40: AT => 16,
        smooth_40: SMOOTH => 0,
        x_41: AT => 20,
        y_41: AT => 16,
        smooth_41: SMOOTH => 0,
        x_42: AT => 20,
        y_42: AT => 16,
        smooth_42: SMOOTH => 0,
        x_43: AT => 20,
        y_43: AT => 16,
        smooth_43: SMOOTH => 0,
        x_44: AT => 20,
        y_44: AT => 16,
        smooth_44: SMOOTH => 0,
        x_45: AT => 20,
        y_45: AT => 16,
        smooth_45: SMOOTH => 0,
        x_46: AT => 20,
        y_46: AT => 16,
        smooth_46: SMOOTH => 0,
        x_47: AT => 20,
        y_47: AT => 16,
        smooth_47: SMOOTH => 0,
        x_48: AT => 20,
        y_48: AT => 16,
        smooth_48: SMOOTH => 0,
        x_49: AT => 20,
        y_49: AT => 16,
        smooth_49: SMOOTH => 0,
        x_50: AT => 20,
        y_50: AT => 16,
        smooth_50: SMOOTH => 0,
        x_51: AT => 20,
        y_51: AT => 16,
        smooth_51: SMOOTH => 0,
        x_52: AT => 20,
        y_52: AT => 16,
        smooth_52: SMOOTH => 0,
        x_53: AT => 20,
        y_53: AT => 16,
        smooth_53: SMOOTH => 0,
        x_54: AT => 20,
        y_54: AT => 16,
        smooth_54: SMOOTH => 0,
        x_55: AT => 20,
        y_55: AT => 16,
        smooth_55: SMOOTH => 0,
        x_56: AT => 20,
        y_56: AT => 16,
        smooth_56: SMOOTH => 0,
        x_57: AT => 20,
        y_57: AT => 16,
        smooth_57: SMOOTH => 0,
        x_58: AT => 20,
        y_58: AT => 16,
        smooth_58: SMOOTH => 0,
        x_59: AT => 20,
        y_59: AT => 16,
        smooth_59: SMOOTH => 0,
        x_60: AT => 20,
        y_60: AT => 16,
        smooth_60: SMOOTH => 0,
        x_61: AT => 20,
        y_61: AT => 16,
        smooth_61: SMOOTH => 0,
        x_62: AT => 20,
        y_62: AT => 16,
        smooth_62: SMOOTH => 0,
        x_63: AT => 20,
        y_63: AT => 16,
        smooth_63: SMOOTH => 0,
        x_64: AT => 20,
        y_64: AT => 16,
        smooth_64: SMOOTH => 0,
    }
}

impl Spline {
    /// Every control point there is room for, in turn: its x, its y and
    /// its smoothing.
    fn all(&self) -> [[i64; EACH]; MOST] {
        std::array::from_fn(|point| {
            std::array::from_fn(|part| self.get(FIRST + EACH * point + part))
        })
    }

    /// Sets the control points, the last of them for every place past it.
    fn with(mut self, points: &[[i64; EACH]]) -> Spline {
        self.points = points.len() as i64;
        for at in 0..MOST {
            let point = points[at.min(points.len() - 1)];
            (0..EACH).for_each(|part| self.set(FIRST + EACH * at + part, point[part]));
        }
        self
    }

    /// The control points in use, in turn, as the curve's knots.
    fn knots(&self) -> Vec<Knot> {
        let knot =
            |point: &[i64; EACH]| [point[0] as f64, point[1] as f64, point[2] as f64 / 100.0];
        self.all()[..self.points as usize].iter().map(knot).collect()
    }

    /// The curve the band follows: see [`curve::spline`].
    fn curve(&self) -> Vec<Point> {
        curve::spline(&self.knots(), self.closed != 0)
    }

    /// The band where it is this wide, as a region of the curve's plane.
    fn region(&self, width: i64) -> Region {
        Region::Along {
            path: self.curve(),
            half: width as f64 / 2.0,
            filled: self.closed != 0 && self.filled != 0,
        }
    }

    /// Whether the band can be built with a smooth outline. Where the
    /// curve comes back close beside itself, the slot between its two
    /// legs is too narrow for the long wedges each side of it wants, and
    /// the band could only be built of single cells there.
    pub fn builds(&self) -> bool {
        crate::solid::fits(&self.region(self.thickness))
    }

    /// Holds the settings to what can be built, and keeps the control
    /// points in step with how many there are to be.
    ///
    /// A closed curve has three points at least. The points past the last
    /// in use are kept where the last is, so with a point more there are
    /// two in one place. Wherever two points in use are in one place,
    /// whether one was added or dragged onto its neighbour, one of them
    /// is put half way along the longest stretch of the curve between two
    /// points instead: adding a point leaves the others where they are
    /// and the curve nearly as it was. With fewer points, the last are
    /// let go.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.closed != 0 {
            self.points = self.points.max(3);
        }
        let (count, closed) = (self.points as usize, self.closed != 0);
        let mut points: Vec<[i64; EACH]> = self.all()[..count].to_vec();
        for _ in 0..count {
            // A closed curve's last point is before its first.
            let before = |at: usize| (at + points.len() - 1) % points.len();
            let twin = |at: &usize| points[*at][..2] == points[before(*at)][..2];
            let Some(twin) = (if closed { 0 } else { 1 }..points.len()).find(twin) else {
                break;
            };
            points.remove(twin);
            let curve = Spline::default().with(&points).curve();
            if curve.len() < 2 {
                // All in one place: one more, a thickness along x.
                points.push([points[0][0] + self.thickness.max(2), points[0][1], 0]);
                continue;
            }
            // The stretch of the curve after each point, and the longest.
            let stretch = |at: usize| &curve[at * curve::FINE..=(at + 1) * curve::FINE];
            let longest = (0..(curve.len() - 1) / curve::FINE)
                .max_by(|a, b| curve::length(stretch(*a)).total_cmp(&curve::length(stretch(*b))))
                .expect("a curve has a stretch");
            let [x, y] = curve::along(stretch(longest), curve::length(stretch(longest)) / 2.0)
                .map(|v| v.round() as i64);
            points.insert((longest + 1).min(points.len()), [x, y, 0]);
        }
        *self = self.with(&points);
    }

    /// The spline as it is left when a drag of one of its dots ends: its
    /// control points are set evenly along the whole curve, each on the
    /// curve, and as few as leave no stretch between two longer than
    /// [`LONGEST_STRETCH`] and the curve within [`DRIFT`] of where it
    /// was. A spline pulled out long then has dots all the way along it
    /// to bend it by, a tight bend has dots near enough to keep it, and a
    /// spline drawn in has fewer. An open one keeps its ends.
    ///
    /// The new points are not smoothed: the curve as it was smoothed is
    /// the curve they are set along, so a bend rounded off stays rounded
    /// and its dots are on it. A spline that is not smoothed and comes
    /// out with the points it has is left as it is.
    ///
    /// It is done when the drag ends and not as it goes, so that dots do
    /// not move under the pointer.
    pub fn spaced(&self) -> Spline {
        let (curve, closed) = (self.curve(), self.closed != 0);
        let long = curve::length(&curve);
        let spaced = |stretches: usize| {
            let point = |at: usize| {
                let [x, y] = curve::along(&curve, long * at as f64 / stretches as f64);
                [x.round() as i64, y.round() as i64, 0]
            };
            self.with(&(0..stretches + !closed as usize).map(point).collect::<Vec<_>>())
        };
        // Every fourth point of the curve as it was, its control points'
        // joints among them, is near the curve as it would be.
        let kept = |made: &Spline| {
            let now = made.curve();
            curve.iter().step_by(4).all(|was| curve::off(&now, *was).0 <= DRIFT)
        };
        let (least, most) = (if closed { 3 } else { FEWEST - 1 }, MOST - !closed as usize);
        let fewest = ((long / LONGEST_STRETCH).ceil() as usize).clamp(least, most);
        let made = (fewest..most).map(spaced).find(kept).unwrap_or_else(|| spaced(most));
        let smoothed = self.all().iter().any(|point| point[2] != 0);
        if smoothed || made.points != self.points || !kept(self) {
            made
        } else {
            *self
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Spline> {
        None
    }

    /// A dot over each control point, which moves it along x and along y.
    /// With the dot held, the wheel smooths the point. The dots stand on
    /// the band's top, where they can be seen and taken hold of: at the
    /// height of the curve they would be inside the band. The depth has
    /// no dot: among the points' dots it would be taken for one of them,
    /// so it is set in the panel.
    pub fn handles(&self) -> Vec<Handle> {
        let (low, high) = Form::Spline(*self).bounds();
        let point = |at: usize| {
            let [x, y, _] = self.all()[at];
            let first = FIRST + EACH * at;
            Handle {
                anchored: false,
                inset: high[0] as i64 - x,
                aside: Some((1, false, 2 * (y - low[1] as i64))),
                also: Some((first + 1, 1, true)),
                wheel: Some((first + 2, NOTCH)),
                stands: Some((2, true)),
                ..Handle::new(first, 0, true)
            }
        };
        (0..self.points as usize).map(point).collect()
    }

    /// Its solid: a slab to each layer of its band (see [`layers`]), less
    /// the blocks cut out of it.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let slab =
            |(from, to, width)| Slab { region: self.region(width), axis: 2, from, to, colour };
        let slabs = layers(self.rounding, self.thickness, self.depth).into_iter().map(slab);
        crate::solid::cut(Solid::of(slabs.collect()), &self.blocks())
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
        let points: Vec<[i64; EACH]> = points.iter().map(|[x, y]| [*x, *y, 0]).collect();
        Spline::default().with(&points)
    }

    /// Where its control points are.
    fn through(spline: &Spline) -> Vec<[i64; 2]> {
        spline.all()[..spline.points as usize].iter().map(|point| [point[0], point[1]]).collect()
    }

    /// How far a point is from a curve's nearest point.
    fn off(point: [i64; 2], curve: &[Point]) -> f64 {
        let far = |on: &Point| (on[0] - point[0] as f64).hypot(on[1] - point[1] as f64);
        curve.iter().map(far).fold(f64::MAX, f64::min)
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

    /// In stepped bands, the band is as wide as asked at half its depth
    /// and narrower at its top and its foot, by as much either side.
    #[test]
    fn stepped_bands_narrow_towards_the_top_and_the_foot() {
        let band = Spline { thickness: 12, depth: 12, rounding: 1, ..made(&[[-30, 0], [30, 0]]) };
        let bricks = build(&band.solid([0; 4]));
        let wide = |z: i32| {
            let at = bricks.iter().filter(|b| b.min[2] <= z && z < b.max()[2]);
            let (low, high) = at.fold((i32::MAX, i32::MIN), |(low, high), b| {
                (low.min(b.min[1]), high.max(b.max()[1]))
            });
            (low, high)
        };
        assert_eq!(wide(6), (-6, 6));
        let (top, foot) = (wide(11), wide(0));
        assert!(top == foot && top.0 == -top.1 && top.1 < 5 && top.1 > 0, "{top:?} {foot:?}");
        assert_eq!(Form::Spline(band).bounds(), ([-30, -6, 0], [30, 6, 12]));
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
        let (before, was) = (through(&spline), spline.curve());
        spline.points = 5;
        spline.settle();
        let after = through(&spline);
        assert_eq!(after.len(), 5);
        assert!(before.iter().all(|point| after.contains(point)), "{after:?}");
        assert!(after.iter().all(|point| off(*point, &was) < 1.0), "{after:?}");
        spline.points = 3;
        spline.settle();
        assert_eq!(through(&spline), after[..3]);
        let mut moved = spline;
        moved.set(FIRST + EACH * 2, 77);
        moved.settle();
        assert_eq!(
            (through(&moved)[..2].to_vec(), through(&moved)[2][0]),
            (after[..2].to_vec(), 77)
        );
        // The points past the last are where it is.
        assert!(spline.all()[3..].iter().all(|point| *point == spline.all()[2]));
        let mut two = Spline { closed: 1, ..made(&[[0, 0], [20, 0]]) };
        two.settle();
        assert_eq!((two.points, through(&two).len()), (3, 3));
        // Two points in one place are parted.
        let mut one = made(&[[5, 5], [5, 5]]);
        one.settle();
        assert_ne!(through(&one)[0], through(&one)[1]);
    }

    /// A spline that comes back close beside itself cannot be built with
    /// a smooth outline, and says so: the setting that brought it there
    /// is passed over. The same curve with its legs well apart can.
    #[test]
    fn a_narrow_slot_between_two_legs_is_not_built() {
        let out = [[-60, 0], [-40, 20], [-20, 0], [10, -10], [40, -20], [70, -30], [100, -40]];
        let near = [[71, -27], [41, -17], [11, -7], [-10, 20], [10, 40], [40, 45], [70, 40]];
        let points: Vec<[i64; 2]> = out.into_iter().chain(near).collect();
        assert!(!made(&points).builds());
        assert!(made(&out).builds() && Spline::default().builds());
    }

    /// A point's smoothing rounds off its own bend: the curve no longer
    /// reaches the point, and still goes through the others.
    #[test]
    fn a_smoothed_point_has_its_bend_rounded_off() {
        let points = [[0, 0], [20, 30], [40, -30], [60, 0]];
        let sharp = made(&points);
        let mut round = sharp;
        round.set(FIRST + EACH + 2, 100);
        assert!(off(points[1], &sharp.curve()) < 1e-9 && off(points[1], &round.curve()) > 3.0);
        for kept in [0, 2, 3] {
            assert!(off(points[kept], &round.curve()) < 1e-9);
        }
        assert!(curve::length(&round.curve()) < curve::length(&sharp.curve()));
    }

    /// When a drag ends, the points are set evenly along the whole curve
    /// and on it, as many as leave no stretch too long, with the ends
    /// where they were. A smoothed point is among them: the curve keeps
    /// its rounded bend and nothing is left smoothed. Done again, nothing
    /// moves.
    #[test]
    fn a_drag_leaves_the_points_even_along_the_curve() {
        let short = Spline::default();
        assert_eq!(short.spaced(), short);
        let mut smoothed = made(&[[0, 0], [20, 30], [40, -30], [60, 0]]);
        smoothed.set(FIRST + EACH + 2, 100);
        let ring = Spline { closed: 1, ..made(&[[0, 0], [60, 0], [60, 60], [0, 60]]) };
        for long in [
            made(&[[0, 0], [100, 0], [100, 30]]),
            made(&[[0, 0], [9, 50], [20, 0]]),
            smoothed,
            ring,
        ] {
            let (was, spaced) = (long.curve(), long.spaced());
            let now = through(&spaced);
            // (The curve is known at points up to 4 apart here.)
            assert!(now.iter().all(|point| off(*point, &was) < 2.5), "{now:?}");
            if long.closed == 0 {
                let ends = through(&long);
                assert_eq!((now[0], now[now.len() - 1]), (ends[0], ends[ends.len() - 1]));
            }
            assert!(spaced.all().iter().all(|point| point[2] == 0));
            // Even: every stretch nearly as long as every other, and none
            // too long.
            let curve = spaced.curve();
            let stretches: Vec<f64> = curve
                .chunks(curve::FINE)
                .filter(|part| part.len() == curve::FINE)
                .enumerate()
                .map(|(at, _)| curve::length(&curve[at * curve::FINE..=(at + 1) * curve::FINE]))
                .collect();
            let (least, most) =
                stretches.iter().fold((f64::MAX, 0.0_f64), |(least, most), long| {
                    (least.min(*long), most.max(*long))
                });
            assert!(most - least < 4.0 && most < LONGEST_STRETCH + 2.0, "{stretches:?}");
            // The curve is nearly where it was.
            assert!(curve
                .iter()
                .all(|on| off([on[0].round() as i64, on[1].round() as i64], &was) < 3.0));
            assert_eq!(spaced.spaced(), spaced);
        }
        // A straight one has only as many as its length asks, and a
        // corner has more, to keep it.
        assert_eq!(made(&[[0, 0], [130, 0]]).spaced().points, 7);
        assert!(made(&[[0, 0], [100, 0], [100, 30]]).spaced().points > 7);
        assert_eq!(made(&[[0, 0], [8000, 0]]).spaced().points, MOST as i64);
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
            let [x, y, _] = spline.all()[at];
            let Some((1, false, halves)) = dot.aside else { panic!("a dot has its y") };
            assert_eq!((high[0] as i64 - dot.inset, low[1] as i64 + halves / 2), (x, y));
            let first = FIRST + EACH * at;
            assert_eq!(
                (dot.setting, dot.also, dot.wheel),
                (first, Some((first + 1, 1, true)), Some((first + 2, NOTCH)))
            );
            assert_eq!(dot.stands, Some((2, true)));
        }
    }
}
