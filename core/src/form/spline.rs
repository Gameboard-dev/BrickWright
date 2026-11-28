//! The spline: a flat band along a smooth curve drawn towards control
//! points, lying on the ground. A winding wall, a path, and the outline of
//! a pond are splines. It is stood upright by turning it, as any form is.

use super::profile::{self, band, PROFILES};
use super::{form, Form, Handle, Kind};
use crate::curve::{self, Point};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::Solid;

/// The most control points a spline has.
pub const MOST: usize = 64;

/// How much one notch of the wheel changes a control point's pull.
const NOTCH: i64 = 5;

/// The pull a control point starts with, of 100: a weight of 1.
const EVEN: i64 = 50;

/// How many times a control point's weight is doubled, or halved, from
/// the middle of its pull to either end of it.
const DOUBLINGS: f64 = 4.0;

/// The place of the first control point's x in the table, and how many
/// settings each point has: its x, its y and its pull.
const FIRST: usize = 6;
const EACH: usize = 3;

// The control points are set by their dots: the panel does not list them.
const AT: Kind = Kind::Unseen { min: -(LONGEST as i64), max: LONGEST as i64 };
const PULL: Kind = Kind::Unseen { min: 0, max: 100 };

form! {
    /// A band along a smooth curve drawn towards control points.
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
        /// The section across the band.
        profile: Kind::Choice(PROFILES) => profile::NONE,
        /// How many control points the curve has. It is as many as it is
        /// set to: none is added or moved but by setting this. It starts
        /// with six, which draw it round two bends, as a river meanders.
        points: Kind::Whole { min: 2, max: MOST as i64 } => 6,
        /// Where each control point is from the form's own middle, along
        /// x and along y, and its pull: how hard it draws the curve
        /// towards itself, from 0 to 100 (see [`Spline::weight`]). Those
        /// past the last in use are where it is.
        x_1: AT => -24,
        y_1: AT => 48,
        pull_1: PULL => EVEN,
        x_2: AT => 12,
        y_2: AT => 48,
        pull_2: PULL => EVEN,
        x_3: AT => 22,
        y_3: AT => 10,
        pull_3: PULL => EVEN,
        x_4: AT => -22,
        y_4: AT => -6,
        pull_4: PULL => EVEN,
        x_5: AT => -12,
        y_5: AT => -44,
        pull_5: PULL => EVEN,
        x_6: AT => 24,
        y_6: AT => -44,
        pull_6: PULL => EVEN,
        x_7: AT => 24,
        y_7: AT => -44,
        pull_7: PULL => EVEN,
        x_8: AT => 24,
        y_8: AT => -44,
        pull_8: PULL => EVEN,
        x_9: AT => 24,
        y_9: AT => -44,
        pull_9: PULL => EVEN,
        x_10: AT => 24,
        y_10: AT => -44,
        pull_10: PULL => EVEN,
        x_11: AT => 24,
        y_11: AT => -44,
        pull_11: PULL => EVEN,
        x_12: AT => 24,
        y_12: AT => -44,
        pull_12: PULL => EVEN,
        x_13: AT => 24,
        y_13: AT => -44,
        pull_13: PULL => EVEN,
        x_14: AT => 24,
        y_14: AT => -44,
        pull_14: PULL => EVEN,
        x_15: AT => 24,
        y_15: AT => -44,
        pull_15: PULL => EVEN,
        x_16: AT => 24,
        y_16: AT => -44,
        pull_16: PULL => EVEN,
        x_17: AT => 24,
        y_17: AT => -44,
        pull_17: PULL => EVEN,
        x_18: AT => 24,
        y_18: AT => -44,
        pull_18: PULL => EVEN,
        x_19: AT => 24,
        y_19: AT => -44,
        pull_19: PULL => EVEN,
        x_20: AT => 24,
        y_20: AT => -44,
        pull_20: PULL => EVEN,
        x_21: AT => 24,
        y_21: AT => -44,
        pull_21: PULL => EVEN,
        x_22: AT => 24,
        y_22: AT => -44,
        pull_22: PULL => EVEN,
        x_23: AT => 24,
        y_23: AT => -44,
        pull_23: PULL => EVEN,
        x_24: AT => 24,
        y_24: AT => -44,
        pull_24: PULL => EVEN,
        x_25: AT => 24,
        y_25: AT => -44,
        pull_25: PULL => EVEN,
        x_26: AT => 24,
        y_26: AT => -44,
        pull_26: PULL => EVEN,
        x_27: AT => 24,
        y_27: AT => -44,
        pull_27: PULL => EVEN,
        x_28: AT => 24,
        y_28: AT => -44,
        pull_28: PULL => EVEN,
        x_29: AT => 24,
        y_29: AT => -44,
        pull_29: PULL => EVEN,
        x_30: AT => 24,
        y_30: AT => -44,
        pull_30: PULL => EVEN,
        x_31: AT => 24,
        y_31: AT => -44,
        pull_31: PULL => EVEN,
        x_32: AT => 24,
        y_32: AT => -44,
        pull_32: PULL => EVEN,
        x_33: AT => 24,
        y_33: AT => -44,
        pull_33: PULL => EVEN,
        x_34: AT => 24,
        y_34: AT => -44,
        pull_34: PULL => EVEN,
        x_35: AT => 24,
        y_35: AT => -44,
        pull_35: PULL => EVEN,
        x_36: AT => 24,
        y_36: AT => -44,
        pull_36: PULL => EVEN,
        x_37: AT => 24,
        y_37: AT => -44,
        pull_37: PULL => EVEN,
        x_38: AT => 24,
        y_38: AT => -44,
        pull_38: PULL => EVEN,
        x_39: AT => 24,
        y_39: AT => -44,
        pull_39: PULL => EVEN,
        x_40: AT => 24,
        y_40: AT => -44,
        pull_40: PULL => EVEN,
        x_41: AT => 24,
        y_41: AT => -44,
        pull_41: PULL => EVEN,
        x_42: AT => 24,
        y_42: AT => -44,
        pull_42: PULL => EVEN,
        x_43: AT => 24,
        y_43: AT => -44,
        pull_43: PULL => EVEN,
        x_44: AT => 24,
        y_44: AT => -44,
        pull_44: PULL => EVEN,
        x_45: AT => 24,
        y_45: AT => -44,
        pull_45: PULL => EVEN,
        x_46: AT => 24,
        y_46: AT => -44,
        pull_46: PULL => EVEN,
        x_47: AT => 24,
        y_47: AT => -44,
        pull_47: PULL => EVEN,
        x_48: AT => 24,
        y_48: AT => -44,
        pull_48: PULL => EVEN,
        x_49: AT => 24,
        y_49: AT => -44,
        pull_49: PULL => EVEN,
        x_50: AT => 24,
        y_50: AT => -44,
        pull_50: PULL => EVEN,
        x_51: AT => 24,
        y_51: AT => -44,
        pull_51: PULL => EVEN,
        x_52: AT => 24,
        y_52: AT => -44,
        pull_52: PULL => EVEN,
        x_53: AT => 24,
        y_53: AT => -44,
        pull_53: PULL => EVEN,
        x_54: AT => 24,
        y_54: AT => -44,
        pull_54: PULL => EVEN,
        x_55: AT => 24,
        y_55: AT => -44,
        pull_55: PULL => EVEN,
        x_56: AT => 24,
        y_56: AT => -44,
        pull_56: PULL => EVEN,
        x_57: AT => 24,
        y_57: AT => -44,
        pull_57: PULL => EVEN,
        x_58: AT => 24,
        y_58: AT => -44,
        pull_58: PULL => EVEN,
        x_59: AT => 24,
        y_59: AT => -44,
        pull_59: PULL => EVEN,
        x_60: AT => 24,
        y_60: AT => -44,
        pull_60: PULL => EVEN,
        x_61: AT => 24,
        y_61: AT => -44,
        pull_61: PULL => EVEN,
        x_62: AT => 24,
        y_62: AT => -44,
        pull_62: PULL => EVEN,
        x_63: AT => 24,
        y_63: AT => -44,
        pull_63: PULL => EVEN,
        x_64: AT => 24,
        y_64: AT => -44,
        pull_64: PULL => EVEN,
    }
}

