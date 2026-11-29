# From a form to its bricks

Every form becomes bricks by the same path. A form first describes its solid exactly, as geometry. The solid is then laid on the grid of microbricks once, by one rule. Last, bricks that can be one brick are joined. Because there is one path, a fault in an outline is fixed in one place and every form gains.

```
form's parameters → slabs (exact) → cells and ramps (one rule) → bricks → joined bricks
```

The pictures on this page are drawn by Brickwright itself, in hidden mode (`--hidden --screenshot`, see [usage.md](usage.md)). Each form's picture gives the `--scene` that makes it.

## The grid and the brick shapes

Every brick stands on a grid whose step is one microbrick, the smallest step of Brickadia's grid. A point whose three coordinates are whole numbers of microbricks is a **lattice point**.

A brick is a box with a shape cut from it ([core/src/brick.rs](../core/src/brick.rs)). The box is given by its low corner and its size along x, y and z, all whole numbers of microbricks, so its eight corners are lattice points. For example, a box at (0, 0, 0) that is 6 by 2 by 3 has its high corner at (6, 2, 3). The shape is one of nine kinds, and each kind is one of the game's micro wedge bricks.

### The nine brick shapes

To describe a shape, take its box as the unit cube, where x, y and z each run from 0 to 1. The column "Solid" is the rule that a point of that cube meets when it is inside the shape, in the pose the game makes the brick in. Each picture shows the shape in yellow inside a grey outline of its box. The ramp is drawn lying down, with z in place of y in its rule, so that its slope faces up as a roof's does. The game's names for the bricks are in [app/src/export/mod.rs](../app/src/export/mod.rs).

| | Shape | Game brick | Solid | Corners held | Share of box | Poses |
|---|---|---|---|---|---|---|
| <img src="images/shape-cube.png" width="72" alt="A cube filling its box"> | Cube | `PB_DefaultMicroBrick` | all of it | 8 | 1 | 1 |
| <img src="images/shape-ramp.png" width="72" alt="A ramp lying in its box, its slope running from the top of one side down to the foot of the other"> | Ramp | `PB_DefaultMicroWedge` | $`x + y \le 1`$ | 6 | 1/2 | 12 |
| <img src="images/shape-tetrahedron.png" width="72" alt="A small three-sided pyramid in one corner of its box"> | Tetrahedron | `PB_DefaultMicroWedgeTriangleCorner` | $`x + y + z \le 1`$ | 4 | 1/6 | 8 |
| <img src="images/shape-cut-cube.png" width="72" alt="A box with one corner cut off by a triangular face"> | Cut cube | `PB_DefaultMicroWedgeOuterCorner` | $`x + y + z \le 2`$ | 7 | 5/6 | 8 |
| <img src="images/shape-hip.png" width="72" alt="A quarter of a square pyramid: a whole square floor rising to a point over one corner"> | Hip | `PB_DefaultMicroWedgeCorner` | $`\max(x, y) \le 1 - z`$ | 5 | 1/3 | 24 |
| <img src="images/shape-inner-corner.png" width="72" alt="A box with a valley cut into its top, where two slopes meet"> | Inner corner | `PB_DefaultMicroWedgeInnerCorner` | $`\min(x, y) + z \le 1`$ | 7 | 2/3 | 24 |
| <img src="images/shape-half-outer-corner.png" width="72" alt="A triangular floor rising to a top edge along its long side"> | Half outer corner | `PB_DefaultMicroWedgeHalfOuterCorner` | $`x + y \le 1,\ z \le x + y`$ | 5 | 1/3 | 24 |
| <img src="images/shape-half-inner-corner.png" width="72" alt="A triangular floor rising to a point over one end of its long side"> | Half inner corner | `PB_DefaultMicroWedgeHalfInnerCorner` | $`x + y \le 1,\ z \le y`$ | 4 | 1/6 | 12 |
| <img src="images/shape-half-inner-corner-inv.png" width="72" alt="The half inner corner's mirror image, rising to a point over the other end of its long side"> | Its mirror image | `PB_DefaultMicroWedgeHalfInnerCornerInverted` | $`x + y \le 1,\ z \le x`$ | 4 | 1/6 | 12 |

Each rule is a test on a point's coordinates. The ramp's rule $`x + y \le 1`$ says that a point is inside when its distance from the side $`x = 0`$ plus its distance from the side $`y = 0`$ is at most one box width. That cuts the box in half along a diagonal plane, which leaves a wedge. The tetrahedron's rule adds a third distance, so only the corner at the origin passes: a small three-sided pyramid with a sixth of the box. The hip is a quarter of a square pyramid. It is the piece at the corner of a hipped roof, where two slopes meet along a ridge, and its rule says that the point must be under both slopes.

The share of the box is worked out from the shape's faces (`Shape::volume6` in [core/src/shape.rs](../core/src/shape.rs)), and the test `every_shape_is_closed_and_faces_outward` checks it for every shape.

"Poses" is the number of different ways the shape can sit in its box when the box is turned in any of the 24 ways a cube can be turned. A cube looks the same every way, so it has one pose. A ramp has 12, because its sloped face can face any of the cube's 12 edges. The last kind is the mirror image of the half inner corner, which no turn gives, so the game has a brick of its own for it. Across all nine kinds there are 125 poses, and the test `each_kind_has_its_poses` counts them.

### A shape is a set of corners

Brickwright describes a shape by which of its box's eight corners it holds. Every shape but one is the convex hull of the corners it holds. The convex hull of some points is the solid that shrink-wrap stretched round them would enclose: the smallest solid with no dents that holds them all. So once the corners are known, the whole shape is known.

