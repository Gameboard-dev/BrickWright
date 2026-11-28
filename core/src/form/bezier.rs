//! The Bezier path: a flat band along a curve through anchor points, each
//! with two handles that say how the curve arrives at it and leaves it.
//! It is the path of a drawing program. It lies on the ground, and is
//! stood upright by turning it, as any form is.
//!
//! It differs from the spline in what its dots are. A spline's curve is
//! drawn towards its control points and is smooth of itself. A path goes
//! through its anchors, and how it bends is set by hand at each: its
//! handles can make a corner there, or a curve as tight or as wide as
//! wanted.

use super::profile::{self, band, STEPPED};
use super::{form, Form, Handle, Kind};
use crate::curve::{self, Point};
use crate::merge::LONGEST;
use crate::region::Region;
use crate::solid::Solid;

/// The most anchors a path has.
pub const MOST: usize = 32;

/// The place of the first anchor's x in the table, and how many settings
/// each anchor has: its x and y, and the x and y of each of its two
/// handles from the anchor.
const FIRST: usize = 6;
const EACH: usize = 6;

// The anchors and handles are set by their dots: the panel does not list
// them.
const AT: Kind = Kind::Unseen { min: -(LONGEST as i64), max: LONGEST as i64 };

/// An anchor: where it is, and where each of its handles is from it, the
/// one the curve arrives by and the one it leaves by.
type Anchor = [i64; EACH];