impl Spline {
    /// Every control point there is room for, in turn: its x, its y and
    /// its pull.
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

    /// The weight a pull gives its control point: 1 at the middle, and
    /// doubled for each [`DOUBLINGS`]th of the way from there to all of
    /// it, or halved towards none. A weight above 1 draws the curve close
    /// to the point, into a sharp bend; below 1, the point's neighbours
    /// have more say, and the bend is wide and gentle.
    fn weight(pull: i64) -> f64 {
        2.0_f64.powf((pull - EVEN) as f64 / EVEN as f64 * DOUBLINGS)
    }

    /// The curve the band follows, drawn towards the control points in
    /// use: see [`curve::drawn`].
    fn curve(&self) -> Vec<Point> {
        let towards: Vec<[f64; 3]> = self.all()[..self.points as usize]
            .iter()
            .map(|point| [point[0] as f64, point[1] as f64, Spline::weight(point[2])])
            .collect();
        curve::drawn(&towards, self.closed != 0)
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
    /// is put half way along the longest line from one control point to
    /// the next instead, with an even pull: adding a point leaves the
    /// others where they are. With fewer points, the last are let go.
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
            if points.len() < 2 {
                // All in one place: one more, a thickness along x.
                points.push([points[0][0] + self.thickness.max(2), points[0][1], EVEN]);
                continue;
            }
            // The line from each point to the next, and the longest.
            let legs = points.len() - !closed as usize;
            let ends = |leg: usize| (points[leg], points[(leg + 1) % points.len()]);
            let long = |leg: &usize| {
                let (from, to) = ends(*leg);
                (to[0] - from[0]).pow(2) + (to[1] - from[1]).pow(2)
            };
            let longest = (0..legs).max_by_key(long).expect("two points have a line between");
            let (from, to) = ends(longest);
            let middle = [(from[0] + to[0]).div_euclid(2), (from[1] + to[1]).div_euclid(2), EVEN];
            points.insert(longest + 1, middle);
        }
        *self = self.with(&points);
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Spline> {
        None
    }