Eight corners, each held or not, fit in one byte, with one bit for each corner. This byte is the shape's **corner mask**. Corner $`(x, y, z)`$, where each of $`x`$, $`y`$ and $`z`$ is 0 or 1, is bit number $`x + 2y + 4z`$. So corner 0 is the low corner $`(0,0,0)`$, and corner 7 is the high corner $`(1,1,1)`$. For example, the tetrahedron holds corners 0, 1, 2 and 4, which are $`(0,0,0)`$, $`(1,0,0)`$, $`(0,1,0)`$ and $`(0,0,1)`$. Bits 0, 1, 2 and 4 set give the binary number 00010111, which is 0x17 in hexadecimal. These are the first rows of `CANONICAL` in [core/src/shape.rs](../core/src/shape.rs), which lists each kind once, in the pose the game makes it in:

```rust
const CANONICAL: [(Kind, Mask); 9] = [
    (Kind::Cube, 0xff),
    (Kind::Ramp, 0x77),
    (Kind::Tet, 0x17),
    (Kind::Cut, 0x7f),
```

The cube holds every corner, so its mask is 0xff. The ramp lacks corners 3 and 7, which are $`(1,1,0)`$ and $`(1,1,1)`$, the two ends of one edge.

Stretching a box moves its corners and nothing else, so one mask describes a ramp one microbrick long or forty. Turning a brick moves each corner to another corner, so a brick is turned by moving the bits of its mask, with no geometry (`Orientation::mask`). A mirror image moves each corner to the one across the box from it (`Brick::across` in [core/src/brick.rs](../core/src/brick.rs)). What a mask means is found in one table of all 256 masks, built once (`shape`). A mask that is no shape, such as the four corners of one side, has no entry in that table, and a raw brick file that holds one is refused.

Every face of every shape is a triangle or a four-sided face whose points are corners of the box, because a plane holds at most four corners of a cube. So a face is stored as four corner numbers, and the renderer needs no mesh for each shape (see [renderer.md](renderer.md)).

Whether a point is inside a shape is decided exactly (`Shape::holds`). The shape's corners are scaled to the box's size, and the point is inside when it lies behind every face of the shape or on one. All of this is done in whole numbers, so a point that lies exactly on a sloped face gets the same answer every time, with no rounding to tip it one way or the other.

### The inner corner

<img src="images/shape-inner-corner.png" width="160" alt="The inner corner in the outline of its box: a box whose top is cut into a valley, two slopes meeting along a line from the top of one corner down to the foot of the opposite corner">

The inner corner is the one shape that is not the convex hull of its corners. It is a box with a hip taken out of it: a valley where two slopes meet, as in the corner of a room under a sloping roof. It touches seven corners, the same seven that a cut cube touches, so its corners alone cannot tell the two apart.

Its mask is therefore written another way: it is the three corners that the missing hip does not touch. The game's own inner corner is 0x07, which is corners 0, 1 and 2. The hip taken out of it holds the whole top side and the corner $`(1,1,0)`$ under it, which are corners 3 to 7. A convex hull with room inside it has at least four corners, so no other shape has a mask of three corners, and the mask still names one shape. Turning and mirroring still work by moving the bits, because the missing hip turns with the brick.

The inner corner is also two ramps that overlap, $`x + z \le 1`$ and $`y + z \le 1`$: a point is in the valley's solid when it is under either slope. `Shape::holds` tests a point against each of the two ramps.

### How the shapes fit together

Several shapes fill a box together with one other shape. A ramp and the ramp facing it fill a box. So do a tetrahedron and the cut cube that lacks the tetrahedron's corner, and so do a hip and an inner corner. `rest` in [core/src/shape.rs](../core/src/shape.rs) gives the shape that is the box less a given shape. The test `a_shape_and_the_rest_of_its_box_make_the_box` checks every such pair: their shares of the box add up to one, and no point of the box is in neither. A hollow pyramid uses this: where the hollow takes a shape out of a box of the wall, the brick laid in that box is the rest of it ([core/src/numbered.rs](../core/src/numbered.rs)).

Some sets of corners are no single brick's. Where a surface dips to the bottom of a valley inside a box, the corners in the solid can be the four of the bottom and two of the top that are across from each other. `pieces` in the same file then gives two bricks that hold those corners between them and meet only along an edge or a face. The revolve below fills its boxes this way.

### Naming a brick for the game

The game names a brick by its asset, its size, and one of its 24 orientations (`ORIENTATIONS` in [core/src/shape.rs](../core/src/shape.rs)). The table of shapes is built by turning each kind's own pose by each of the 24 orientations, so every one of the 125 poses comes with the orientation that makes it from the game's brick. Where several orientations give the same pose, the most upright is kept, so a cube is always written upright. How the size and the place are written is in [export.md](export.md).

## A form describes slabs

A form is a set of plain numbers, such as a cube's three sizes. From them it describes its solid as slabs. A slab is a flat region with a depth. A floor is a rectangle one slab deep. A ring is a disc with a smaller disc taken out, as deep as the ring is tall.

The region is kept as geometry, in [core/src/region.rs](../core/src/region.rs):

```rust
pub enum Region {
    /// A rectangle along the axes, from its low corner to its high one.
    Rect { low: [f64; 2], high: [f64; 2] },
    /// A disc.
    Disc { centre: [f64; 2], radius: f64 },
```