form! {
    /// A band along a curve through anchors with handles.
    Bezier, "bezier", cut flat 2 {
        /// The band's width in the curve's plane, half of it either side
        /// of the curve.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 8,
        /// The band's depth across the plane.
        depth: Kind::Whole { min: 1, max: LONGEST as i64 } => 1,
        /// Whether the curve comes back from its last anchor to its first.
        closed: Kind::Flag => 0,
        /// Whether what a closed curve goes round is filled in.
        filled: Kind::Flag => 0; if |form| form.closed != 0,
        /// The section across the band.
        profile: Kind::Choice(STEPPED) => profile::NONE,
        /// How many anchors the curve has.
        points: Kind::Whole { min: 2, max: MOST as i64 } => 4,
        /// Where each anchor is from the form's own middle, along x and
        /// along y, then where the handle the curve arrives by is from
        /// the anchor, and then the handle it leaves by. Those past the
        /// last in use are where it is.
        x_1: AT => -24,
        y_1: AT => 48,
        in_x_1: AT => 0,
        in_y_1: AT => 0,
        out_x_1: AT => 16,
        out_y_1: AT => 0,
        x_2: AT => 18,
        y_2: AT => 26,
        in_x_2: AT => 0,
        in_y_2: AT => 12,
        out_x_2: AT => 0,
        out_y_2: AT => -12,
        x_3: AT => -18,
        y_3: AT => -22,
        in_x_3: AT => 0,
        in_y_3: AT => 12,
        out_x_3: AT => 0,
        out_y_3: AT => -12,
        x_4: AT => 24,
        y_4: AT => -44,
        in_x_4: AT => -16,
        in_y_4: AT => 0,
        out_x_4: AT => 0,
        out_y_4: AT => 0,
        x_5: AT => 24,
        y_5: AT => 0,
        in_x_5: AT => 0,
        in_y_5: AT => 12,
        out_x_5: AT => 0,
        out_y_5: AT => 0,
        x_6: AT => 24,
        y_6: AT => 0,
        in_x_6: AT => 0,
        in_y_6: AT => 12,
        out_x_6: AT => 0,
        out_y_6: AT => 0,
        x_7: AT => 24,
        y_7: AT => 0,
        in_x_7: AT => 0,
        in_y_7: AT => 12,
        out_x_7: AT => 0,
        out_y_7: AT => 0,
        x_8: AT => 24,
        y_8: AT => 0,
        in_x_8: AT => 0,
        in_y_8: AT => 12,
        out_x_8: AT => 0,
        out_y_8: AT => 0,
        x_9: AT => 24,
        y_9: AT => 0,
        in_x_9: AT => 0,
        in_y_9: AT => 12,
        out_x_9: AT => 0,
        out_y_9: AT => 0,
        x_10: AT => 24,
        y_10: AT => 0,
        in_x_10: AT => 0,
        in_y_10: AT => 12,
        out_x_10: AT => 0,
        out_y_10: AT => 0,
        x_11: AT => 24,
        y_11: AT => 0,
        in_x_11: AT => 0,
        in_y_11: AT => 12,
        out_x_11: AT => 0,
        out_y_11: AT => 0,
        x_12: AT => 24,
        y_12: AT => 0,
        in_x_12: AT => 0,
        in_y_12: AT => 12,
        out_x_12: AT => 0,
        out_y_12: AT => 0,
        x_13: AT => 24,
        y_13: AT => 0,
        in_x_13: AT => 0,
        in_y_13: AT => 12,
        out_x_13: AT => 0,
        out_y_13: AT => 0,
        x_14: AT => 24,
        y_14: AT => 0,
        in_x_14: AT => 0,
        in_y_14: AT => 12,
        out_x_14: AT => 0,
        out_y_14: AT => 0,
        x_15: AT => 24,
        y_15: AT => 0,
        in_x_15: AT => 0,
        in_y_15: AT => 12,
        out_x_15: AT => 0,
        out_y_15: AT => 0,
        x_16: AT => 24,
        y_16: AT => 0,
        in_x_16: AT => 0,
        in_y_16: AT => 12,
        out_x_16: AT => 0,
        out_y_16: AT => 0,
        x_17: AT => 24,
        y_17: AT => 0,
        in_x_17: AT => 0,
        in_y_17: AT => 12,
        out_x_17: AT => 0,
        out_y_17: AT => 0,
        x_18: AT => 24,
        y_18: AT => 0,
        in_x_18: AT => 0,
        in_y_18: AT => 12,
        out_x_18: AT => 0,
        out_y_18: AT => 0,
        x_19: AT => 24,
        y_19: AT => 0,
        in_x_19: AT => 0,
        in_y_19: AT => 12,
        out_x_19: AT => 0,
        out_y_19: AT => 0,
        x_20: AT => 24,
        y_20: AT => 0,
        in_x_20: AT => 0,
        in_y_20: AT => 12,
        out_x_20: AT => 0,
        out_y_20: AT => 0,
        x_21: AT => 24,
        y_21: AT => 0,
        in_x_21: AT => 0,
        in_y_21: AT => 12,
        out_x_21: AT => 0,
        out_y_21: AT => 0,
        x_22: AT => 24,
        y_22: AT => 0,
        in_x_22: AT => 0,
        in_y_22: AT => 12,
        out_x_22: AT => 0,
        out_y_22: AT => 0,
        x_23: AT => 24,
        y_23: AT => 0,
        in_x_23: AT => 0,
        in_y_23: AT => 12,
        out_x_23: AT => 0,
        out_y_23: AT => 0,
        x_24: AT => 24,
        y_24: AT => 0,
        in_x_24: AT => 0,
        in_y_24: AT => 12,
        out_x_24: AT => 0,
        out_y_24: AT => 0,
        x_25: AT => 24,
        y_25: AT => 0,
        in_x_25: AT => 0,
        in_y_25: AT => 12,
        out_x_25: AT => 0,
        out_y_25: AT => 0,
        x_26: AT => 24,
        y_26: AT => 0,
        in_x_26: AT => 0,
        in_y_26: AT => 12,
        out_x_26: AT => 0,
        out_y_26: AT => 0,
        x_27: AT => 24,
        y_27: AT => 0,
        in_x_27: AT => 0,
        in_y_27: AT => 12,
        out_x_27: AT => 0,
        out_y_27: AT => 0,
        x_28: AT => 24,
        y_28: AT => 0,
        in_x_28: AT => 0,
        in_y_28: AT => 12,
        out_x_28: AT => 0,
        out_y_28: AT => 0,
        x_29: AT => 24,
        y_29: AT => 0,
        in_x_29: AT => 0,
        in_y_29: AT => 12,
        out_x_29: AT => 0,
        out_y_29: AT => 0,
        x_30: AT => 24,
        y_30: AT => 0,
        in_x_30: AT => 0,
        in_y_30: AT => 12,
        out_x_30: AT => 0,
        out_y_30: AT => 0,
        x_31: AT => 24,
        y_31: AT => 0,
        in_x_31: AT => 0,
        in_y_31: AT => 12,
        out_x_31: AT => 0,
        out_y_31: AT => 0,
        x_32: AT => 24,
        y_32: AT => 0,
        in_x_32: AT => 0,
        in_y_32: AT => 12,
        out_x_32: AT => 0,
        out_y_32: AT => 0,
    }
}

