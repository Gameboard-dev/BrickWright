//! The cone: circles of lessening radius, one on another, from a base on
//! the ground up to an apex. That is the way a cone is built in the game.
//! No brick is round, and a slope that turns all the way round has no
//! brick either, so its side is steps.

use super::{form, pyramid, Handle, Kind};
use crate::region::Region;
use crate::solid::{Slab, Solid};

form! {
    /// A cone, whose base can be longer one way than the other.
    Cone, "cone", cut {
        /// Its base's size along x, in microbricks.
        width: pyramid::SIZE => 24,
        /// Its base's size along y.
        depth: pyramid::SIZE => 24,
        /// Its height.
        height: pyramid::HEIGHT => 16,
        /// Whether it is only its surface, open underneath.
        hollow: Kind::Flag => 0,
    }
}

/// A level with a radius less than this is given its corners, and not
/// laid by the rule for circles.
const SMALL: f64 = 3.0;
/// The wall of a hollow cone, in microbricks.
const WALL: f64 = 2.0;
/// The least a hollow cone can be across, and high: room for its wall and
/// a space inside.
const HOLLOW_ACROSS: i64 = 12;
const HOLLOW_HIGH: i64 = 6;

impl Cone {
    /// A hollow cone too small for a wall and a space inside is made
    /// large enough.
    pub fn settle(&mut self) {
        self.hold_cuts();
        if self.hollow != 0 {
            self.width = self.width.max(HOLLOW_ACROSS);
            self.depth = self.depth.max(HOLLOW_ACROSS);
            self.height = self.height.max(HOLLOW_HIGH);
        }
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Cone> {
        None
    }

    /// The dots of a pyramid: one on each side of the base and one on the
    /// apex (see [`pyramid::dots`]).
    pub fn handles(&self) -> Vec<Handle> {
        pyramid::dots(&[(0, 2), (1, 2), (2, 2)]).into()
    }

    /// The cone's bricks: centred on the origin in x and y (an odd size is
    /// centred on the middle of a cell), its base on the ground.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        crate::solid::cut(Solid::of(self.slabs(colour)), &self.blocks())
    }