A disc stretched along the axes is an oval, which is how a stretched circle is described. Another kind of region is the room under a curve and above the ground line, which is how an arch is described: the curve is the arch's head. A region can also be one region less another, which is how a ring, a hollow frame and the band of an arch are described. A hole's own edge belongs to the hole, so a slot one cell wide stays open.

A circle is a centre and a radius here, never a list of cells. Nothing is rounded until the next step, and it is rounded only once. That is what keeps a form symmetric.

Each form has its own file in [core/src/form/](../core/src/form/). A form reads nothing but its own parameters.

## One rule lays a region on the grid

Every brick's corners are on the grid, so a region's edge has to be moved onto it. [core/src/quantise.rs](../core/src/quantise.rs) does this for every form, in four steps.

1. **Sides.** Each side of each cell is in the region or out of it, judged at the side's middle. A cell is whole where three or four of its sides are in, or two opposite sides. It is a wedge where two sides that meet at a corner are in: the edge cuts the opposite corner off. Otherwise it is empty.
2. **Square corners.** A cell whose sides say "wedge" may be the square corner of the region, where the edge comes in level and leaves upright. Cutting it would bevel a corner that is square, so it is left whole or empty.
3. **Ramps.** Where an edge is nearer level than 45 degrees, step 1 would lay it as a level run, one wedge, and another level run. It is laid as one ramp stretched over the run instead. The same is done down a column for an edge nearer upright.

4. **Taut outlines.** The first three steps move each crossing of the edge to its nearest grid point on its own. On a curve that leaves small dents: a run of ramps 3, 2 and 3 cells long where the curve wants 3, 3 and 2, or a lone wedge beside a level cell at the top of a circle. The last step removes them, and is described below.

For example, a circle's top is nearly level, so it becomes a flat run with long ramps on either side. Its shoulders are at 45 degrees and become a row of wedges.

<img src="images/arch-face.png" width="640" alt="A round arch seen face on: its band is laid as upright rectangles on the legs and, round the curve, as ramps of several lengths and rectangles between them">

An arch 40 wide and 30 high seen face on (`--scene arch --view 90,5,0.9`). Its band is one region, laid on the grid by this rule.

The rule treats every direction alike, so a region that is its own mirror image comes out as its own mirror image.

### Pulling an outline taut

A dent is a corner of the outline that bends the other way from the corners either side of it, or a short run of such corners. [core/src/taut.rs](../core/src/taut.rs) walks each outline as a polygon and removes dents, smallest first, joining the corners either side with a straight edge. Most dents are one corner. Near the diagonal of a large circle they are two or three, where laying moved one crossing out and the next in.

Three limits keep this honest:

- **Less than one cell.** A corner is removed only if every corner the new edge passes over stays less than one microbrick from it. The distance is always measured to the outline as the first three steps laid it, so repeated passes cannot drift.
- **Square corners stay.** A right angle between two edges along the grid is a corner of the region itself, and is never removed. A staircase of whole cells stays a staircase.
- **Curves stay curved and straight edges stay straight.** A new edge may rise several cells over several cells. It is cut into ramps that each rise one cell, with the longer ramps together at the end that keeps the outline bending one way, which follows a curve more nearly than a straight edge does. On a long straight edge the same thing would show as a bend. The same thing happens, in small, all round a large circle. Ramps that each rise one cell have only the slopes 1 in 1, 1 in 2, 1 in 3 and so on, and their mirror images. Between two of those, a large circle's edge runs at slopes such as 2 in 3 for many microbricks, and one-cell ramps can only follow it by going steep and shallow by turns, which shows as an uneven outline. So the true edge is measured before an edge is cut: at the edge's two ends and beside the point where the ramps would stand furthest out. What the true edge bows by is how far its middle is from where the two ends say a straight edge would be, which leaves out however far laying moved the ends themselves. If it bows less than half as far as the ramps would, or the other way, the edge is left as one straight edge, and is laid as wedges of its own slope: a wedge 2 by 3 for a slope of 2 in 3. Small circles bow enough that most of their edges are still cut into ramps.
- **A wedge that does not fit is made of two gentler ones.** In a thin band, such as an arch 4 microbricks thick, the wedges of the band's two sides can want the same cell, and then at least one of them cannot be laid. Thin ramps along that edge would again go steep and shallow by turns. The edge is instead made of the two nearest slopes that have smaller numbers, one after the other: an edge 3 along and 4 up becomes 2 along and 3 up, then 1 along and 1 up. One step of each together is one step of the edge, so its ends stay where they are, and no lattice point lies between the two new edges and the old one, so nothing closer to it could be laid. The steeper or the shallower goes first, whichever bends the way the outline bends there. The thickest wedges are re-made first, since the others may fit once those are out of the way, and a new wedge that still does not fit is re-made the same way, down to ramps one cell thick, which always fit. Two edges re-made side by side can leave a gentle edge of one before a steeper edge of the next, on a side that should grow gentler. That shows as one corner bending against the corners either side of it, and the two edges at that corner then change places, which moves the corner by less than a microbrick and nothing else. Where a curve leaves the ground at a slant, as a catenary's foot does, the corner at the ground is a corner of the region and not part of the curve. It ends a run of dents as a corner bending the other way does, so the zigzag that laying leaves just above a foot is removed like any other, and the two corners nearest a foot are each put in order once, by the corners above them. The rule for an arch is that each side, the outer and the inner, is steepest at its feet and never steeper than the edge below it on the way up to the crown: the height of each side has a second derivative that is never above zero. The test `a_curved_arch_grows_gentler_from_its_feet_to_its_crown` checks that for every curved kind at 15 sizes.

