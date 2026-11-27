//! The sphere: a ball, which can be longer one way than another.
//!
//! It is built by the numbered cuts of [`crate::numbered`], whole, with no
//! steps. A sphere is `x² + y² + z² <= r²`: a sum of one term for each
//! axis. Each axis is cut at distances from the middle numbered 0 to `K`,
//! with cut `i` where its term is `i / K` of `r²`, which is at
//! `r sqrt(i / K)`. A corner of the cuts' boxes is then in the sphere
//! where its three numbers add up to `K` or less, and one whose numbers
//! add up to `K` is on the sphere itself. So every corner of the surface
//! is on the true sphere, as nearly as the lattice has a place for it,
//! and the bricks between are flat facets: a corner of a box, or a box
//! less a corner.
//!
//! The lower half of a sphere is its upper half's mirror image.
//!
//! It can be cut flat across each axis, from either side, by a share of
//! its size. A flat face has to lie between bricks, so one of the cuts of
//! that axis is put where the face is to be, and the solid is built only
//! between its faces. What is left stays where it was in the ball. With
//! its upper half cut off it is a dome.

use super::{form, Handle, Kind};
use crate::merge::{merge, LONGEST};
use crate::numbered::{self, mirrored, Cut, Round, HOLLOW_RADIUS, SLACKS, WALL};
use crate::solid::Solid;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// A ball, which can be longer one way than another.
    Sphere, "sphere" {
        /// Its size along x, in microbricks.
        width: SIZE => 32,
        /// Its size along y.
        depth: SIZE => 32,
        /// Its height.
        height: SIZE => 32,
        /// Whether it is only its surface.
        hollow: Kind::Flag => 0,
        /// How thick a hollow one's wall is where it is narrowest.
        thickness: Kind::Whole { min: 1, max: LONGEST as i64 } => 4; if |form| form.hollow != 0,
        /// How much is cut flat off its low side along x, in hundredths
        /// of its size along x.
        cut_x_low: SHARE => 0; in "cut",
        /// The same off its high side along x, and so on for y and z.
        cut_x_high: SHARE => 0; in "cut",
        cut_y_low: SHARE => 0; in "cut",
        cut_y_high: SHARE => 0; in "cut",
        cut_z_low: SHARE => 0; in "cut",
        cut_z_high: SHARE => 0; in "cut",
    }
}

/// A share of a size that is cut off, in hundredths: never all of it.
const SHARE: Kind = Kind::Whole { min: 0, max: 99 };
/// The place of the first cut in the table: those of each axis follow,
/// its low side's and then its high side's.
const CUTS: usize = 5;

/// How much further out than the true surface the corners may be aimed,
/// in microbricks. Corners on the surface itself make a solid that lies
/// inside it everywhere else. Aiming a little outside shares the
/// difference between the two sides. Each is tried and the closest kept.
const SWELLS: [f64; 3] = [0.0, 0.15, 0.3];

/// How many columns each way [`mismatch`] measures at.
const COLUMNS: usize = 40;

/// How far the solid that cuts make is from the true one: the mean
/// distance between their surfaces measured up z, over an eighth of the
/// solid seen from above.
///
/// The faceted solid is where the numbers of a point's three distances add
/// up to `count` or less, a distance between two cuts having a number
/// between theirs. So its height over a point is found directly: nothing
/// has to be built to score a choice of cuts, and many can be tried.
fn mismatch(cuts: &[Vec<f64>; 3], count: usize, radii: [f64; 3]) -> f64 {
    // The number of a distance along an axis: nothing across the flat
    // middle, and past the last cut, outside whatever the other axes say.
    let number = |k: usize, far: f64| {
        let line = &cuts[k];
        match line.partition_point(|cut| *cut <= far) {
            0 => 0.0,
            i if i <= count => (i - 1) as f64 + (far - line[i - 1]) / (line[i] - line[i - 1]),
            _ if far <= line[count] => count as f64,
            _ => 4.0 * count as f64,
        }
    };
    // How far up z a number reaches: the cuts read back from number to
    // distance.
    let reach = |level: f64| {
        let i = (level.floor() as usize).min(count);
        match cuts[2].get(i + 1) {
            Some(next) => cuts[2][i] + (level - i as f64) * (next - cuts[2][i]),
            None => cuts[2][count],
        }
    };
    let (mut off, mut columns) = (0.0, 0.0);
    for i in 0..COLUMNS * COLUMNS {
        let at = |k: usize, column: usize| (column as f64 + 0.5) / COLUMNS as f64 * radii[k];
        let (x, y) = (at(0, i % COLUMNS), at(1, i / COLUMNS));
        let flat = number(0, x) + number(1, y);
        let round = (x / radii[0]).powi(2) + (y / radii[1]).powi(2);
        let truly = radii[2] * (1.0 - round).max(0.0).sqrt();
        let built = if flat > count as f64 { 0.0 } else { reach(count as f64 - flat) };
        if truly > 0.0 || built > 0.0 {
            columns += 1.0;
            off += (truly - built).abs();
        }
    }
    off / f64::max(columns, 1.0)
}

