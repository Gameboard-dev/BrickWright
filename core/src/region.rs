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
    /// A disc stretched along the axes: an ellipse with these half-widths.
    Oval { centre: [f64; 2], radii: [f64; 2] },
    /// The room under a curve and above the ground line `y = 0`. The curve
    /// is points from left to right, straight between them; outside its
    /// first and last points there is nothing.
    Under { curve: Vec<[f64; 2]> },
    /// The inside of a closed outline of straight edges whose corners are
    /// all lattice points, walked with the inside on the left. Such a
    /// region needs no laying on the lattice: it is on it already, and is
    /// made into pieces as it stands (see [`Region::outline`]).
    Polygon(Vec<[i32; 2]>),
    /// A region seen across a line: the line along which coordinate `axis`
    /// is half of `twice`. Flipped, every point is where its image was.
    /// With `both`, the region's low side is kept and its high side is the
    /// low side's image, which makes the region its own mirror image.
    /// `twice` is a whole number, so the lattice is its own image too and
    /// nothing moves off it.
    Across { region: Box<Region>, axis: usize, twice: i32, both: bool },
    /// All that is within `half` of a path of points, straight from each
    /// to the next: a band along it. A path whose last point is its first
    /// is a loop, and `filled`, what the loop goes round is in the region
    /// too. A path that is no loop ends square: the band stops at the
    /// line across each end, and does not go round it.
    Along { path: Vec<[f64; 2]>, half: f64, filled: bool },
    /// The first region less the inside of the second: a ring is a disc less
    /// a disc, a frame a rectangle less a rectangle.
    Less(Box<Region>, Box<Region>),
}

/// Whether a point is inside a closed outline of straight edges: a line
/// from the point to the right crosses the outline an odd number of times
/// if it is.
/// https://en.wikipedia.org/wiki/Point_in_polygon
fn within(corners: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    for (k, a) in corners.iter().enumerate() {
        let b = corners[(k + 1) % corners.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let across = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            inside ^= p[0] < across;
        }
    }
    inside
}