The result for a disc is an outline that bends one way all the way round. The test `a_disc_is_laid_with_a_convex_outline` checks this for every radius from 2 to 60 microbricks in steps of a tenth, at three positions of the centre, and a ring's hole is checked the same way.

### Fewer, larger pieces

Two more things are done to the taut outline, and neither moves it.

**Wedges are joined.** A wedge brick can be any size. So ramps of one size that lie end to end on one straight line are one larger wedge with the same sloped face: three ramps 2 by 1 are one wedge 6 by 3, which also takes the place of the whole cells that stood under them. They are joined wherever the region is all of the larger wedge and no other edge needs any of its cells. On a thin ring a wedge is therefore never so deep that it would reach through the band. An edge is joined from both of its ends at once, so it is cut the same way whichever way it is walked.

**Whole cells are laid as rectangles, the largest first.** The largest rectangle that fits among the whole cells is taken, then the largest that fits in what is left, and so on. The search walks only the cells that are there, so a thin ring costs its own cells and not the empty square round it. After a rectangle is taken, what is left of the box it was found in is searched as four boxes: above it, below it, and either side. Searching all that is left as one each time would find the same rectangles nearly always, and take as many times longer as there are rectangles.

**A symmetric region is laid out symmetrically.** Where the whole cells are their own mirror image left to right, top to bottom, or across the diagonal, the rectangles are found on the part the rest is images of (a half, a quarter or an eighth) and then mirrored. A rectangle that touches the line it is mirrored in is one with its image. A circle's bricks are therefore the same in all eight directions, and an arch's the same left and right. A circle stretched one way would be symmetric left to right and top to bottom, but not across the diagonal, and is laid out so. This costs a few bricks: a ring of radius 30 and thickness 4 is 100 bricks laid out symmetrically, where it could be 84.

<img src="images/ring-from-above.png" width="640" alt="A ring seen from straight above: each eighth of it is laid in the same bricks as the others, mirrored">

A ring of radius 40, 8 thick and 4 deep, seen from straight above (`--scene circle:40x8x4 --view 0,89,0.75`).

That ring was 222 bricks before these steps, with the same outline. The test `joined_wedges_fill_what_the_ramps_filled` checks that a disc and several rings fill the same cells in the same way joined as unjoined, and `a_circle_is_laid_out_with_its_own_symmetry` that every brick of a circle has its image.

Where an outline touches itself, or a band is so thin that two ramps would need the same cell, this step leaves the pieces as they were.

## Straight-sided regions skip the rule

The rule above is for curves, where an edge has to be moved onto the grid. A region made only of straight edges between grid points is on the grid already. Putting it through the rule would treat each straight side as a curve and bend it in small ramps.

Such a region is described by its corners (`Region::Polygon` in [core/src/region.rs](../core/src/region.rs)) and cut into pieces as it stands: each sloped side becomes wedges of that side's own slope, end to end, and the rest rectangles. The faces of a pyramid on a triangle are described this way.

## Forms the game has the bricks for

A few forms need no laying at all, because the game has a brick for each of their parts. A pyramid is four flat slopes that meet along four ridges. A slope is a ramp. A ridge is a hip: a brick with a whole foot and one corner of its top, which is exactly a quarter of a pyramid. So a pyramid whose base has even sizes is four hips and nothing else, and one with an odd size has a ramp between each pair of hips and a column under its top ([core/src/form/pyramid.rs](../core/src/form/pyramid.rs)).

<img src="images/pyramid-even.png" width="400" alt="A pyramid of four bricks: four hips meeting at the top, one on each quarter of the base"> <img src="images/pyramid-odd.png" width="400" alt="A pyramid on a base of odd sizes: four hips, a long thin ramp between each pair of them, and a small column at the top">

Left, a pyramid 24 by 24 and 16 high (`--scene pyramid:square:24x24x16x0`), which is 4 bricks. Right, one 25 by 17 and 12 high (`--scene pyramid:square:25x17x12x0`), which is 9.

A pyramid can also be hollow: only its surface, open underneath. The hollow is a smaller pyramid whose slopes are the same slopes moved in, so the wall has the same thickness everywhere. For the wall to be whole bricks, the slope has to be walked in whole steps. A pyramid 24 by 24 and 16 high rises 16 over a run of 12 from edge to middle, which is 4 steps of 3 along and 4 up, since 4 is the largest number that divides 12, 12 and 16. The wall is one step thick. The steps are never more than 16: sizes of 402, 402 and 201 share 201, and 201 steps would be a staircase of ramps a microbrick long, slow to build and to draw. Such a pyramid is cut into 3 steps, the largest number up to 16 that divides 201. Sizes that share no step, such as a run of 12 and a height of 7, leave the hollow no room. They are passed over: the nearest sizes that do share a step are built, and the controls show those.

<img src="images/pyramid-hollow-under.png" width="640" alt="A hollow pyramid seen from below the ground: inside its rim of sloped bricks, the inner surface rises in slopes to a point, with a ridge brick along each corner">

A hollow pyramid 24 by 24 and 16 high, seen from underneath (`--scene pyramid:square:24x24x16x1 --view 35,-30,1`). The ground is drawn partly see-through from below.

A cone, and a pyramid on a triangle with three equal sides, are another matter. Neither can be built exactly, for a reason worth stating, because it decides how they look.

A brick's sloped face is flat and runs between corners of the brick's box. A ramp slopes along one axis. A surface that slopes along x and y at once can be flat only if it is built of corner bricks (a corner of a box, and a box less a corner) whose boxes have the proportions of that slope. A cone's slope turns all the way round, so no one proportion fits it. A triangle's three faces can each be given their proportion, but the two rear ridges where the faces meet then run at an angle that is no diagonal of any brick's box, and the bricks along them cannot be cut to it.