impl Sphere {
    /// Holds the settings to what can be built. A hollow one too small
    /// for a wall and a space inside is made large enough. Its wall is a
    /// whole number of the solid's numbers thick (see
    /// [`Sphere::numbers`]), so a thickness between two of those is built
    /// as the nearer.
    ///
    /// The two cuts of an axis always leave something between them, and
    /// the cuts of all three leave some of the ball. A
    /// flat face is at one of the axis's cuts (see [`Sphere::faces`]), and
    /// where that is not where it was asked for, the share shown is the
    /// one cut off.
    pub fn settle(&mut self) {
        if self.hollow != 0 {
            let across = 2 * HOLLOW_RADIUS;
            self.width = self.width.max(across);
            self.depth = self.depth.max(across);
            self.height = self.height.max(across);
        }
        if self.hollow != 0 {
            // What is built is shown only if asking for that builds the
            // same: the numbers a solid is cut into depend on the
            // thickness too.
            let built = Sphere { thickness: self.built_thickness(), ..*self };
            if built.numbers() == self.numbers() {
                *self = built;
            }
        }
        for axis in 0..3 {
            let low = self.get(CUTS + 2 * axis);
            self.set(CUTS + 2 * axis + 1, self.get(CUTS + 2 * axis + 1).min(99 - low));
        }
        // Cut from several sides, what is left can be a corner of the box
        // that the ball does not reach. The largest cut is then made less
        // until the ball is reached: the point of what is left that is
        // nearest the middle is well inside it.
        let outside = |shares: [[i64; 2]; 3]| {
            let nearest = |[low, high]: [i64; 2]| {
                0f64.clamp(low as f64 / 50.0 - 1.0, 1.0 - high as f64 / 50.0)
            };
            shares.map(nearest).iter().map(|far| far * far).sum::<f64>() > 0.8
        };
        while outside(self.shares()) {
            let largest = (0..6).max_by_key(|cut| self.get(CUTS + cut)).expect("six cuts");
            self.set(CUTS + largest, self.get(CUTS + largest) - 1);
        }
        if self.shares() != [[0; 2]; 3] {
            let (asked, (ends, sizes)) = (self.asked(), self.ends());
            let faces = self.faces(&self.outward(&self.pins()).1);
            for (axis, side) in (0..3).flat_map(|axis| [(axis, 0), (axis, 1)]) {
                if faces[axis][side] != asked[axis][side] {
                    let off = (faces[axis][side] - ends[axis][side]).abs() as i64;
                    self.set(CUTS + 2 * axis + side, (200 * off + sizes[axis]) / (2 * sizes[axis]));
                }
            }
        }
    }

    /// The shares cut off each axis: off its low side, and off its high.
    fn shares(&self) -> [[i64; 2]; 3] {
        std::array::from_fn(|axis| [0, 1].map(|side| self.get(CUTS + 2 * axis + side)))
    }

    /// The lattice planes its box lies between along each axis, uncut,
    /// and its sizes.
    fn ends(&self) -> ([[i32; 2]; 3], [i64; 3]) {
        let sizes = [self.width, self.depth, self.height];
        // It is centred on the origin along x and y, and stands on the
        // ground.
        let low = [-(self.width / 2), -(self.depth / 2), 0];
        (std::array::from_fn(|axis| [low[axis] as i32, (low[axis] + sizes[axis]) as i32]), sizes)
    }

    /// The lattice planes its flat faces are asked for at, along each
    /// axis: its uncut ends, each moved in by the share cut off there.
    fn asked(&self) -> [[i32; 2]; 3] {
        let (ends, sizes) = self.ends();
        let shares = self.shares();
        std::array::from_fn(|axis| {
            let off = |side: usize| ((2 * shares[axis][side] * sizes[axis] + 100) / 200) as i32;
            [ends[axis][0] + off(0), ends[axis][1] - off(1)]
        })
    }

