//! The pyramid: slopes from a base on the ground up to an apex. Its base
//! is a rectangle, a circle or a triangle.
//!
//! **On a rectangle** it is built by the numbered cuts of
//! [`crate::numbered`]: each axis is cut and each cut numbered, a rule
//! says from a corner's three numbers whether it is in the pyramid, and
//! each box of the cuts gets the brick whose corners are its corners in
//! the pyramid. It is exact, because the game has the brick for each part
//! of it. A slope is a ramp. A ridge, where two slopes meet, is a hip: a
//! brick with a whole foot and one corner of its top, which is a quarter
//! of a pyramid. A pyramid whose base has an even size both ways is four
//! hips and nothing else. One with an odd size has its apex over the
//! middle of a cell, so its top is one microbrick wide that way: a ramp
//! then stands between each pair of hips, and a column under the top where
//! both sizes are odd. A hollow one is the pyramid less the same pyramid
//! moved down, from the same cuts.
//!
//! **On a circle** (a cone) it is circles of lessening radius, one on
//! another, a microbrick high each: the way a cone is built in the game.
//! No brick is round, and a slope that turns all the way round has no
//! brick either, so its side is steps (see `stacked`).
//!
//! **On a triangle** it cannot be exact: its rear ridges run at an angle
//! no brick has. It is fitted, in upright slices (see `sliced`).

use super::{form, Handle, Kind, Note};
use crate::merge::LONGEST;
use crate::numbered::{self, mirrored, Cut};
use crate::region::Region;
use crate::solid::{Slab, Solid};

const KINDS: &[&str] = &["square", "circle", "triangle"];
const CIRCLE: i64 = 1;
const TRIANGLE: i64 = 2;

const SIZE: Kind = Kind::Whole { min: 2, max: LONGEST as i64 };

form! {
    /// A pyramid on a rectangle, a circle or a triangle.
    Pyramid, "pyramid" {
        /// The shape of its base.
        kind: Kind::Choice(KINDS) => 0,
        /// Its base's size along x, in microbricks.
        width: SIZE => 24,
        /// Its base's size along y. A triangle's follows from its width.
        depth: SIZE => 24,
        /// Its height.
        height: Kind::Whole { min: 1, max: LONGEST as i64 } => 16,
        /// Whether it is only its surface, open underneath.
        hollow: Kind::Flag => 0,
    }
}

/// How many points a slice's curve is given for each microbrick along it.
const POINTS: f64 = 4.0;
/// How far apart in height two slices may be and still be laid as one.
/// More makes the sides smoother and of fewer, deeper bricks, and moves
/// them further from the true surface.
const ALIKE: f64 = 0.5;
/// A level of a cone with a radius less than this is given its corners,
/// and not laid by the rule for circles.
const SMALL: f64 = 3.0;
/// The wall of a hollow pyramid on a circle or a triangle, in microbricks.
const WALL: f64 = 2.0;
/// The least a hollow pyramid on a circle or a triangle can be across,
/// and high: room for its wall and a space inside.
const HOLLOW_ACROSS: i64 = 12;
const HOLLOW_HIGH: i64 = 6;

/// Whole numbers evenly spaced from 0 to `reach`, numbered 0 to `count`.
fn spaced(reach: i64, count: i64) -> Vec<Cut> {
    // Each to the nearest microbrick: exact where `count` divides `reach`.
    (0..=count).map(|n| (((2 * n * reach + count) / (2 * count)) as i32, n as i32)).collect()
}

impl Pyramid {
    /// The lengths a pyramid on a rectangle is cut into steps along: half
    /// of each side of its base, and its height.
    fn stepped(&self) -> [i64; 3] {
        [self.width / 2, self.depth / 2, self.height]
    }

    /// How many steps the pyramid is cut into from its edge to its apex.
    /// A solid one is one step. A hollow one is as many as fit whole
    /// microbricks along every axis, and its wall is one step thick: the
    /// thinnest wall whose faces are the outside's faces moved in.
    fn steps(&self) -> i64 {
        match self.hollow {
            0 => 1,
            _ => self.stepped().into_iter().fold(0, crate::gcd),
        }
    }