So a cone is built the way it is built by hand in the game ([core/src/form/cone.rs](../core/src/form/cone.rs)): circles of lessening radius, one on another, each laid as a Circle is. Its side is steps. Every circle is as high as the next, because the eye notices steps of uneven height at once: each is as few microbricks high as lets every circle be narrower than the one under it. A cone 48 across and 32 high has a radius of 24, so its circles are 2 high and there are 16 of them. A height that is no whole number of circles has what is left over in its lowest circle, where it reads as a base: at 31 high, that cone has 15 circles and the lowest is 3 high. The rule for circles lays a circle of radius 2 as a square, which among round circles reads as a mistake, so a circle that small is given its corners directly: its box with a microbrick cut off each corner. A cone 48 across and 32 high is 339 bricks.

<img src="images/cone.png" width="640" alt="A cone built as a stack of round layers of equal height, each a little narrower than the one under it">

A cone 48 across and 32 high (`--scene cone:48x48x32x0`).

A pyramid on a triangle has no such bricks: its faces lean at one angle and its ridges run at another, and no brick has either. So it is not built on one grid ([core/src/form/pyramid.rs](../core/src/form/pyramid.rs)). Each of its three faces stands on a grid of its own, tilted to lie in the face. On a grid that lies in a face, the face is a flat triangle between lattice points, which is exact. Its base is the pyramid's width, which is held to an even number so that the apex is over a lattice point, and it is a whole number of microbricks from base to apex up the slope. The three grids stand a third of a turn apart, and the faces' edges meet along the ridges and at the apex.

Two things follow. The slope's length is whole, so the height is the nearest to what was asked that it gives: a pyramid 48 wide asked to be 30 high has a slope of 33 and is 29.95 high. And the pyramid is a shell. Each face is two bricks, one each side of its middle line. Each is a corner piece that has its whole half of the face on the outside, is a microbrick thick at the foot of the middle line, and thins to nothing at the ridge and along the base. A face cut square at the ridge would stand out past the next face wherever two faces meet at less than a right angle. Without Hollow, a floor a microbrick thick closes the pyramid underneath, and the faces stand on it, so the floor's underside is the pyramid's foot. No triangle with three equal sides has all its corners on one lattice, so the floor cannot be one exact triangle on one grid. It is three triangles, one for each side, each on a level grid turned to lie along that side. Each has its own side exactly, and reaches in just past the middle of the base, to the first whole microbrick beyond it. Together they are the base with no gap, exactly along every face's edge. Past the middle they lie over each other by less than a microbrick, in one plane. Two surfaces in one plane would flicker as the view moves, so the renderer gives each part of a form a layer of its own (see [renderer.md](renderer.md)). Such a pyramid is 12 bricks on 6 grids; hollow, it is 6 bricks on 3.

<img src="images/pyramid-triangle.png" width="640" alt="A pyramid on a triangle: smooth flat faces, each split by a line from the apex to the middle of its base">

A hollow pyramid on a triangle with sides of 48, 30 high (`--scene pyramid:triangle:48x42x30`). Each face is two bricks, one each side of the line down its middle.

A form's parts on grids of their own are described in its solid (`Part` in [core/src/solid.rs](../core/src/solid.rs)): a frame set in the form's own, and what stands in it. The editor draws each as a set of its own, and export writes each as a grid of the game's (see [export.md](export.md)).

A form whose depth or colour changes keeps the outline it had. Its pieces are kept from the last time they were laid ([core/src/solid.rs](../core/src/solid.rs)), so only its bricks are made again.

Both pyramids are built by one small rule ([core/src/numbered.rs](../core/src/numbered.rs)). Each axis is cut at each step, and each cut is numbered: along x and y by how many steps it is in from the edge, along z by how many steps it is up. The cuts divide space into boxes. A corner of a box is in the pyramid when its number along z is no more than the lesser of its numbers along x and y, which says that the pyramid is as high at a place as the nearer edge is far. Each box then gets the one brick whose corners are its corners in the pyramid: a ramp on a slope, a hip on a ridge. Neighbouring boxes share their corners, so the bricks meet face to face with no steps. For the hollow, the corners one step or more under the surface are taken out, and a box the hollow cuts through gets what is left of it: a ramp turned upside down under a ramp, and under a hip the inner corner that fits it.

A sphere is built by the same rule with a different test ([core/src/form/sphere.rs](../core/src/form/sphere.rs)). A sphere of radius $`r`$ is every point where

```math
x^2 + y^2 + z^2 \le r^2
```

which reads: the three distances from the middle, each squared, add up to no more than the radius squared. That is a sum of one term for each axis, and it is what makes the rule fit. Each axis is cut at distances from the middle numbered 0 to $`K`$, with cut $`i`$ placed where its own term is $`i / K`$ of $`r^2`$, which is at $`r \sqrt{i / K}`$. A corner of a box is then in the sphere when its three numbers add up to $`K`$ or less, and a corner whose numbers add up to exactly $`K`$ lies on the true sphere. For a radius of 16 and 8 numbers, the cuts would be at 0, 5.7, 8, 9.8, 11.3, 12.6, 13.9, 15 and 16: far apart near the middle, where the sphere is nearly flat across that axis, and close together at the side. Each box holds a corner of a box or a box less a corner, so the surface is flat facets with no steps. Different radii along the axes give a ball that is longer one way than another, the same way.