    /// For each axis, how far from the middle a cut must be for each of
    /// its flat faces to lie at: nothing for a side that is not cut.
    fn pins(&self) -> Pins {
        let (asked, (ends, _), shares) = (self.asked(), self.ends(), self.shares());
        std::array::from_fn(|axis| {
            let middle = (ends[axis][0] + ends[axis][1]) as f64 / 2.0;
            [0, 1].map(|side| match shares[axis][side] {
                0 => 0.0,
                _ => (asked[axis][side] as f64 - middle).abs(),
            })
        })
    }

    /// The cuts across an axis from its low end to its high, on the
    /// lattice, given its cuts outward from the middle.
    fn across(&self, axis: usize, outward: &[Cut]) -> Vec<Cut> {
        let (ends, sizes) = self.ends();
        // The cuts mirrored are about the middle: they are moved to where
        // the box is.
        let shift = ends[axis][0] + (sizes[axis] / 2) as i32;
        mirrored(sizes[axis], outward).into_iter().map(|(at, n)| (at + shift, n)).collect()
    }

    /// The lattice planes its flat faces are built at, along each axis:
    /// the cuts nearest those asked for, and never the same one for both,
    /// so that something is between them.
    fn faces(&self, outward: &[Vec<Cut>; 3]) -> [[i32; 2]; 3] {
        let asked = self.asked();
        std::array::from_fn(|axis| {
            let planes: Vec<i32> = self.across(axis, &outward[axis]).iter().map(|c| c.0).collect();
            let nearest = |asked: i32, of: &[i32]| {
                *of.iter().min_by_key(|plane| (**plane - asked).abs()).expect("an axis has cuts")
            };
            let low = nearest(asked[axis][0], &planes[..planes.len() - 1]);
            let above: Vec<i32> = planes.iter().copied().filter(|plane| *plane > low).collect();
            [low, nearest(asked[axis][1], &above)]
        })
    }