    /// Holds the sizes to what can be built, and says what was changed.
    ///
    /// A hollow pyramid's wall is whole steps of its slope, and sizes with
    /// no step in common have only the one step, which leaves no room
    /// inside. The outside cannot be kept and the inside made smaller: a
    /// slope with one step is one brick from edge to apex, solid under all
    /// of it. So the nearest sizes that share a step are built. A hollow
    /// cone too small for a wall and a space inside is made large enough.
    pub fn settle(&mut self) -> Vec<Note> {
        if self.kind == TRIANGLE {
            // Three equal sides: as far along y as that makes it.
            self.depth = ((self.width as f64 * 3f64.sqrt() / 2.0).round() as i64).max(2);
        }
        if self.hollow == 0 {
            return Vec::new();
        }
        let asked = *self;
        let roomy = |sliced: &Pyramid| {
            sliced.width.min(sliced.depth) >= HOLLOW_ACROSS && sliced.height >= HOLLOW_HIGH
        };
        let key = match (self.kind, self.steps()) {
            (CIRCLE | TRIANGLE, _) if roomy(self) => return Vec::new(),
            (CIRCLE | TRIANGLE, _) => {
                self.width = self.width.max(HOLLOW_ACROSS);
                self.depth = self.depth.max(HOLLOW_ACROSS);
                self.height = self.height.max(HOLLOW_HIGH);
                "pyramid.cone_small"
            }
            (_, 1) => {
                // The nearest lengths that share a divisor, within what
                // the settings allow. An odd size is a microbrick more
                // than twice its half, and keeps it.
                let (stepped, most) = (self.stepped(), LONGEST as i64);
                let room = [(most - self.width % 2) / 2, (most - self.depth % 2) / 2, most];
                let near = |by: i64| -> [i64; 3] {
                    std::array::from_fn(|k| {
                        ((stepped[k] + by / 2) / by).clamp(1, room[k] / by) * by
                    })
                };
                let changed =
                    |to: &[i64; 3]| (0..3).map(|k| (to[k] - stepped[k]).abs()).sum::<i64>();
                let to = [2, 3, 5, 7].map(near).into_iter().min_by_key(changed).expect("four");
                self.width = 2 * to[0] + self.width % 2;
                self.depth = 2 * to[1] + self.depth % 2;
                self.height = to[2];
                "pyramid.hollow_steps"
            }
            _ => return Vec::new(),
        };
        let values = vec![
            ("asked_width", asked.width),
            ("asked_depth", asked.depth),
            ("asked_height", asked.height),
            ("width", self.width),
            ("depth", self.depth),
            ("height", self.height),
        ];
        vec![Note { key, values }]
    }

    /// It has no stretch to take away.
    pub fn unstretched(&self) -> Option<Pyramid> {
        None
    }

    /// A dot on each side of the base and one on the apex. Each side's dot
    /// moves its own side and leaves the opposite side where it is. With
    /// Shift, a side's dot makes the base square, as long both ways as it
    /// is along the dot's axis, and grows it about its middle; the apex's
    /// dot changes all three sizes by as much.
    pub fn handles(&self) -> Vec<Handle> {
        // Each size's place in the table, with what Shift adds to it.
        const BASE: &[(usize, i64)] = &[(1, 2), (2, 2)];
        const EVEN: &[(usize, i64)] = &[(1, 2), (2, 2), (3, 2)];
        let side = |axis: usize, high| Handle {
            even: BASE,
            alike: [&[2], &[1]][axis],
            ..Handle::new(axis + 1, axis, high)
        };
        let apex = Handle { even: EVEN, ..Handle::new(3, 2, true) };
        let sides = [side(0, false), side(0, true), side(1, false), side(1, true), apex];
        // A triangle has no dots along y: its reach there follows its width.
        sides.into_iter().filter(|side| self.kind != TRIANGLE || side.axis != 1).collect()
    }