/// How far a point is from a path of points, and whether the point of the
/// path nearest it is an end that the point is beyond: past the line
/// across the path there.
fn off(path: &[[f64; 2]], p: [f64; 2]) -> (f64, bool) {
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

/// How far a point is from the line across each end of a path, the
/// nearer of the two.
fn off_ends(path: &[[f64; 2]], p: [f64; 2]) -> f64 {
    let end = |at: [f64; 2], next: [f64; 2]| {
        let step = [next[0] - at[0], next[1] - at[1]];
        let long = step[0].hypot(step[1]).max(1e-12);
        ((p[0] - at[0]) * step[0] + (p[1] - at[1]) * step[1]).abs() / long
    };
    let last = path.len() - 1;
    end(path[0], path[1]).min(end(path[last], path[last - 1]))
}

/// How near a curve a point is taken to be on it, in microbricks.
const ON_THE_CURVE: f64 = 1e-9;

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
            Region::Oval { centre, radii } => {
                let (x, y) = ((p[0] - centre[0]) / radii[0], (p[1] - centre[1]) / radii[1]);
                x * x + y * y - 1.0
            }
            Region::Polygon(corners) => {
                let corners: Vec<[f64; 2]> = corners.iter().map(|c| c.map(f64::from)).collect();
                if within(&corners, p) {
                    -1.0
                } else {
                    1.0
                }
            }
            Region::Along { path, half, filled } => {
                let looped = path.first() == path.last();
                let (far, beyond) = off(path, p);
                if *filled && looped && within(path, p) {
                    -1.0
                } else if beyond && !looped {
                    1.0
                } else {
                    far - half
                }
            }
            Region::Under { curve } => {
                // The stretch of the curve over the point is found by
                // halving, so a curve of many points costs little.
                let after = curve.partition_point(|q| q[0] < p[0]);
                let top = match (after.checked_sub(1).and_then(|i| curve.get(i)), curve.get(after))
                {
                    (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (p[0] - a[0]) / (b[0] - a[0]),
                    // On the first point, which nothing comes before.
                    (None, Some(b)) if b[0] == p[0] => b[1],
                    _ => return 1.0,
                };
                // A point is on the curve if it is within a hair of it: the
                // height between two points is worked out, and comes out a
                // last digit differently on a curve's two mirrored halves.
                (-p[1]).max(p[1] - top - ON_THE_CURVE)
            }
            Region::Less(whole, hole) => whole.side(p).max(-hole.side(p)),
            Region::Across { .. } => {
                if self.holds(p) {
                    -1.0
                } else {
                    1.0
                }
            }
        }
    }

    /// How far a point is from the region's edge, or less: every point
    /// nearer the point than this is in the region or out of it as the
    /// point is. Nothing where that is not worked out. It lets a large
    /// region be laid without asking about each cell far from its edge.
    pub fn far(&self, p: [f64; 2]) -> f64 {
        match self {
            Region::Rect { .. } => self.side(p).abs(),
            Region::Disc { centre, radius } => {
                ((p[0] - centre[0]).hypot(p[1] - centre[1]) - radius).abs()
            }
            // Shrunk by its half-widths an ellipse is the unit circle, and
            // no two points come out further apart than they were divided
            // by the lesser half-width.
            Region::Oval { centre, radii } => {
                let (x, y) = ((p[0] - centre[0]) / radii[0], (p[1] - centre[1]) / radii[1]);
                (x.hypot(y) - 1.0).abs() * radii[0].min(radii[1])
            }
            // Its edge is edges of the two.
            Region::Less(whole, hole) => whole.far(p).min(hole.far(p)),
            // A point and its image are as far from an edge and its image.
            Region::Across { region, axis, twice, both } => {
                let image = *twice as f64 - p[*axis];
                let mut from = p;
                from[*axis] = if *both { image.min(p[*axis]) } else { image };
                region.far(from)
            }
            // Its edge is this far from the path, or on the line across
            // one of its ends. What a filled loop goes round is further
            // from the edge than from the path.
            Region::Along { path, half, filled } => {
                let (looped, far) = (path.first() == path.last(), off(path, p).0);
                if looped {
                    if *filled && within(path, p) {
                        far + half
                    } else {
                        (far - half).abs()
                    }
                } else {
                    (far - half).abs().min(off_ends(path, p))
                }
            }
            Region::Under { .. } | Region::Polygon(_) => 0.0,
        }
    }

    /// Whether a point is in the region. A point on the region's outer edge
    /// is in. A point on the edge of a hole is in the hole, and so out: a
    /// slot one cell wide then has nothing of the region on either of its
    /// long sides, and stays open.
    pub fn holds(&self, p: [f64; 2]) -> bool {
        match self {
            Region::Less(whole, hole) => whole.holds(p) && !hole.holds(p),
            Region::Across { region, axis, twice, both } => {
                let image = *twice as f64 - p[*axis];
                let mut from = p;
                from[*axis] = if *both { image.min(p[*axis]) } else { image };
                region.holds(from)
            }
            _ => self.side(p) <= 0.0,
        }
    }

    /// The region's outline as loops of lattice points, the region on the
    /// left of each, if it is made of straight edges between lattice
    /// points. Its edges are then exact as they stand, and it is not put
    /// through the rule that lays curves on the lattice.
    pub fn outline(&self) -> Option<Vec<Vec<[i32; 2]>>> {
        match self {
            Region::Polygon(corners) => Some(vec![corners.clone()]),
            _ => None,
        }
    }

    /// The whole cells the region can reach: its box, rounded outward.
    pub fn bounds(&self) -> ([i32; 2], [i32; 2]) {
        let (low, high) = match self {
            Region::Rect { low, high } => (*low, *high),
            Region::Disc { centre, radius } => {
                ([centre[0] - radius, centre[1] - radius], [centre[0] + radius, centre[1] + radius])
            }
            Region::Oval { centre, radii } => (
                [centre[0] - radii[0], centre[1] - radii[1]],
                [centre[0] + radii[0], centre[1] + radii[1]],
            ),
            Region::Polygon(corners) => {
                let ends = |axis: usize| corners.iter().map(move |p| p[axis]);
                let low = [0, 1].map(|axis| ends(axis).min().unwrap_or(0));
                let high = [0, 1].map(|axis| ends(axis).max().unwrap_or(0));
                return (low, high);
            }
            // A band is a strip along each step of its path, as wide as
            // the band, and round where two strips meet: so it reaches as
            // far as the strips' corners, and half its width from each
            // point of the path but its two ends. Its cells are those with corners in it, so its box is rounded
            // inward, not outward.
            Region::Along { path, half, .. } => {
                let corners = |pair: &[[f64; 2]]| {
                    let step = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
                    let long = step[0].hypot(step[1]).max(1e-12);
                    let across = [-step[1] / long * half, step[0] / long * half];
                    let (a, b) = (pair[0], pair[1]);
                    [-1.0, 1.0]
                        .map(|side| [a[0] + side * across[0], a[1] + side * across[1]])
                        .into_iter()
                        .chain(
                            [-1.0, 1.0]
                                .map(|side| [b[0] + side * across[0], b[1] + side * across[1]]),
                        )
                };
                // Round each point where two strips meet it is round, as
                // far each way as is not past a square end.
                let joints = path.get(1..path.len().saturating_sub(1)).unwrap_or_default();
                let round = joints
                    .iter()
                    .flat_map(|p| {
                        [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]]
                            .map(|way| [p[0] + way[0] * half, p[1] + way[1] * half])
                    })
                    .filter(|p| self.side(*p) <= 1e-9);
                let reached: Vec<[f64; 2]> =
                    path.windows(2).flat_map(corners).chain(round).collect();
                if reached.is_empty() {
                    return ([0; 2], [0; 2]);
                }
                let ends = |axis: usize| reached.iter().map(move |p| p[axis]);
                // A hair is allowed for: a corner worked out to be a last
                // digit short of a lattice line is on it.
                let low = [0, 1]
                    .map(|axis| (ends(axis).fold(f64::INFINITY, f64::min) - 1e-9).ceil() as i32);
                let high = [0, 1].map(|axis| {
                    (ends(axis).fold(f64::NEG_INFINITY, f64::max) + 1e-9).floor() as i32
                });
                return (low, high);
            }
            Region::Under { curve } => {
                let ends = |axis: usize| curve.iter().map(move |p| p[axis]);
                let least = |axis| ends(axis).fold(f64::INFINITY, f64::min);
                let most = |axis| ends(axis).fold(f64::NEG_INFINITY, f64::max);
                ([least(0), 0.0], [most(0), most(1).max(0.0)])
            }
            Region::Less(whole, hole) => {
                // A rectangle taken off the whole of one side leaves a
                // smaller box: a form cut flat is as large as what is left.
                let (mut low, mut high) = whole.bounds();
                if let Region::Rect { low: from, high: to } = **hole {
                    let (from, to) = (from.map(|v| v.ceil() as i32), to.map(|v| v.floor() as i32));
                    for (axis, other) in [(0, 1), (1, 0)] {
                        if from[other] <= low[other] && to[other] >= high[other] {
                            if from[axis] <= low[axis] {
                                low[axis] = to[axis].clamp(low[axis], high[axis]);
                            }
                            if to[axis] >= high[axis] {
                                high[axis] = from[axis].clamp(low[axis], high[axis]);
                            }
                        }
                    }
                }
                return (low, high);
            }
            Region::Across { region, axis, twice, both } => {
                let (mut low, mut high) = region.bounds();
                // Kept and mirrored, it runs from its low edge to that
                // edge's image. Flipped, its two edges change places.
                let image = twice - if *both { low[*axis] } else { high[*axis] };
                (low[*axis], high[*axis]) =
                    if *both { (low[*axis], image) } else { (image, twice - low[*axis]) };
                return (low, high);
            }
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

        let oval = Region::Oval { centre: [0.0, 0.0], radii: [6.0, 2.0] };
        assert!(oval.holds([6.0, 0.0]) && oval.holds([0.0, 2.0]) && !oval.holds([5.0, 1.5]));
        assert_eq!(oval.bounds(), ([-6, -2], [6, 2]));

        let wedge = Region::Polygon(vec![[0, 0], [6, 0], [0, 4]]);
        assert!(wedge.holds([1.0, 1.0]) && wedge.holds([4.0, 1.0]) && !wedge.holds([4.0, 2.0]));
        assert_eq!(wedge.bounds(), ([0, 0], [6, 4]));
        assert_eq!(wedge.outline(), Some(vec![vec![[0, 0], [6, 0], [0, 4]]]));
        assert_eq!(oval.outline(), None, "a curve has no outline of straight edges");

        // A roof: up to 4 at the middle, down to 0 at 2 either side.
        let roof = Region::Under { curve: vec![[-2.0, 0.0], [0.0, 4.0], [2.0, 0.0]] };
        assert!(roof.holds([0.0, 4.0]) && roof.holds([1.0, 2.0]) && roof.holds([-2.0, 0.0]));
        assert!(!roof.holds([1.0, 2.1]) && !roof.holds([0.0, -0.1]) && !roof.holds([2.1, 0.0]));
        assert_eq!(roof.bounds(), ([-2, 0], [2, 4]));

        // The roof's left half kept and mirrored is the roof; flipped about
        // a line further right, it stands as far the other side of that line.
        let across =
            |twice, both| Region::Across { region: Box::new(roof.clone()), axis: 0, twice, both };
        let (mirrored, flipped) = (across(0, true), across(6, false));
        assert!(mirrored.holds([1.0, 2.0]) && !mirrored.holds([1.0, 2.1]));
        assert_eq!(mirrored.bounds(), roof.bounds());
        assert!(
            flipped.holds([6.0, 4.0]) && flipped.holds([8.0, 0.0]) && !flipped.holds([0.0, 1.0])
        );
        assert_eq!(flipped.bounds(), ([4, 0], [8, 4]));

        let rect = Region::Rect { low: [-1.5, 0.0], high: [2.0, 3.0] };
        assert!(rect.holds([2.0, 3.0]) && rect.holds([-1.5, 1.0]) && !rect.holds([2.1, 1.0]));
        assert_eq!(rect.bounds(), ([-2, 0], [2, 3]));
    }
}