    /// The sphere with half of what is left of it along an axis cut off
    /// one side, or nothing if that would leave less than two
    /// microbricks.
    pub fn halved(&self, axis: usize, high: bool) -> Option<Sphere> {
        let [low, high_cut] = self.shares()[axis];
        let left = 100 - low - high_cut;
        let size = [self.width, self.depth, self.height][axis];
        (left / 2 > 0 && size * (left - left / 2) >= 200).then(|| {
            let mut cut = *self;
            let at = CUTS + 2 * axis + high as usize;
            cut.set(at, self.get(at) + left / 2);
            cut.settle();
            cut
        })
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Sphere> {
        None
    }

    /// A dot on each side and one on the top. Each moves its own side and
    /// leaves the opposite side where it is. With Shift, all three sizes
    /// are made the dot's own, and it grows about its middle.
    pub fn handles(&self) -> Vec<Handle> {
        const EVEN: &[(usize, i64)] = &[(0, 2), (1, 2), (2, 2)];
        const OTHERS: [&[usize]; 3] = [&[1, 2], &[0, 2], &[0, 1]];
        let side = |axis: usize, high| Handle {
            even: EVEN,
            alike: OTHERS[axis],
            ..Handle::new(axis, axis, high)
        };
        vec![side(0, false), side(0, true), side(1, false), side(1, true), side(2, true)]
    }

    /// Its radii, and how far its middle is from a lattice plane along
    /// each axis: half a microbrick where its size is odd.
    fn radii(&self) -> ([f64; 3], [f64; 3]) {
        let sizes = [self.width, self.depth, self.height];
        (sizes.map(|size| size as f64 / 2.0), sizes.map(|size| (size % 2) as f64 / 2.0))
    }

    /// Its least radius: where a hollow one's wall is narrowest.
    fn least(&self) -> f64 {
        self.radii().0.into_iter().fold(f64::INFINITY, f64::min)
    }

    /// What decides how many numbers it is cut into: its least radius,
    /// and a hollow one's thickness.
    fn round(&self) -> Round {
        let wall = (self.hollow != 0).then_some(self.thickness as f64);
        Round { least: self.least(), wall }
    }

    /// How many numbers the solid is cut into, and how many of them a
    /// hollow one's wall is thick.
    fn numbers(&self) -> (usize, Option<usize>) {
        let count = self.outward(&UNPINNED).0;
        (count, self.round().wall(count))
    }

    /// How thick the wall is built, in microbricks, where it is
    /// narrowest.
    fn built_thickness(&self) -> i64 {
        let (count, wall) = self.numbers();
        self.round().thickness(count, wall.unwrap_or(count))
    }

    /// The cuts of each axis outward from its middle, with how many
    /// numbers they have.
    ///
    /// The lattice suits some numbers better than others at each size, so
    /// one fewer and one more than are wanted (see [`Round::wanted`]) are
    /// tried too. The cuts are the closest to the true solid (see
    /// [`mismatch`]) of those aimed at each of [`SWELLS`], improved a cut
    /// at a time: each cut is tried a microbrick in and a microbrick out,
    /// wherever that leaves the gaps in order, and the best such move
    /// made until none helps. The search in [`cuts`] places cuts by their
    /// distance from where they belong; this places them by what that
    /// does to the solid, which is the thing wanted.
    /// https://en.wikipedia.org/wiki/Hill_climbing
    ///
    /// `pins` are distances from the middle along each axis that a cut
    /// must be at: where a flat face is to be. Where the lattice has no
    /// room for cuts so placed, the solid is cut as if there were none,
    /// and its faces go to the cuts nearest.
    ///
    /// The last answer is kept, since a form is asked for its cuts more
    /// than once as it is settled and built.
    fn outward(&self, pins: &Pins) -> (usize, [Vec<Cut>; 3]) {
        type Found = (usize, [Vec<Cut>; 3]);
        thread_local! {
            static LAST: std::cell::RefCell<Option<(Sphere, Pins, Found)>> =
                const { std::cell::RefCell::new(None) };
        }
        // The thickness only matters through the numbers wanted, and the
        // colour of nothing: the key is what the cuts depend on.
        let key = Sphere { thickness: self.round().wanted() as i64, ..*self };
        let kept = |last: &Option<(Sphere, Pins, Found)>| {
            let known = last.as_ref().filter(|(form, at, _)| (form, at) == (&key, pins));
            known.map(|(_, _, found)| found.clone())
        };
        LAST.with_borrow(kept).unwrap_or_else(|| {
            let found = self.search(pins);
            LAST.set(Some((key, *pins, found.clone())));
            found
        })
    }

    /// The search [`Sphere::outward`] keeps the answer of.
    fn search(&self, pins: &Pins) -> (usize, [Vec<Cut>; 3]) {
        let (radii, first) = self.radii();
        let made = |count: usize, swell: f64, pins: &Pins| -> Option<[Vec<f64>; 3]> {
            let aimed = radii.map(|radius| radius + swell);
            let first_u: [f64; 3] = std::array::from_fn(|k| (first[k] / aimed[k]).powi(2));
            let step_u = (1.0 - first_u.iter().sum::<f64>()) / count as f64;
            let axis = |k: usize| {
                SLACKS.into_iter().find_map(|slack| {
                    let (radius, first) = (radii[k], first[k]);
                    numbered::cuts(
                        aimed[k], radius, first, count, first_u[k], step_u, slack, &pins[k],
                    )
                })
            };
            Some([axis(0)?, axis(1)?, axis(2)?])
        };
        let scored = |count: usize, cuts: [Vec<f64>; 3]| (mismatch(&cuts, count, radii), cuts);
        let closest = |count: usize, fixed: &Pins| {
            let aimed = SWELLS
                .into_iter()
                .filter_map(|swell| Some(scored(count, made(count, swell, fixed)?)));
            Some((count, aimed.min_by(|a, b| a.0.total_cmp(&b.0))?))
        };
        let wanted = self.round().wanted();
        let fewest = if self.hollow != 0 { 2 * WALL } else { 1 };
        let best = |fixed: &Pins| {
            (wanted.saturating_sub(1)..=wanted + 1)
                .filter(|count| *count >= fewest)
                .filter_map(|count| closest(count, fixed))
                .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
        };
        // Where the lattice has no room for so many numbers, as for a thin
        // wall on a very large solid, it is cut into the most there is
        // room for.
        let fewer = || (1..wanted).rev().find_map(|count| closest(count, &UNPINNED));
        let (count, (mut score, mut cuts)) = best(pins)
            .or_else(|| best(&UNPINNED))
            .or_else(fewer)
            .expect("one number always has room");
        // Axes that are alike keep the same cuts, so that a sphere stays
        // the same seen along each of them. A cut where a flat face is to
        // be stays where it is, and the axis it is on is like no other.
        let held = |axis: usize, at: f64| at > first[axis] && pins[axis].contains(&at);
        let pinned: [bool; 3] =
            std::array::from_fn(|axis| cuts[axis].iter().any(|at| held(axis, *at)));
        let alike =
            |a: usize, b: usize| a == b || (radii[a] == radii[b] && !pinned[a] && !pinned[b]);
        loop {
            let mut better: Option<(f64, [Vec<f64>; 3])> = None;
            for axis in (0..3).filter(|a| (0..*a).all(|b| !alike(*a, b))) {
                let free = (1..count).filter(|i| !held(axis, cuts[axis][*i]));
                for (i, step) in free.flat_map(|i| [(i, -1.0), (i, 1.0)]) {
                    let mut moved = cuts.clone();
                    (0..3).filter(|k| alike(axis, *k)).for_each(|k| moved[k][i] += step);
                    let gaps: Vec<f64> = moved[axis].windows(2).map(|w| w[1] - w[0]).collect();
                    if gaps.iter().any(|gap| *gap < 1.0) || gaps.windows(2).any(|g| g[1] > g[0]) {
                        continue;
                    }
                    let now = mismatch(&moved, count, radii);
                    if now < better.as_ref().map_or(score, |b| b.0) - 1e-9 {
                        better = Some((now, moved));
                    }
                }
            }
            match better {
                Some(found) => (score, cuts) = found,
                None => break,
            }
        }
        let outward = |k: usize| -> Vec<Cut> {
            cuts[k].iter().enumerate().map(|(i, t)| ((t - first[k]) as i32, i as i32)).collect()
        };
        (count, [outward(0), outward(1), outward(2)])
    }

    /// Its solid: bricks, as the numbered cuts give them, between its flat
    /// faces.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        let (count, outward) = self.outward(&self.pins());
        let faces = self.faces(&outward);
        // The cuts of an axis that are between its two faces.
        let between = |cuts: Vec<Cut>, [low, high]: [i32; 2]| -> Vec<Cut> {
            cuts.into_iter().filter(|cut| low <= cut.0 && cut.0 <= high).collect()
        };
        let [xs, ys] = [0, 1].map(|axis| between(self.across(axis, &outward[axis]), faces[axis]));
        let wall = self.round().wall(count).map(|wall| wall as i32);
        let over = |n: [i32; 3]| n[0] + n[1] + n[2] - count as i32;
        let part = |zs: Vec<Cut>| match zs.len() {
            0 | 1 => Vec::new(),
            _ => numbered::bricks([&xs, &ys, &zs], over, wall, colour),
        };
        // The upper half stands on the whole solid's middle, or a
        // microbrick above it where its height is odd, with a strip a
        // microbrick high between the halves. The lower half is the upper
        // half's mirror image: what is kept of it is built as the upper
        // half between the faces' images, and turned over.
        let whole = self.height as i32;
        let (middle, odd) = (whole / 2, whole % 2);
        let upper = || outward[2].iter().map(|&(far, n)| (middle + odd + far, n)).collect();
        let [low, high] = faces[2];
        let mut bricks = part(between(upper(), [low, high]));
        let lower = part(between(upper(), [whole - high, whole - low]));
        bricks.extend(lower.iter().map(|brick| brick.across(2, whole)));
        if odd == 1 && low <= middle && high > middle {
            bricks.extend(part(vec![(middle, 0), (middle + 1, 0)]));
        }
        Solid { bricks: merge(bricks), ..Solid::default() }
    }
}