impl Bezier {
    /// Every anchor there is room for, in turn.
    fn all(&self) -> [Anchor; MOST] {
        std::array::from_fn(|anchor| {
            std::array::from_fn(|part| self.get(FIRST + EACH * anchor + part))
        })
    }

    /// Sets the anchors, the last of them for every place past it.
    fn with(mut self, anchors: &[Anchor]) -> Bezier {
        self.points = anchors.len() as i64;
        for at in 0..MOST {
            let anchor = anchors[at.min(anchors.len() - 1)];
            (0..EACH).for_each(|part| self.set(FIRST + EACH * at + part, anchor[part]));
        }
        self
    }

    /// The curve the band follows, through the anchors in use: see
    /// [`curve::path`].
    fn curve(&self) -> Vec<Point> {
        let anchors: Vec<[Point; 3]> = self.all()[..self.points as usize]
            .iter()
            .map(|anchor| {
                let at = [anchor[0] as f64, anchor[1] as f64];
                let handle = |x: usize| [at[0] + anchor[x] as f64, at[1] + anchor[x + 1] as f64];
                [at, handle(2), handle(4)]
            })
            .collect();
        curve::path(&anchors, self.closed != 0)
    }

    /// The band where it is this wide, as a region of the curve's plane.
    fn region(&self, width: i64) -> Region {
        Region::Along {
            path: self.curve(),
            half: width as f64 / 2.0,
            filled: self.closed != 0 && self.filled != 0,
        }
    }

    /// Whether the band can be built with a smooth outline: see
    /// [`super::Spline::builds`].
    pub fn builds(&self) -> bool {
        crate::solid::fits(&self.region(self.thickness))
    }