<img src="images/sphere.png" width="400" alt="A sphere made of flat triangular and four-sided facets, with no steps"> <img src="images/ellipsoid.png" width="400" alt="A ball longer one way than the others, made of flat facets in the same way">

Left, a sphere 32 across (`--scene sphere:32x32x32`). Right, an ellipsoid 48 by 32 and 24 high (`--scene sphere:48x32x24`).

Blocks can be cut out of every form ([core/src/solid.rs](../core/src/solid.rs)). A block is a box: where it begins and ends along each axis, as shares of the form's size, in 65536ths. That is a power of two, so that a half, a quarter and an eighth are exact, and fine enough that a plane put at a whole microbrick comes back to it for any form under 65536 across. The box the shares are of is the form's with nothing cut out of it, so a second cut is measured as the first was. A flipped form is flipped about the middle of that same box, so what is cut out is flipped with the rest and a cut stays on the side it was made on. A form built from outlines is cut before it is laid on the grid. A slab the block reaches into becomes up to three: the parts of its depth clear of the block as they were, and the part within the block's depth with the block's rectangle taken out of its outline. The cut edges are then straight edges of the outline, laid whole wherever they fall, so such a form can be cut anywhere. A form built of bricks directly has its bricks cut: a cube is cut through, and a sloped brick is kept whole or left out by where its middle is. So such a form puts its bricks' edges where the block's sides are to be, where it can: a sphere and a revolve hold one of their cuts at each side, and a pyramid on a rectangle, whose bricks each reach from an edge to its middle, loses whole bricks. With its lower half cut out a sphere is a dome.

<img src="images/dome.png" width="640" alt="A dome: the upper half of a faceted sphere, its flat cut face underneath">

A sphere 64 across with the block of its lower half cut out (`--scene sphere:64x64x64x0x4x0x65536x0x65536x0x32768`). The upper half is left where it was, 32 microbricks above the ground.

The cuts have to be on the grid, and rounding each one on its own gives gaps such as 2, 1, 2, 1, which folds the surface in and out along every ring. So the cuts of an axis are chosen together: the grid places nearest the ideal ones whose gaps never grow going outward, which keeps the solid convex. How many numbers to use is a balance. More numbers are finer facets and more bricks. The count is about twice the square root of the least radius (8 for a sphere 32 across, 28 for one 400 across), or half the radius where that is fewer, since cuts cannot be closer than a microbrick. One fewer and one more are tried too, and each choice is scored by how far its faceted surface stands from the true one, measured up through 1,600 points of an eighth of the solid. The best is then improved by moving one cut at a time a microbrick in or out for as long as the score falls. Measured over every size from 9 to 59 across and at 100, 200 and 400, the built sphere has between 92% and 105% of the true volume.

A hollow sphere is the solid less a smaller one from the same cuts: the corners whose numbers add up to $`K - n`$ or less. That inner surface is a true sphere too, so the wall is evenly thick. The wall is $`n`$ numbers thick, at least 3, because with fewer a box the hollow cuts through would need a shape no brick has. Thickness is turned into the nearest $`n`$, and a thin wall on a large sphere raises $`K`$ so that 3 numbers are that thin, which costs many more bricks: a sphere 400 across with a wall 4 thick is 107,000 bricks, where the solid one is 8,000.

A circle, an arch, a spline and a Bézier path are bands, and a band's section, its cross-section, can be rounded ([core/src/form/profile/mod.rs](../core/src/form/profile/mod.rs)). In stepped bands the band is built as one slab to each layer of its depth, each as wide as the oval that fits in the section is at that layer's middle height, to the nearest that leaves whole microbricks either side.

<img src="images/arch-bands.png" width="640" alt="An arch whose band is built of level layers, the middle layers widest and each layer above and below them a step narrower">

An arch whose band is 10 thick and 12 deep, in stepped bands (`--scene arch:curved:40x30x0x10x12x0x50:bands --view 60,15,0.85`).

A circle as a round tube, which is a torus, is outlines stacked one on another and joined by sloped bricks ([core/src/form/profile/tube.rs](../core/src/form/profile/tube.rs)). Its section is an octagon: an upright wall each side, a level top and foot, and a chamfer between that goes one microbrick in for each one up. Seen from above the tube is its outlines, the widest at the wall and one for each microbrick of the chamfer, so it is as round from above as a flat circle is, at any size. An outline's edges turn one way all along, with no corner that turns back, which is what makes it smooth and not bumpy. Rounding the circle row by row cannot do that: where the circle goes two and a half microbricks a row, the edges would go 3, then 2, then 3, a small kink at every corner. One edge that crosses two rows and goes five follows it straight, and an edge may cross as many rows as divide the chamfer's depth, because it is built between that many outlines at once. So the outline is searched for: of all the outlines that turn one way and are made of such edges, the tube takes the one nearest the circle, by how far its corners and the middles of its edges are from it. The search takes the edges in order from the flattest, and adds each to the best outlines found so far wherever it betters one. How near that outline is depends on how many slopes there are to choose from. With a chamfer two microbricks deep, which a tube eight across has, it is within 0.4% of the radius: a quarter of a microbrick at radius 66 and four at radius 1000. A chamfer one deep allows only whole slopes, and is within 1.1%. The next outline in is the same edges, each moved one microbrick along the axis it goes one along, so each edge stays on the grid and keeps its slope. Between an edge and where it moves to is one flat sloped face, which passes through the corners of two boxes: under it are two bricks, a corner of the first box and the second box less a corner. Edges that lie in one line are built together: three such edges over three outlines are one face through the corners of a box three times as large each way, and one brick under it where nine small ones would be. Where the outline is at 45 degrees the edges that move along y give way to those that move along x. On the outside of the ring the two kinds move towards each other, and the 45 degree stretch between them gets one edge shorter with each outline, so the widest outline is given a stretch as long as the chamfer is deep. A chord that short stands off the circle by a small part of a microbrick. An edge at 45 degrees moves only 0.71 of a microbrick across itself for each one it moves along an axis, so the chamfer reaches less far in at the diagonals than at the axes and the flat top is a little wider there; the widest outline is the one fitted to the circle. The hole of a stretched circle is as far in from the outer edge along x as along y, so the tube is as thick where it crosses each axis.