    /// A pyramid on a circle: circles one on another, each as wide as the
    /// cone is at its foot.
    ///
    /// Every circle is as high as the next, which the eye checks before
    /// anything else: as few microbricks high as let each circle be
    /// narrower than the one under it. A height that is no whole number
    /// of those has what is left over in its lowest circle, where it
    /// reads as a base.
    fn stacked(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = [self.width, self.depth];
        let centre = size.map(|size| (size % 2) as f64 / 2.0);
        let half = (self.width.min(self.depth) / 2).max(1);
        let each = (self.height + half - 1) / half;
        let (count, over) = (self.height / each, self.height % each);
        let level = |level: i64| {
            // Where the circle begins and ends: the lowest from the ground.
            let from = if level == 0 { 0 } else { over + level * each };
            let to = over + (level + 1) * each;
            let share = 1.0 - from as f64 / self.height as f64;
            // Whole microbricks from the middle, so that every circle is
            // laid alike in all its quarters. The top is never nothing.
            let radii: [f64; 2] = std::array::from_fn(|a| {
                ((size[a] / 2) as f64 * share).round().max(1.0) + centre[a]
            });
            let disc = |less: f64| Region::Oval { centre, radii: radii.map(|r| r - less) };
            // Hollow, a circle is a ring while there is room inside it.
            let ring = self.hollow != 0 && radii[0].min(radii[1]) - WALL >= 1.0;
            let region = match ring {
                true => Region::Less(Box::new(disc(0.0)), Box::new(disc(WALL))),
                // The rule for circles lays one this small as a square.
                // Among the round levels under it that reads as a mistake,
                // so it is given its corners here: its box with a
                // microbrick cut off each.
                false if radii[0].min(radii[1]) < SMALL => {
                    let [[x, y], [u, v]] =
                        [-1.0, 1.0].map(|way| [0, 1].map(|a| (centre[a] + way * radii[a]) as i32));
                    let mut corners = vec![
                        [x + 1, y], [u - 1, y], [u, y + 1], [u, v - 1],
                        [u - 1, v], [x + 1, v], [x, v - 1], [x, y + 1],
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

    /// How high a pyramid on a triangle is over a place of the ground, and
    /// below the ground outside its base. The triangle has one side along
    /// x at the low edge, and its apex over the point a third of the way
    /// to the far corner: the pyramid is under the slope over that side,
    /// and under the two others.
    fn height(&self, at: [f64; 2]) -> f64 {
        let (wide, deep) = (self.width as f64, self.depth as f64);
        // From the middle along x, and from the low edge along y.
        let x = at[0] - (self.width % 2) as f64 / 2.0;
        let y = at[1] + (self.depth / 2) as f64;
        let (back, sides) = (3.0 * y / deep, 1.5 * (1.0 - 2.0 * x.abs() / wide - y / deep));
        self.height as f64 * back.min(sides)
    }

    /// A pyramid on a triangle, as slices that stand upright.
    ///
    /// A slice is the room under a curve, which is what an arch is, and is
    /// laid on the lattice by the same rule: whole ramps of the pyramid's
    /// own slope, joined where they are alike.
    ///
    /// A slice shows the slope truly only where the slope runs along it.
    /// So each cell of the ground goes to the slices that run the way the
    /// surface slopes more over it: the parts that slope towards x are
    /// slices deep along y, and the parts that slope towards y are slices
    /// deep along x.
    ///
    /// Slices next to each other whose surfaces are within [`ALIKE`] of
    /// each other are laid as one, as deep as all of them, which is what
    /// makes the sides broad ramps and not a rib to each microbrick.
    fn sliced(&self, colour: [u8; 4]) -> Vec<Slab> {
        let size = [self.width, self.depth];
        let low = size.map(|size| -(size / 2) as i32);
        // Its two halves along x are alike. Along y they are not.
        let alike = [true, false];
        // How far down the hollow's surface is from the outside's: a wall
        // [`WALL`] thick at the foot.
        let wall = WALL * 2.0 * self.height as f64 / size[0].min(size[1]) as f64;
        let mut slabs = Vec::new();
        // `deep` is the axis the slices are deep along, `across` the one
        // they show the slope along.
        for (deep, across) in [(1, 0), (0, 1)] {
            // A place of the ground from where it is across and along.
            let place = |at: f64, row: f64| if deep == 1 { [at, row] } else { [row, at] };
            let surface = |at: f64, row: f64, sunk: f64| self.height(place(at, row)) - sunk;
            // Whether the slope over a cell runs more along `across`.
            // Where it runs as much both ways, the slices deep along y
            // take the cell.
            let ours = |cell: i32, row: f64| {
                let (at, by) = (cell as f64 + 0.5, 0.25);
                let run = (surface(at + by, row, 0.0) - surface(at - by, row, 0.0)).abs();
                let rise = (surface(at, row + by, 0.0) - surface(at, row - by, 0.0)).abs();
                let touched =
                    [0.0, 0.5, 1.0].iter().any(|d| surface(cell as f64 + d, row, 0.0) > 0.0);
                touched && if deep == 1 { run >= rise } else { run > rise }
            };
            // Where the halves across are alike, the low half is laid and
            // the high half is its image, so that both are laid the same.
            let twice = (size[across] % 2) as i32;
            let end = if alike[across] { twice } else { low[across] + size[across] as i32 };
            // The stretches of a row's cells that are these slices'.
            let runs = |row: f64| -> Vec<(i32, i32)> {
                let mut runs: Vec<(i32, i32)> = Vec::new();
                for cell in (low[across]..end).filter(|cell| ours(*cell, row)) {
                    match runs.last_mut().filter(|run| run.1 == cell) {
                        Some(run) => run.1 += 1,
                        None => runs.push((cell, cell + 1)),
                    }
                }
                runs
            };
            // Whether two rows' surfaces are near enough to be one slice.
            let near = |runs: &[(i32, i32)], a: f64, b: f64| {
                let cells = runs.iter().flat_map(|run| run.0..=run.1);
                cells
                    .map(|at| (surface(at as f64, a, 0.0) - surface(at as f64, b, 0.0)).abs())
                    .all(|apart| apart <= ALIKE)
            };
            // The room under a surface over a stretch, where it is above
            // the ground: its ends are upright, or where it meets the
            // ground.
            let under = |run: (i32, i32), row: f64, sunk: f64| -> Option<Region> {
                let count = (run.1 - run.0) as usize * POINTS as usize;
                let at = |k: usize| run.0 as f64 + k as f64 / POINTS;
                let mut curve: Vec<[f64; 2]> = Vec::new();
                for k in 0..=count {
                    let (here, high) = (at(k), surface(at(k), row, sunk));
                    let before = k.checked_sub(1).map(|k| (at(k), surface(at(k), row, sunk)));
                    // Where the surface crosses the ground between two points.
                    if let Some((was, low)) = before.filter(|(_, low)| (*low > 0.0) != (high > 0.0))
                    {
                        curve.push([was + (here - was) * low / (low - high), 0.0]);
                    }
                    if high > 0.0 {
                        curve.push([here, high]);
                    }
                }
                (curve.len() > 1).then_some(Region::Under { curve })
            };
            // The rows, as how far each is from the low edge, or where the
            // halves along the depth are alike, from the middle outward.
            let (rows, first) = match alike[deep] {
                true => (size[deep] as i32 - size[deep] as i32 / 2, 0),
                false => (size[deep] as i32, low[deep]),
            };
            let mut from = 0;
            while from < rows {
                let middle = |row: i32| (first + row) as f64 + 0.5;
                let stretches = runs(middle(from));
                // As many rows as are alike, as one slice.
                let mut to = from + 1;
                while to < rows
                    && runs(middle(to)) == stretches
                    && near(&stretches, middle(from), middle(to))
                {
                    to += 1;
                }
                // The slice's surface is that of its middle.
                let row = (first + from) as f64 + (to - from) as f64 / 2.0;
                // The rows it is deep along, and where the halves are
                // alike, the rows of its image: one slab if they touch.
                let image = (size[deep] % 2) as i32;
                let depths = match (alike[deep], from) {
                    (false, _) => vec![(first + from, first + to)],
                    (true, 0) => vec![(image - to, to)],
                    (true, _) => vec![(from, to), (image - to, image - from)],
                };
                for run in stretches {
                    let Some(mut region) = under(run, row, 0.0) else { continue };
                    if let Some(hollow) = under(run, row, wall).filter(|_| self.hollow != 0) {
                        region = Region::Less(Box::new(region), Box::new(hollow));
                    }
                    if alike[across] {
                        region =
                            Region::Across { region: Box::new(region), axis: 0, twice, both: true };
                    }
                    for &(from, to) in &depths {
                        slabs.push(Slab { region: region.clone(), axis: deep, from, to, colour });
                    }
                }
                from = to;
            }
        }
        slabs
    }

    /// The pyramid's bricks: centred on the origin in x and y (an odd size
    /// is centred on the middle of a cell), its base on the ground.
    pub fn solid(&self, colour: [u8; 4]) -> Solid {
        match self.kind {
            CIRCLE => return Solid::of(self.stacked(colour)),
            TRIANGLE => return Solid::of(self.sliced(colour)),
            _ => {}
        }
        let steps = self.steps();
        let (wide, deep, high) = (self.width / 2, self.depth / 2, self.height);
        let top = steps as i32;
        // Whether a corner is in the pyramid, from its three numbers: how
        // many steps it is out from the middle along x and along y, and
        // how many up. It is as high at a place as the nearer edge is far
        // in.
        let holds = |n: [i32; 3]| n[2] <= top - n[0].max(n[1]);
        let cuts = |size: i64, reach: i64| mirrored(size, &spaced(reach, steps));
        let (x, y, z) = (cuts(self.width, wide), cuts(self.depth, deep), spaced(high, steps));
        // How far over the surface a corner is: out of the pyramid, in its
        // wall, or in the hollow, which is the pyramid moved down a step.
        let over = |n: [i32; 3]| match (holds(n), holds([n[0], n[1], n[2] + 1])) {
            (false, _) => 1,
            (true, false) => 0,
            (true, true) => -1,
        };
        let hollow = (self.hollow != 0 && steps > 1).then_some(1);
        Solid { slabs: Vec::new(), bricks: numbered::bricks([&x, &y, &z], over, hollow, colour) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::{shape, Kind as Shape};
    use crate::Brick;

    fn bricks(pyramid: Pyramid) -> Vec<Brick> {
        crate::solid::build(&pyramid.solid([1, 2, 3, 255]))
    }

    fn square(width: i64, depth: i64, height: i64) -> Pyramid {
        Pyramid { width, depth, height, ..Pyramid::default() }
    }

    fn cone(width: i64, depth: i64, height: i64) -> Pyramid {
        Pyramid { kind: CIRCLE, ..square(width, depth, height) }
    }

    fn kinds(bricks: &[Brick]) -> Vec<Shape> {
        let mut kinds: Vec<Shape> = bricks.iter().map(|b| shape(b.shape).unwrap().kind).collect();
        kinds.sort_by_key(|kind| *kind as u8);
        kinds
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

    #[test]
    fn an_even_pyramid_is_four_hips_and_an_odd_one_has_ramps_and_a_column() {
        use Shape::{Cube, Hip, Ramp};
        assert_eq!(kinds(&bricks(square(24, 16, 10))), [Hip; 4]);
        assert_eq!(kinds(&bricks(square(25, 16, 10))), [Ramp, Ramp, Hip, Hip, Hip, Hip]);
        assert_eq!(
            kinds(&bricks(square(25, 17, 10))),
            [Cube, Ramp, Ramp, Ramp, Ramp, Hip, Hip, Hip, Hip]
        );
        // Its base is as large as asked, and it is as high.
        for (width, depth, height) in [(24, 16, 10), (25, 17, 7), (2, 3, 1)] {
            {
                let made = bricks(square(width, depth, height));
                let ends = |axis: usize| {
                    let low = made.iter().map(|b| b.min[axis]).min().unwrap();
                    (low, made.iter().map(|b| b.max()[axis]).max().unwrap() - low)
                };
                assert_eq!(
                    (ends(0), ends(1)),
                    ((-(width / 2) as i32, width as i32), (-(depth / 2) as i32, depth as i32))
                );
                assert_eq!(ends(2), (0, height as i32));
            }
        }
    }

    /// A pyramid's volume is a third of its base times its height, and a
    /// hollow one is that less the pyramid inside its wall.
    #[test]
    fn a_pyramid_has_a_third_of_its_boxes_volume_and_a_hollow_one_less() {
        assert!((volume(&bricks(square(24, 16, 12))) - 24.0 * 16.0 * 12.0 / 3.0).abs() < 1e-9);
        // Halves of 12 and 8 and a height of 12 share 4 steps, so the wall
        // is a quarter of each: the hollow is a pyramid 18 by 12 and 9 high.
        let mut hollow = Pyramid { hollow: 1, ..square(24, 16, 12) };
        assert!(hollow.settle().is_empty());
        let made = bricks(hollow);
        assert!((volume(&made) - (24.0 * 16.0 * 12.0 - 18.0 * 12.0 * 9.0) / 3.0).abs() < 1e-9);
        assert!(mirrors(&made, 0) && mirrors(&made, 1));
        // The slopes are whole ramps from ridge to ridge, the ridges hips,
        // and under each hip of the wall is the inner corner that fits it.
        let count = |kind: Shape| kinds(&made).iter().filter(|k| **k == kind).count();
        assert_eq!((count(Shape::Hip), count(Shape::Inner), count(Shape::Cube)), (16, 12, 0));
        assert_eq!(count(Shape::Ramp), made.len() - 28);
        assert!(made.len() <= 28 + 4 * 7, "{} bricks", made.len());
        // An odd one keeps its strip through the middle.
        let odd = bricks(Pyramid { hollow: 1, ..square(25, 17, 12) });
        let inside = (24.0 * 16.0 * 12.0 - 18.0 * 12.0 * 9.0) / 3.0;
        let strips = (24.0 * 12.0 - 18.0 * 9.0) / 2.0 + (16.0 * 12.0 - 12.0 * 9.0) / 2.0 + 3.0;
        assert!((volume(&odd) - inside - strips).abs() < 1e-9);
    }

    /// Sizes with no step in common are built as the nearest sizes that
    /// have one, still hollow, and the note says so.
    #[test]
    fn a_hollow_pyramid_with_no_common_step_is_built_at_the_nearest_sizes() {
        let mut made = Pyramid { hollow: 1, ..square(24, 18, 7) };
        let notes = made.settle();
        assert_eq!(notes[0].key, "pyramid.hollow_steps");
        assert_eq!((made.hollow, made.width, made.depth, made.height), (1, 24, 18, 6));
        assert!(made.settle().is_empty(), "what was built can be built");
        let hollow = bricks(made);
        assert!(volume(&hollow) < volume(&bricks(Pyramid { hollow: 0, ..made })));
        // Whatever is asked, what is built is hollow and within the limits.
        for (width, depth, height) in
            [(2, 2, 1), (3, 2, 1), (4000, 3999, 3989), (26, 24, 16), (14, 22, 9)]
        {
            let mut made = Pyramid { hollow: 1, ..square(width, depth, height) };
            made.settle();
            assert!(made.hollow == 1 && made.steps() > 1, "{width} by {depth} by {height}");
            assert!(made.width <= 4000 && made.depth <= 4000 && made.height <= 4000);
        }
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
        // Hollow, it is open underneath: nothing stands on its middle.
        let mut hollow = Pyramid { hollow: 1, ..cone(48, 48, 32) };
        assert!(hollow.settle().is_empty());
        let built = bricks(hollow);
        assert!(volume(&built) < 0.5 * volume(&bricks(cone(48, 48, 32))));
        assert!(mirrors(&built, 0) && mirrors(&built, 1));
        assert!(!built.iter().any(|b| b.min[2] == 0 && b.min[0] == 0 && b.min[1] == 0));
        // A pyramid on a triangle has equal sides, is its own mirror image
        // along x, and holds about a third of its prism.
        let mut three = Pyramid { kind: TRIANGLE, ..square(48, 2, 30) };
        assert!(three.settle().is_empty());
        assert_eq!(three.depth, 42);
        let built = bricks(three);
        let share = volume(&built) / (48.0 * 42.0 * 30.0 / 6.0);
        assert!(mirrors(&built, 0) && (0.9..1.15).contains(&share), "{share}");
        // Too small to be hollow, it is made large enough, and said.
        let mut small = Pyramid { hollow: 1, ..cone(8, 8, 3) };
        assert_eq!(small.settle()[0].key, "pyramid.cone_small");
        assert_eq!((small.width, small.depth, small.height), (12, 12, 6));
    }
}