/// For each axis, the distances from the middle that a cut must be at, or
/// nothing where there is none: one for each flat face.
type Pins = [[f64; 2]; 3];
const UNPINNED: Pins = [[0.0; 2]; 3];

#[cfg(test)]
mod tests {
    use super::super::Form;
    use super::*;
    use crate::Brick;

    fn whole(width: i64, depth: i64, height: i64) -> Sphere {
        Sphere { width, depth, height, ..Sphere::default() }
    }

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// A thin wall on a very large solid asks for more numbers than the
    /// lattice has room for. It is then cut into as many as there is room
    /// for, and is still round: not the one number that always fits,
    /// which is a pyramid of four bricks.
    #[test]
    fn a_thin_wall_on_a_very_large_one_is_still_round() {
        let mut made = Sphere { hollow: 1, thickness: 4, ..whole(824, 860, 860) };
        made.settle();
        let count = made.numbers().0;
        let wanted = made.round().wanted();
        assert!(count >= wanted / 2, "cut into {count} of {wanted} wanted");
        assert!(made.solid([0; 4]).bricks.len() > 1000);
    }

    /// It fills its box, and has the volume of the true solid to within a
    /// few parts in a hundred.
    #[test]
    fn it_is_as_large_as_asked_and_nearly_the_volume_of_a_true_one() {
        for (width, depth, height) in
            [(32, 32, 32), (33, 33, 33), (64, 64, 64), (48, 32, 24), (21, 40, 17)]
        {
            let made = whole(width, depth, height);
            let (low, high) = Form::Sphere(made).bounds();
            let (half, deep) = ((width / 2) as i32, (depth / 2) as i32);
            assert_eq!(low, [-half, -deep, 0], "{width} by {depth} by {height}");
            assert_eq!(high, [width as i32 - half, depth as i32 - deep, height as i32]);
            let truly = std::f64::consts::PI / 6.0 * (width * depth * height) as f64;
            let share = volume(&made.solid([0; 4]).bricks) / truly;
            assert!((0.92..=1.06).contains(&share), "{width} by {depth} by {height}: {share}");
        }
        // The largest the game's bricks allow is cut too.
        let (count, _) = whole(4000, 4000, 4000).outward(&UNPINNED);
        assert!(count > 80, "{count}");
    }