    /// A dot at each control point, which moves it along x and along y,
    /// and whose pull the wheel changes while the point is the one
    /// chosen. The dots stand at the height of the band's top, where they
    /// can be seen: the curve is drawn towards them and does not pass
    /// through them, but for the two ends of an open one.
    ///
    /// Two more dots, of another colour, set sizes of the whole band: one
    /// above the middle of its box for its depth, and one at the middle
    /// of the box's far side for its thickness, which grows half as much
    /// either side of the curve.
    pub fn handles(&self) -> Vec<Handle> {
        let (low, high) = Form::Spline(*self).bounds();
        let closed = self.closed != 0;
        let point = |at: usize| {
            let [x, y, _] = self.all()[at];
            let first = FIRST + EACH * at;
            // A line to the point before it, round a closed curve too.
            let before = match at {
                0 => closed.then_some(FIRST + EACH * (self.points as usize - 1)),
                at => Some(FIRST + EACH * (at - 1)),
            };
            Handle {
                wheel: Some((first + 2, NOTCH)),
                tied: before,
                ..Handle::over(first, [x, y], low, high)
            }
        };
        let depth = Handle { sizing: true, ..Handle::new(1, 2, true) };
        let thickness =
            Handle { sizing: true, gain: 2, anchored: false, ..Handle::new(0, 1, true) };
        (0..self.points as usize).map(point).chain([depth, thickness]).collect()
    }

    /// Its solid: its band (see [`band`]), less the blocks cut out of it.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let band =
            band(self.profile, self.thickness, self.depth, colour, |width| self.region(width));
        crate::solid::cut(band, &self.blocks())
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