    /// Holds the settings to what can be built, and keeps the anchors in
    /// step with how many there are to be.
    ///
    /// The anchors past the last in use are kept where the last is, so
    /// with an anchor more there are two in one place. Wherever two
    /// anchors in use are in one place, one of them is put half way along
    /// the longest stretch of the curve instead, with the handles that
    /// leave the curve as it was: the stretch is cut in two where it
    /// stands, and the handles at its two ends are halved.
    /// https://en.wikipedia.org/wiki/De_Casteljau%27s_algorithm
    /// With fewer anchors, the last are let go.
    pub fn settle(&mut self) {
        self.hold_cuts();
        let (count, closed) = (self.points as usize, self.closed != 0);
        let mut anchors: Vec<Anchor> = self.all()[..count].to_vec();
        for _ in 0..count {
            let before = |at: usize| (at + anchors.len() - 1) % anchors.len();
            let twin = |at: &usize| anchors[*at][..2] == anchors[before(*at)][..2];
            let Some(twin) = (if closed { 0 } else { 1 }..anchors.len()).find(twin) else {
                break;
            };
            anchors.remove(twin);
            if anchors.len() < 2 {
                // All in one place: one more, a thickness along x.
                let [x, y, ..] = anchors[0];
                anchors.push([x + self.thickness.max(2), y, 0, 0, 0, 0]);
                continue;
            }
            // The four points of each stretch, and the longest stretch.
            let stretches = anchors.len() - !closed as usize;
            let stretch = |at: usize| -> [[f64; 2]; 4] {
                let (from, to) = (anchors[at], anchors[(at + 1) % anchors.len()]);
                let point = |anchor: Anchor, x: usize| {
                    let add = if x == 0 { [0, 0] } else { [anchor[x], anchor[x + 1]] };
                    [(anchor[0] + add[0]) as f64, (anchor[1] + add[1]) as f64]
                };
                [point(from, 0), point(from, 4), point(to, 2), point(to, 0)]
            };
            let long = |at: &usize| {
                let [a, b, c, d] = stretch(*at);
                let leg = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
                leg(a, b) + leg(b, c) + leg(c, d)
            };
            let longest = (0..stretches)
                .max_by(|a, b| long(a).total_cmp(&long(b)))
                .expect("two anchors have a stretch between");
            let [a, b, c, d] = stretch(longest);
            let half = |p: [f64; 2], q: [f64; 2]| [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let (ab, bc, cd) = (half(a, b), half(b, c), half(c, d));
            let (arrives, leaves) = (half(ab, bc), half(bc, cd));
            let middle = half(arrives, leaves).map(|v| v.round() as i64);
            let from = |anchor: [i64; 2], handle: [f64; 2]| {
                [handle[0].round() as i64 - anchor[0], handle[1].round() as i64 - anchor[1]]
            };
            let next = (longest + 1) % anchors.len();
            let (left, right) = (anchors[longest], anchors[next]);
            let leaving = from([left[0], left[1]], ab);
            let arriving = from([right[0], right[1]], cd);
            (anchors[longest][4], anchors[longest][5]) = (leaving[0], leaving[1]);
            (anchors[next][2], anchors[next][3]) = (arriving[0], arriving[1]);
            let (by, on) = (from(middle, arrives), from(middle, leaves));
            anchors.insert(longest + 1, [middle[0], middle[1], by[0], by[1], on[0], on[1]]);
        }
        *self = self.with(&anchors);
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Bezier> {
        None
    }

    /// A dot at each anchor, which moves it and its handles with it, and
    /// a dot at each handle, joined to its anchor by a thin line, which
    /// moves that handle alone. A handle's dot is shown only while its
    /// anchor is the one chosen, so that the path is not a crowd of dots. An open path's first anchor has no handle
    /// to arrive by, and its last none to leave by. The dots stand at the
    /// height of the band's top.
    ///
    /// Two more dots, of another colour, set sizes of the whole band, as
    /// a spline's do: its depth and its thickness.
    pub fn handles(&self) -> Vec<Handle> {
        let (low, high) = Form::Bezier(*self).bounds();
        let (count, closed) = (self.points as usize, self.closed != 0);
        let mut dots = Vec::new();
        for (at, anchor) in self.all()[..count].iter().enumerate() {
            let first = FIRST + EACH * at;
            let place = [anchor[0], anchor[1]];
            dots.push(Handle::over(first, place, low, high));
            for (handle, used) in [(2, closed || at > 0), (4, closed || at + 1 < count)] {
                let place = [anchor[0] + anchor[handle], anchor[1] + anchor[handle + 1]];
                let dot = Handle::over(first + handle, place, low, high);
                dots.extend(used.then_some(Handle { tied: Some(first), folded: true, ..dot }));
            }
        }
        let depth = Handle { sizing: true, ..Handle::new(1, 2, true) };
        let thickness =
            Handle { sizing: true, gain: 2, anchored: false, ..Handle::new(0, 1, true) };
        dots.extend([depth, thickness]);
        dots
    }

    /// Its solid: its band (see [`band`]), less the blocks cut out of it.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let stepped = self.profile != profile::NONE;
        let slabs = band(stepped, self.thickness, self.depth, colour, |width| self.region(width));
        crate::solid::cut(Solid::of(slabs), &self.blocks())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a place is from a curve's nearest point.
    fn off(place: [i64; 2], curve: &[Point]) -> f64 {
        let far = |on: &Point| (on[0] - place[0] as f64).hypot(on[1] - place[1] as f64);
        curve.iter().map(far).fold(f64::MAX, f64::min)
    }

    /// The curve goes through every anchor, leaving each towards the
    /// handle it leaves by and arriving from the one it arrives by. With
    /// no handles it is straight lines with a corner at each anchor.
    #[test]
    fn the_curve_goes_through_its_anchors_as_their_handles_say() {
        let path = Bezier::default();
        let curve = path.curve();
        let anchors = path.all();
        for anchor in &anchors[..3] {
            assert!(off([anchor[0], anchor[1]], &curve) < 1e-9);
        }
        // It sets off from the first anchor towards its handle.
        let (from, next, first) = (curve[0], curve[1], anchors[0]);
        let heading = (next[1] - from[1]).atan2(next[0] - from[0]);
        let wanted = (first[5] as f64).atan2(first[4] as f64);
        assert!((heading - wanted).abs() < 0.1, "{heading} against {wanted}");
        let corners = [[0, 0, 0, 0, 0, 0], [20, 0, 0, 0, 0, 0], [20, 20, 0, 0, 0, 0]];
        let straight = Bezier::default().with(&corners);
        let on = |at: &Point| at[1].abs() < 1e-9 || (at[0] - 20.0).abs() < 1e-9;
        assert!(straight.curve().iter().all(on));
        assert!(straight.builds() && path.builds());
    }

    /// With an anchor more, the curve is where it was: the new anchor is
    /// on it, half way along its longest stretch, and the handles either
    /// side are halved. With fewer, the last are let go. Closed, it comes
    /// back to its first anchor.
    #[test]
    fn an_anchor_added_leaves_the_curve_where_it_was() {
        let mut path = Bezier::default();
        path.settle();
        let was = path.curve();
        path.points = 5;
        path.settle();
        assert_eq!(path.points, 5);
        let now = path.curve();
        // Rounding moves the new anchor and its handles by half a
        // microbrick at most.
        assert!(was.iter().all(|at| off([at[0].round() as i64, at[1].round() as i64], &now) < 1.5));
        let added = path.all().iter().filter(|a| off([a[0], a[1]], &was) < 0.8).count();
        assert_eq!(added, MOST, "every anchor is on the curve as it was");
        path.points = 2;
        path.settle();
        assert_eq!(path.all()[5], path.all()[1], "those past the last are where it is");
        let ring = Bezier { closed: 1, ..Bezier::default() };
        let curve = ring.curve();
        assert_eq!(curve[0], curve[curve.len() - 1]);
        assert_eq!(curve.len(), 4 * curve::FINE + 1);
    }

    /// Each anchor has a dot, and each handle in use has one tied to its
    /// anchor: an open path's ends have one handle each. The handle's dot
    /// is where the handle is, and moves it alone.
    #[test]
    fn each_anchor_and_each_handle_has_a_dot() {
        let path = Bezier::default();
        let dots = path.handles();
        // Four anchors, six handles in use, and the two sizes.
        assert_eq!(dots.len(), 4 + 6 + 2);
        let tied = dots.iter().filter(|dot| dot.tied.is_some() && dot.folded).count();
        assert_eq!(tied, 6);
        let closed = Bezier { closed: 1, ..path };
        assert_eq!(closed.handles().len(), 4 + 8 + 2);
        let (low, high) = Form::Bezier(path).bounds();
        let leaves = dots.iter().find(|dot| dot.setting == FIRST + 4).unwrap();
        let Some((1, false, halves)) = leaves.aside else { panic!("a dot has its y") };
        let anchor = path.all()[0];
        assert_eq!(
            (high[0] as i64 - leaves.inset, low[1] as i64 + halves / 2),
            (anchor[0] + anchor[4], anchor[1] + anchor[5])
        );
        assert_eq!((leaves.tied, leaves.also), (Some(FIRST), Some((FIRST + 5, 1, true))));
    }
}