    /// Every brick's mirror image in each of the three planes through the
    /// middle is in it too.
    #[test]
    fn it_is_its_own_mirror_image() {
        for (width, depth, height) in [(32, 32, 32), (33, 31, 27), (48, 32, 24)] {
            let made = whole(width, depth, height);
            let bricks = made.solid([0; 4]).bricks;
            // Along x and y the middle is half a microbrick over where the
            // size is odd.
            for (axis, twice) in [(0, width % 2), (1, depth % 2), (2, height)] {
                let mirrored = crate::merge::merge(
                    bricks.iter().map(|b| b.across(axis, twice as i32)).collect(),
                );
                let key = |b: &Brick| (b.min, b.ext, b.shape);
                let (mut a, mut b): (Vec<_>, Vec<_>) =
                    (bricks.iter().map(key).collect(), mirrored.iter().map(key).collect());
                a.sort();
                b.sort();
                assert_eq!(a, b, "{width} by {depth} by {height}, axis {axis}");
            }
        }
    }

    /// Hollow, it is a wall round a space: under two thirds of the solid,
    /// with nothing at its middle. One too small for a wall is made large
    /// enough.
    #[test]
    fn a_hollow_one_is_a_wall_round_a_space() {
        let holds = |bricks: &[Brick], p: [i32; 3]| {
            bricks.iter().any(|b| (0..3).all(|a| b.min[a] <= p[a] && p[a] < b.max()[a]))
        };
        let mut hollow = Sphere { hollow: 1, ..whole(40, 40, 40) };
        hollow.settle();
        assert_eq!(hollow.width, 40, "large enough as it is");
        let (shell, solid) = (hollow.solid([0; 4]).bricks, whole(40, 40, 40).solid([0; 4]).bricks);
        assert!(volume(&shell) < 0.67 * volume(&solid));
        assert!(holds(&shell, [0, 0, 39]) && !holds(&shell, [0, 0, 20]));
        let mut small = Sphere { hollow: 1, ..whole(6, 6, 6) };
        small.settle();
        assert_eq!((small.width, small.depth, small.height), (24, 24, 24));
        // A thicker wall is more of the solid, and the thickness shown is
        // one that builds what is shown.
        let shell = |thickness: i64| {
            let mut made = Sphere { hollow: 1, thickness, ..whole(120, 120, 120) };
            made.settle();
            let mut again = made;
            again.settle();
            assert_eq!(again, made, "thickness {thickness}");
            (made.thickness, volume(&made.solid([0; 4]).bricks))
        };
        let (thin, thick) = (shell(4), shell(20));
        assert!((3..=6).contains(&thin.0) && (18..=22).contains(&thick.0), "{thin:?} {thick:?}");
        let truly =
            |t: f64| std::f64::consts::PI * 4.0 / 3.0 * (60f64.powi(3) - (60.0 - t).powi(3));
        for (thickness, volume) in [thin, thick] {
            let share = volume / truly(thickness as f64);
            // The thickness shown is a whole number, and what is built is
            // within half a microbrick of it.
            assert!((0.85..=1.15).contains(&share), "thickness {thickness}: {share}");
        }
        let (shell, solid) = (small.solid([0; 4]).bricks, whole(24, 24, 24).solid([0; 4]).bricks);
        assert!(volume(&shell) < 0.85 * volume(&solid));
    }