    /// A spline drawn towards these points, each with an even pull.
    fn made(points: &[[i64; 2]]) -> Spline {
        let points: Vec<[i64; EACH]> = points.iter().map(|[x, y]| [*x, *y, EVEN]).collect();
        Spline::default().with(&points)
    }

    /// Where its control points are.
    fn towards(spline: &Spline) -> Vec<[i64; 2]> {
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
        let band = Spline {
            thickness: 12,
            depth: 12,
            profile: profile::BANDS,
            ..made(&[[-30, 0], [30, 0]])
        };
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

    /// Closed, it is a loop with a hole in it; filled, it has none. It is
    /// its own mirror image, since its points are.
    #[test]
    fn a_closed_one_is_a_loop_and_a_filled_one_has_no_hole() {
        let corners = [[-30, -30], [30, -30], [30, 30], [-30, 30]];
        let ring = Spline { closed: 1, ..made(&corners) };
        let disc = Spline { filled: 1, ..ring };
        let holds = |spline: Spline, p: [i32; 3]| {
            build(&spline.solid([0; 4]))
                .iter()
                .any(|b| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]))
        };
        assert!(!holds(ring, [0, 0, 0]) && holds(disc, [0, 0, 0]));
        // The curve touches the middle of each line between two points.
        assert!(holds(ring, [29, 0, 0]) && holds(ring, [0, -30, 0]));
        let bricks = build(&ring.solid([0; 4]));
        let key = |b: &Brick| (b.min, b.ext, b.shape);
        let mut turned: Vec<Brick> = bricks.iter().map(|b| b.across(0, 0)).collect();
        let mut same = bricks.clone();
        turned.sort_by_key(key);
        same.sort_by_key(key);
        assert_eq!(turned, same);
    }

    /// A closed curve is drawn towards every one of its points, the last
    /// as much as the others: pulled far out, the last point takes the
    /// curve a good part of the way with it. With its pull turned right
    /// down, the curve passes it by: its neighbours' weights are so much
    /// more than its own that the curve hardly leaves them.
    #[test]
    fn a_closed_curve_is_drawn_towards_its_last_point_too() {
        let ring = [[0, 0], [40, 0], [40, 40], [0, 40], [-120, 20]];
        let closed = Spline { closed: 1, ..made(&ring) };
        let reach = |spline: Spline| spline.curve().iter().map(|at| at[0]).fold(f64::MAX, f64::min);
        assert!(reach(closed) < -75.0, "towards the last point: {}", reach(closed));
        let mut passed = closed;
        passed.set(FIRST + EACH * 4 + 2, 0);
        assert!(reach(passed) > -30.0, "with no pull: {}", reach(passed));
    }

    /// The curve begins and ends on the ends of an open spline and is
    /// drawn towards the points between, inside the bend at each. A
    /// point's pull draws the curve nearer it, and the rest of the curve
    /// keeps its ends.
    #[test]
    fn a_points_pull_draws_the_curve_towards_it() {
        let points = [[0, 0], [20, 30], [40, -30], [60, 0]];
        let even = made(&points);
        let curve = even.curve();
        assert_eq!((curve[0], curve[curve.len() - 1]), ([0.0, 0.0], [60.0, 0.0]));
        let by_default = off(points[1], &curve);
        assert!(by_default > 3.0, "it does not go through the point: {by_default}");
        let far = |pull: i64| {
            let mut spline = even;
            spline.set(FIRST + EACH + 2, pull);
            let curve = spline.curve();
            assert_eq!((curve[0], curve[curve.len() - 1]), ([0.0, 0.0], [60.0, 0.0]));
            off(points[1], &curve)
        };
        assert!(far(100) < 2.0 && far(100) < far(75) && far(75) < by_default, "{}", far(100));
        assert!(far(0) > far(25) && far(25) > by_default, "{} {}", far(0), far(25));
        assert_eq!(Spline::weight(EVEN), 1.0);
    }

    /// With a point more, the points there were stay where they are and
    /// the new one is half way along the longest line between two. With
    /// fewer, the last are let go. Moving the last point moves nothing
    /// else. A closed one has three points at least. Nothing else adds a
    /// point or moves one.
    #[test]
    fn points_are_added_and_taken_away_only_by_their_number() {
        let mut spline = made(&[[0, 0], [10, 0], [50, 0], [60, 10]]);
        spline.settle();
        let before = towards(&spline);
        spline.points = 5;
        spline.settle();
        let after = towards(&spline);
        assert_eq!(after, [[0, 0], [10, 0], [30, 0], [50, 0], [60, 10]]);
        assert_eq!(spline.all()[2][2], EVEN);
        spline.points = 3;
        spline.settle();
        assert_eq!(towards(&spline), after[..3]);
        let mut moved = spline;
        moved.set(FIRST + EACH * 2, 77);
        moved.settle();
        assert_eq!(
            (towards(&moved)[..2].to_vec(), towards(&moved)[2][0]),
            (after[..2].to_vec(), 77)
        );
        // The points past the last are where it is.
        assert!(spline.all()[3..].iter().all(|point| *point == spline.all()[2]));
        let mut two = Spline { closed: 1, ..made(&[[0, 0], [20, 0]]) };
        two.settle();
        assert_eq!((two.points, towards(&two).len()), (3, 3));
        // Two points in one place are parted.
        let mut one = made(&[[5, 5], [5, 5]]);
        one.settle();
        assert_ne!(towards(&one)[0], towards(&one)[1]);
        // Pulled out long, it has the points it had.
        let mut long = made(&before);
        long.set(FIRST + EACH * 3, 900);
        long.settle();
        assert_eq!(long.points, 4);
    }

    /// A spline that comes back close beside itself cannot be built with
    /// a smooth outline, and says so: the setting that brought it there
    /// is passed over. The same curve with its legs well apart can.
    #[test]
    fn a_narrow_slot_between_two_legs_is_not_built() {
        let apart = |gap: i64| {
            made(&[[-60, -20], [60, 20], [72, 26 + gap / 2], [60, 20 + gap], [-60, gap - 20]])
        };
        assert!(!apart(10).builds(), "slanting legs with a slot a microbrick or two wide");
        assert!(apart(40).builds() && Spline::default().builds());
    }

    /// Each point has a dot at it, at the height of the band's top, which
    /// moves it both ways and whose pull the wheel changes. The depth and
    /// the thickness have a dot each, of the other colour: the depth's
    /// over the middle of the box.
    #[test]
    fn each_point_has_a_dot_and_the_sizes_have_theirs() {
        let spline = Spline::default();
        let dots = spline.handles();
        assert_eq!(dots.len(), 8, "one for each point, and two for the sizes");
        let (low, high) = Form::Spline(spline).bounds();
        for (at, dot) in dots[..6].iter().enumerate() {
            let [x, y, _] = spline.all()[at];
            let Some((1, false, halves)) = dot.aside else { panic!("a dot has its y") };
            assert_eq!((high[0] as i64 - dot.inset, low[1] as i64 + halves / 2), (x, y));
            let first = FIRST + EACH * at;
            assert_eq!(
                (dot.setting, dot.also, dot.wheel),
                (first, Some((first + 1, 1, true)), Some((first + 2, NOTCH)))
            );
            assert_eq!((dot.stands, dot.sizing), (Some((2, true)), false));
        }
        let [depth, thickness] = [dots[6], dots[7]];
        assert_eq!((depth.setting, depth.axis, depth.high, depth.aside), (1, 2, true, None));
        assert_eq!((thickness.setting, thickness.axis, thickness.gain), (0, 1, 2));
        assert!(depth.sizing && thickness.sizing && depth.wheel.is_none());
        // Along a straight band, a thickness two more moves each side one.
        let straight = made(&[[-20, 0], [20, 0]]);
        let thicker = Spline { thickness: straight.thickness + thickness.gain, ..straight };
        let side = |spline: Spline| Form::Spline(spline).bounds().1[1];
        assert_eq!(side(thicker) - side(straight), 1);
    }
}