<img src="images/torus.png" width="640" alt="A torus: a ring with an upright wall round its outside and inside, a level top, and sloped bricks between them">

A round tube 12 thick and 12 deep round a circle of radius 24 (`--scene circle:24x12x12x0x0:tube --view 35,30,0.8`).

A spline is a band along a smooth curve drawn towards control points ([core/src/form/spline.rs](../core/src/form/spline.rs)). The curve is a rational quadratic B-spline, which is the curve of a NURBS of degree 2 with its knots evenly apart ([core/src/curve.rs](../core/src/curve.rs)). Read plainly: join the control points in turn by straight lines. The curve touches the middle of each line, heading along it, and between two such middles it bends inside the control point they share. So it has no corner, it never leaves the outline of its control points, and moving a point changes only the two pieces by it. Each piece is a conic from one middle to the next with the control point between as its handle, and each control point has a weight $`w`$. A place on a piece is

```math
\frac{(1-t)^2 w_0 P_0 + 2t(1-t) w_1 P_1 + t^2 w_2 P_2}{(1-t)^2 w_0 + 2t(1-t) w_1 + t^2 w_2}
```

which is a weighted average of the piece's three places $`P_0`$, $`P_1`$ and $`P_2`$: as $`t`$ goes from 0 to 1 the weight passes from the first to the last by way of the handle. A handle with a large weight takes more of the average, so the curve comes nearer it. A point's pull, from 0 to 100, is turned into its weight by doubling: 1 at 50, 16 at 100 and a sixteenth at 0. The band is a region of its own kind: every point within half the thickness of the curve. An open band ends square, at the line across each end of the curve. A closed curve comes back round, and filled, what it goes round is in the region too. It is laid on the grid as a circle is. Where that cannot be done with a taut outline, as in a narrow slot between two legs of the curve, the region is said not to fit, and the change that brought it about is passed over ([core/src/document.rs](../core/src/document.rs)).

<img src="images/spline.png" width="640" alt="A flat band one microbrick deep winding round two bends, laid as rectangles and ramps">

The spline the Add list starts with: a band 8 thick and 1 deep along a curve drawn towards six control points (`--scene spline --view 35,45,0.85`).

An arch, a spline and a Bézier path are round tubes by the same stacking of outlines ([core/src/form/profile/rounded.rs](../core/src/form/profile/rounded.rs)), but their outline is not fitted afresh as a torus's oval is: it is the outline the flat band already has, which is smooth. The next outline in is the same edges moved one microbrick, an edge that goes further along x moving along y and one that goes further along y moving along x. So the outline is cut into runs of edges that move alike, and between a run and the next stand edges at 45 degrees, which move either way: where the outline bends outward that stretch gets one edge shorter with each outline, and where it bends inward one longer. A stretch that is to get shorter must be as long as the chamfer is deep. A square corner has no such edges at all, so the corner is cut off by that many, the least that lets the chamfer go round it: the ends of a spline, the feet of an arch and the tip of a pointed arch are cut so. An edge that crosses several rows is first cut into edges that cross one each, the longer of them at the end where the outline is less steep, so that an outline that is its own mirror image stays one. Every corner is cut from the outline as it came, for the same reason. A band whose outline cannot carry the chamfer, as one that doubles back at a corner, is built in stepped bands.

<img src="images/spline-tube.png" width="640" alt="The same winding band as a round tube: upright sides, a level top and sloped bricks between them, with its two ends cut at the corners">

The same spline as a round tube 8 thick and 8 deep (`--scene spline:8x8x0x0:tube --view 35,40,0.85`).

A Bézier path is the same band along another curve ([core/src/form/bezier.rs](../core/src/form/bezier.rs)): cubic Bézier curves from each anchor to the next, each leaving its first anchor towards that anchor's leaving handle and arriving at its second from that anchor's arriving handle. An anchor added cuts the longest stretch in two where it stands, by halving the lines between its four points three times over, which leaves the curve as it was.

<img src="images/bezier.png" width="640" alt="A flat band through four anchors, round two bends, laid as rectangles and ramps">

The Bézier path the Add list starts with: a band 8 thick through four anchors (`--scene bezier --view 35,45,0.85`).

