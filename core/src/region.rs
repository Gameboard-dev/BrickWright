//! Flat regions, described exactly.
//!
//! A form's outline is kept as geometry: a circle is a centre and a radius,
//! never a list of cells. Cells come later and once, in [`crate::quantise`].
//! Keeping the outline exact until then is what makes a form symmetric and
//! its edges smooth: nothing is rounded twice.

/// A region of a plane, in microbricks. Lattice lines are at whole numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Region {
    /// A rectangle along the axes, from its low corner to its high one.
    Rect { low: [f64; 2], high: [f64; 2] },
    /// A disc.
    Disc { centre: [f64; 2], radius: f64 },
    /// The first region less the inside of the second: a ring is a disc less
    /// a disc, a frame a rectangle less a rectangle.
    Less(Box<Region>, Box<Region>),
}

impl Region {
    /// Negative inside the region, zero on its edge, positive outside. Only
    /// the sign is meaningful; it is not a distance.
    fn side(&self, p: [f64; 2]) -> f64 {
        match self {
            Region::Rect { low, high } => {
                (low[0] - p[0]).max(p[0] - high[0]).max(low[1] - p[1]).max(p[1] - high[1])
            }
            Region::Disc { centre, radius } => {
                let (x, y) = (p[0] - centre[0], p[1] - centre[1]);
                x * x + y * y - radius * radius
            }
            Region::Less(whole, hole) => whole.side(p).max(-hole.side(p)),
        }
    }

    /// Whether a point is in the region. A point on the region's outer edge
    /// is in. A point on the edge of a hole is in the hole, and so out: a
    /// slot one cell wide then has nothing of the region on either of its
    /// long sides, and stays open.
    pub fn holds(&self, p: [f64; 2]) -> bool {
        match self {
            Region::Less(whole, hole) => whole.holds(p) && !hole.holds(p),
            _ => self.side(p) <= 0.0,
        }
    }

    /// The whole cells the region can reach: its box, rounded outward.
    pub fn bounds(&self) -> ([i32; 2], [i32; 2]) {
        let (low, high) = match self {
            Region::Rect { low, high } => (*low, *high),
            Region::Disc { centre, radius } => {
                ([centre[0] - radius, centre[1] - radius], [centre[0] + radius, centre[1] + radius])
            }
            Region::Less(whole, _) => return whole.bounds(),
        };
        (low.map(|v| v.floor() as i32), high.map(|v| v.ceil() as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_in_and_holes_are_out() {
        let disc = |radius| Region::Disc { centre: [1.0, 2.0], radius };
        let ring = Region::Less(Box::new(disc(5.0)), Box::new(disc(3.0)));
        assert!(ring.holds([6.0, 2.0]), "the outer edge");
        assert!(!ring.holds([4.0, 2.0]), "the hole's edge is the hole's");
        assert!(ring.holds([1.0, 6.0]));
        assert!(!ring.holds([1.0, 2.0]), "the hole");
        assert!(!ring.holds([6.1, 2.0]));
        assert_eq!(ring.bounds(), ([-4, -3], [6, 7]));

        let rect = Region::Rect { low: [-1.5, 0.0], high: [2.0, 3.0] };
        assert!(rect.holds([2.0, 3.0]) && rect.holds([-1.5, 1.0]) && !rect.holds([2.1, 1.0]));
        assert_eq!(rect.bounds(), ([-2, 0], [2, 3]));
    }
}