    /// Its circles, each as wide as the cone is at its foot.
    ///
    /// Every circle is as high as the next, which the eye checks before
    /// anything else: as few microbricks high as let each circle be
    /// narrower than the one under it. A height that is no whole number
    /// of those has what is left over in its lowest circle, where it
    /// reads as a base.
    fn slabs(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = [self.width, self.depth];
        let centre = size.map(|size| (size % 2) as f64 / 2.0);
        let half = (self.width.min(self.depth) / 2).max(1);
        let each = (self.height + half - 1) / half;
        let (count, over) = (self.height / each, self.height % each);
        // Where a circle begins: the lowest from the ground.
        let begins = |level: i64| if level == 0 { 0 } else { over + level * each };
        // Its radii: whole microbricks from the middle, so that every
        // circle is laid alike in all its quarters. The top is never
        // nothing.
        let radii_of = |level: i64| -> [f64; 2] {
            let share = 1.0 - begins(level) as f64 / self.height as f64;
            std::array::from_fn(|a| ((size[a] / 2) as f64 * share).round().max(1.0) + centre[a])
        };
        let level = |level: i64| {
            let (from, to) = (begins(level), over + (level + 1) * each);
            let radii = radii_of(level);
            let disc = |less: f64| Region::Oval { centre, radii: radii.map(|r| r - less) };
            // Hollow, a circle is a ring while there is room inside it.
            // The ring reaches in under the circle above by a microbrick,
            // however much narrower that one is: a wall no thicker than
            // [`WALL`] would leave a gap round the foot of a low, wide
            // cone, whose circles step in by more than that.
            let above = radii_of((level + 1).min(count - 1));
            let step = (radii[0] - above[0]).max(radii[1] - above[1]);
            let wall = WALL.max(step + 1.0);
            // The topmost circle is whole: it is the cone's lid.
            let ring =
                self.hollow != 0 && level + 1 < count && radii[0].min(radii[1]) - wall >= 1.0;
            let region = match ring {
                true => Region::Less(Box::new(disc(0.0)), Box::new(disc(wall))),
                // The rule for circles lays one this small as a square.
                // Among the round levels under it that reads as a mistake,
                // so it is given its corners here: its box with a
                // microbrick cut off each.
                false if radii[0].min(radii[1]) < SMALL => {
                    let [[x, y], [u, v]] =
                        [-1.0, 1.0].map(|way| [0, 1].map(|a| (centre[a] + way * radii[a]) as i32));
                    let mut corners = vec![
                        [x + 1, y],
                        [u - 1, y],
                        [u, y + 1],
                        [u, v - 1],
                        [u - 1, v],
                        [x + 1, v],
                        [x, v - 1],
                        [x, y + 1],
                    ];
                    corners.dedup();
                    Region::Polygon(corners)
                }
                false => disc(0.0),
            };
            Slab { region, axis: 2, from: from as i32, to: to as i32, colour }
        };
        (0..count).map(level).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Brick;

    fn bricks(cone: Cone) -> Vec<Brick> {
        crate::solid::build(&cone.solid([1, 2, 3, 255]))
    }

    fn cone(width: i64, depth: i64, height: i64) -> Cone {
        Cone { width, depth, height, ..Cone::default() }
    }

    fn volume(bricks: &[Brick]) -> f64 {
        bricks.iter().map(Brick::volume6).sum::<i64>() as f64 / 6.0
    }

    /// Whether the bricks are their own mirror image across the middle of
    /// their box along `axis`.
    fn mirrors(bricks: &[Brick], axis: usize) -> bool {
        let low = bricks.iter().map(|b| b.min[axis]).min().unwrap();
        let high = bricks.iter().map(|b| b.max()[axis]).max().unwrap();
        let key = |b: &Brick| (b.min, b.ext, b.shape);
        let mut images: Vec<_> = bricks.iter().map(|b| key(&b.across(axis, low + high))).collect();
        let mut own: Vec<_> = bricks.iter().map(key).collect();
        images.sort_unstable();
        own.sort_unstable();
        images == own
    }

    /// A cone is circles one on another: each as wide as the cone is at
    /// its foot, so it holds a little more than a true cone, and it is its
    /// own mirror image both ways.
    #[test]
    fn a_cone_is_round_and_symmetric() {
        for (width, depth, height) in [(48, 48, 32), (49, 49, 20), (60, 40, 80), (200, 200, 6)] {
            let made = bricks(cone(width, depth, height));
            let name = format!("{width} by {depth} by {height}");
            assert!(mirrors(&made, 0) && mirrors(&made, 1), "{name}");
            let exact = std::f64::consts::PI * (width * depth * height) as f64 / 12.0;
            let share = volume(&made) / exact;
            assert!((1.0..1.3).contains(&share), "{name}: {share} of its volume");
            // As wide at the ground as asked, and as high.
            let ends = |axis: usize| {
                let low = made.iter().map(|b| b.min[axis]).min().unwrap();
                made.iter().map(|b| b.max()[axis]).max().unwrap() - low
            };
            assert_eq!([0, 1, 2].map(ends), [width as i32, depth as i32, height as i32], "{name}");
            // Its circles are all as high as each other, but the lowest,
            // which may be higher.
            let mut tops: Vec<i32> = made.iter().map(|b| b.max()[2]).collect();
            tops.sort();
            tops.dedup();
            let highs: Vec<i32> = tops.windows(2).map(|pair| pair[1] - pair[0]).collect();
            assert!(highs.windows(2).all(|pair| pair[0] == pair[1]), "{name}: {highs:?}");
            assert!(tops[0] >= highs.first().copied().unwrap_or(0), "{name}: {tops:?}");
            // No level is a bare rectangle: each has its corners cut.
            for level in 0..height as i32 {
                let at = |b: &&Brick| b.min[2] <= level && b.max()[2] > level;
                let sloped = made.iter().filter(at).any(|b| b.shape != 0xff);
                assert!(sloped, "{name}: level {level} is a rectangle");
            }
        }
        // Hollow, no gap shows between one circle and the next: seen from
        // above, every cell from the outside in to the top is covered.
        for (width, height) in [(86, 47), (48, 32), (200, 6), (61, 9)] {
            let mut hollow = Cone { hollow: 1, ..cone(width, width, height) };
            hollow.settle();
            let built = bricks(hollow);
            let covered = |x: i32| {
                let over =
                    |b: &&Brick| b.min[0] <= x && x < b.max()[0] && b.min[1] <= 0 && 0 < b.max()[1];
                built.iter().any(|b| over(&b))
            };
            let reach = hollow.width as i32 / 2;
            assert!((-reach + 1..reach - 1).all(covered), "{width} by {height}: a gap");
        }
        // Hollow, it is open underneath: nothing stands on its middle.
        let mut hollow = Cone { hollow: 1, ..cone(48, 48, 32) };
        hollow.settle();
        let built = bricks(hollow);
        assert!(volume(&built) < 0.5 * volume(&bricks(cone(48, 48, 32))));
        assert!(mirrors(&built, 0) && mirrors(&built, 1));
        assert!(!built.iter().any(|b| b.min[2] == 0 && b.min[0] == 0 && b.min[1] == 0));
        // Too small to be hollow, it is made large enough.
        let mut small = Cone { hollow: 1, ..cone(8, 8, 3) };
        small.settle();
        assert_eq!((small.width, small.depth, small.height), (12, 12, 6));
    }
}