    /// A flat face is built where it is asked for, on any axis and from
    /// either side: one of the sphere's own cuts is put there. What is
    /// left stays where it was in the ball, and has the volume of that
    /// slice of the true sphere. The shares shown build what is shown.
    #[test]
    fn it_is_cut_flat_where_asked_along_any_axis() {
        // The volume of a sphere of radius 50 between two distances from
        // its middle: the integral of pi (r^2 - z^2).
        let truly = |low: f64, high: f64| {
            let part = |z: f64| std::f64::consts::PI * (2500.0 * z - z * z * z / 3.0);
            part(high) - part(low)
        };
        for axis in 0..3 {
            for sides in [[60, 0], [10, 10], [0, 70], [50, 0], [33, 21], [4, 0], [0, 46]] {
                let mut made = whole(100, 100, 100);
                made.set(CUTS + 2 * axis, sides[0]);
                made.set(CUTS + 2 * axis + 1, sides[1]);
                made.settle();
                assert_eq!(made.shares()[axis], sides, "axis {axis}: cut where asked");
                let mut again = made;
                again.settle();
                assert_eq!(again, made, "axis {axis}, {sides:?}");
                // A hundred across, a hundredth is a microbrick.
                let (low, high) = Form::Sphere(made).bounds();
                let ends = made.ends().0[axis];
                let faces = [ends[0] + sides[0] as i32, ends[1] - sides[1] as i32];
                assert_eq!([low[axis], high[axis]], faces, "axis {axis}, {sides:?}");
                let slice = truly(sides[0] as f64 - 50.0, 50.0 - sides[1] as f64);
                let share = volume(&made.solid([0; 4]).bricks) / slice;
                assert!((0.9..=1.1).contains(&share), "axis {axis}, {sides:?}: {share}");
            }
        }
        // Everything cut off still leaves something.
        let mut least = whole(32, 32, 32);
        (0..6).for_each(|cut| least.set(CUTS + cut, 99));
        least.settle();
        assert!(!least.solid([0; 4]).bricks.is_empty());
        // Hollow, it is open at its cuts: a band has nothing on its axis.
        let mut ring = Sphere { hollow: 1, cut_z_low: 25, cut_z_high: 25, ..whole(80, 80, 80) };
        ring.settle();
        let on_axis = |b: &Brick| (0..2).all(|a| b.min[a] <= 0 && 0 < b.max()[a]);
        let band = ring.solid([0; 4]).bricks;
        assert!(!band.is_empty() && !band.iter().any(on_axis));
    }

    /// Sliced in half it is a dome: half the sphere, where it was. Sliced
    /// again it is half of that, until too little would be left.
    #[test]
    fn it_is_sliced_in_half_and_in_half_again() {
        let ball = whole(32, 32, 32);
        let dome = ball.halved(2, true).unwrap();
        assert_eq!(dome.cut_z_high, 50);
        assert_eq!(volume(&dome.solid([0; 4]).bricks) * 2.0, volume(&ball.solid([0; 4]).bricks));
        assert_eq!(Form::Sphere(dome).bounds(), ([-16, -16, 0], [16, 16, 16]));
        let quarter = dome.halved(2, true).unwrap();
        assert_eq!((quarter.cut_z_high, Form::Sphere(quarter).bounds().1[2]), (75, 8));
        // Each cut of its own side: a wedge of the ball.
        let wedge = dome.halved(0, false).unwrap();
        assert_eq!(Form::Sphere(wedge).bounds(), ([0, -16, 0], [16, 16, 16]));
        let mut small = ball;
        let cuts = std::iter::from_fn(|| small.halved(2, true).map(|cut| small = cut)).count();
        assert_eq!(cuts, 4, "to 2 of its 32, and no further");
    }
}