A revolve is an outline turned round an upright axis: a dome, a bell, a vase, a cone, or a hat whose brim dips and turns up ([core/src/form/revolve.rs](../core/src/form/revolve.rs)). The outline is a smooth curve through four control points, each a distance from the axis and a height. Where an end of the curve is on the axis it sets off half way between level and straight for the next point, so the surface comes to a blunt point there, as the crown of a sombrero does. The cuts the bricks are laid on are finer towards the axis: a square about the axis, about half as wide as the whole, is cut twice as fine, and a square within that one twice as fine again, down to a few microbricks. A thin crown is then round, where cuts as coarse as the rim's would make it four sided. Along the side of such a square one long brick outside meets two short ones inside. The long brick's face is straight from end to end, and the short ones meet at a corner on the curved surface, so on a steep slope the two would stand a microbrick or more apart, a dent along the square's side. So a square ends only where that step is under half a microbrick: where the surface is steep at the side a square would usually have, the square nearest it in size whose side is flush is taken instead, which on a hat's crown is a larger one, with finer bricks out to where the slope eases. Hollow, which it is unless Hollow is unticked, it is a wall along the curve and inside it: the curve is the wall's outer face, and the wall is every point of the solid within the wall's thickness of the curve. A bowl, a bell and a hat are walls. Not hollow, it is what lies between the curve and the axis. Each end of the curve is then joined to the axis by a level line, so a vase has a flat top; an end whose level line would pass through the curve is joined straight down instead, to the wall's thickness under the curve's lowest level, which leaves the dip of a hat's brim open and keeps a floor under it.

<img src="images/vase.png" width="400" alt="A vase with a round belly, a narrow neck and a flared lip, its surface made of flat facets"> <img src="images/hat.png" width="400" alt="A hat: a pointed crown on the axis and a wide brim that dips and turns up at its rim">

Left, the vase the Add list starts with, a wall 8 thick (`--scene revolve --view 35,20,1`). Right, a hat whose crown is on the axis and whose brim dips to 4 high and turns up to 12 at its rim (`--scene revolve:0x30x16x4x30x7x36x12 --view 35,25,0.85`).

It is built on cuts like the sphere's. Seen from above, every level of it is circles, and $`x^2 + y^2 = r^2`$ is again a sum of one term for each axis. So x and y are cut as a sphere's are, at $`R \\sqrt{i / K}`$, where $`R`$ is as far out as the outline reaches. The corners whose two numbers add up to $`m`$ then lie on one circle, ring $`m`$. Each cut is then moved to a whole microbrick, by half of one at most, so a ring's corners are no longer exactly one distance from the axis. A ring is taken to be as far out as its corners truly are on average, and not where it would be had its cuts not been moved: on a steep surface, such as the crown of a hat, half a microbrick out is more than a microbrick down, and the surface would be dented wherever the cuts were moved most. Across z it is cut at every height where the outline crosses a ring, so wherever the surface passes a ring it passes through corners of the cuts' boxes.

Each corner is then in the solid or out of it, by its ring and its height, and each box is filled with the bricks that have its corners in the solid for their own. Most boxes take one brick. A box at the bottom of a dip in the surface has all four of its lower corners in the solid and two of its upper ones, across from each other, which no brick has: it takes two bricks, each a corner of a box, that meet along an edge. A box at the top of a ridge takes two likewise. Neighbouring boxes share their corners, so the surface has no steps whichever way the outline turns. The part nearest the axis is the coarsest, since the rings are furthest apart there. Near the axis the rings are far apart, and a wall that climbs steeply between two of them would touch each at a different height and no box between. So a ring is also taken to be in the wall at every height the curve is at while it is between that ring's two neighbours: the wall is then whole, and thicker than asked where it is steep and the rings are few. A box that a thin wall crosses so that no bricks have its corners is filled as the nearest pattern that some bricks have, which is a little more than the wall and leaves no hole.

Such a form gives its bricks as they are, beside or in place of slabs (`Solid` in [core/src/solid.rs](../core/src/solid.rs)). It can be flipped like any other form.

## Depth makes bricks, and bricks are joined

Each piece of a slab is given the slab's depth, which makes it a brick ([core/src/solid.rs](../core/src/solid.rs)). Then [core/src/merge.rs](../core/src/merge.rs) joins bricks that stand one above another through the depth. Across a slab's plane nothing more is joined: the plane is already laid in large pieces with the region's own symmetry, and joining again from one side would undo that symmetry.

Two bricks become one only where the solid stays exactly the same. They must have the same shape, colour and material, touch on a whole side, and match across that side. The shape must also be the same all the way along: a cube can be joined along any axis, a ramp along its length and never down its slope.

A solid cube of any size is therefore one brick, up to the game's longest brick of 4,000 microbricks.

Fewer bricks are never bought with a changed outline. The check is `digest` in the same file. It samples every cell of every brick at eight points and mixes the results into one number, so two lists of bricks that fill space identically give the same number. The tests compare it before and after joining.

## Large forms: the work follows the edge

A circle of radius 2000 covers twelve million cells, and nearly all of them are far from its edge. Three things keep the work in proportion to the edge instead of the area ([core/src/quantise.rs](../core/src/quantise.rs)).

First, a region can say how far a point is from its edge, or less (`Region::far` in [core/src/region.rs](../core/src/region.rs)). A point 300 microbricks inside a disc answers for the next 299 points along its line, so they are not asked about. A region that cannot say, such as the room under an arch's curve, answers nothing and every point is asked as before.

Second, the search for ramps starts only where the sides along a line change from out to in, which is where the edge crosses the line.

Third, the cells whose four neighbours are all whole are kept apart from the cells along the edge. The outline is found from the cells along the edge alone, and the rest is filled by rectangles afterwards.

The pieces that come out are the same, piece for piece, as when every cell is asked about; a test compares the two. Measured on one processor core, release build:

| Circle | Before | After |
|---|---|---|
| Radius 1000, thickness 200 | 594 ms | 170 ms |
| Radius 2000, thickness 400 | 2300 ms | 285 ms |
| Radius 2000, thickness 4 | 437 ms (after the first of the three steps) | 258 ms |
| Radius 2000, filled | not measured | 309 ms |
