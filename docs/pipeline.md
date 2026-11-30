# From a form to its bricks

This page explains how Brickwright turns a form, such as an arch 40 microbricks wide, into the game's bricks, and why those bricks follow the form's outline so closely. It is for anyone curious about how the bricks are chosen, and for contributors, who will find the code linked from each part. Using the editor needs none of it.

The pictures are drawn by Brickwright itself, with no window (see [usage.md](usage.md)), and each gives the `--scene` that makes it.

## One path for every form

Every form becomes bricks by the same three steps:

1. **The form describes its solid exactly**, as shapes such as discs and rectangles, with no rounding to the grid yet.

2. **One rule lays that solid on the grid** of microbricks, once, choosing for each place a whole brick, a sloped brick or nothing.

3. **Bricks that can be one brick are joined**, wherever that leaves the filled space exactly the same.

Because every form goes through the same rule, a fault in an outline is fixed in one place and every form gains. And because nothing is rounded until step 2, and then only once, a form that is symmetric comes out symmetric.

## The bricks

Each brick is one of the game's nine micro wedge shapes, stretched to any whole number of microbricks along each side and turned any of the ways the game allows. The game's names for them are in [app/src/export/mod.rs](../app/src/export/mod.rs).

| | Shape | The game's brick | What it is |
|---|---|---|---|
| <img src="images/shape-cube.png" width="72" alt="A cube filling its box"> | Cube | `PB_DefaultMicroBrick` | A whole box. |
| <img src="images/shape-ramp.png" width="72" alt="A ramp lying in its box, its slope running from the top of one side down to the foot of the other"> | Ramp | `PB_DefaultMicroWedge` | Half a box, cut along a diagonal: a slope, as on a roof. |
| <img src="images/shape-tetrahedron.png" width="72" alt="A small three-sided pyramid in one corner of its box"> | Tetrahedron | `PB_DefaultMicroWedgeTriangleCorner` | A small three-sided pyramid in one corner of the box. |
| <img src="images/shape-cut-cube.png" width="72" alt="A box with one corner cut off by a triangular face"> | Cut cube | `PB_DefaultMicroWedgeOuterCorner` | A box with one corner cut off. |
| <img src="images/shape-hip.png" width="72" alt="A quarter of a square pyramid: a whole square floor rising to a point over one corner"> | Hip | `PB_DefaultMicroWedgeCorner` | A quarter of a square pyramid, the piece at the corner of a hipped roof. |
| <img src="images/shape-inner-corner.png" width="72" alt="A box with a valley cut into its top, where two slopes meet"> | Inner corner | `PB_DefaultMicroWedgeInnerCorner` | A box with a valley in its top, where two slopes meet. |
| <img src="images/shape-half-outer-corner.png" width="72" alt="A triangular floor rising to a top edge along its long side"> | Half outer corner | `PB_DefaultMicroWedgeHalfOuterCorner` | A triangular floor rising to an edge along its long side. |
| <img src="images/shape-half-inner-corner.png" width="72" alt="A triangular floor rising to a point over one end of its long side"> | Half inner corner | `PB_DefaultMicroWedgeHalfInnerCorner` | A triangular floor rising to a point over one end of its long side. |
| <img src="images/shape-half-inner-corner-inv.png" width="72" alt="The half inner corner's mirror image, rising to a point over the other end of its long side"> | Its mirror image | `PB_DefaultMicroWedgeHalfInnerCornerInverted` | The same, rising over the other end. No turn makes one from the other, so the game has a brick for each. |

Each picture shows the shape in yellow inside a grey outline of its box.

### How shapes are described in the code

This part is for contributors; [core/src/brick/shape.rs](../core/src/brick/shape.rs) and [core/src/brick/mod.rs](../core/src/brick/mod.rs) hold the code.

A brick is a box, given by its low corner and its size along each axis, and a shape. Brickwright describes the shape by which of the box's eight corners it holds. All but one of the shapes are the convex hull of their corners: the solid that shrink-wrap stretched round those corners would enclose. So the corners alone give the whole shape.

Eight corners, each held or not, fit in one byte, the shape's corner mask. Corner $`(x, y, z)`$, where each of $`x`$, $`y`$ and $`z`$ is 0 or 1, is bit $`x + 2y + 4z`$. For example, the tetrahedron holds corners 0, 1, 2 and 4, which gives the mask 0x17. Each kind is listed once, in the pose the game makes it in:

```rust
const CANONICAL: [(Kind, Mask); 9] = [
    (Kind::Cube, 0xff),
    (Kind::Ramp, 0x77),
    (Kind::Tet, 0x17),
    (Kind::Cut, 0x7f),
```

This has three uses. Stretching a box moves its corners and nothing else, so one mask serves a ramp of any size. Turning a brick moves each corner to another corner, so a brick is turned by moving the bits of its mask (`Orientation::mask`), and a mirror image likewise (`Brick::across`). And every face of every shape has its points on corners of the box, so a face is stored as four corner numbers, and the renderer needs no mesh for each shape (see [renderer.md](renderer.md)). Turning each kind every way gives 125 different poses in all, and the test `each_kind_has_its_poses` counts them. For each pose the table keeps the most upright of the game's 24 orientations that make it, which is how it is written to the game ([export.md](export.md)).

The inner corner is the one shape that is not the hull of its corners: it touches the same seven corners as the cut cube. So its mask is written as the three corners that the hip missing from it doesn't touch. No hull with room inside has only three corners, so that mask names no other shape.

Whether a point is inside a shape (`Shape::holds`) is decided in whole numbers, so a point exactly on a sloped face gets the same answer every time. In the box taken as the unit cube, with the shape in its own pose, the ramp is $`x + y \le 1`$, the tetrahedron $`x + y + z \le 1`$, the cut cube $`x + y + z \le 2`$, the hip $`\max(x, y) \le 1 - z`$ and the inner corner $`\min(x, y) + z \le 1`$.

Some shapes fill a box together with one other: a ramp and the ramp facing it, a tetrahedron and a cut cube, a hip and an inner corner. `rest` gives the shape that fills the rest of a box, and a hollow pyramid uses it where its hollow cuts through a box. `pieces` gives two bricks for a set of corners that no single brick holds, which a revolve needs at the bottom of a dip.

## Step 1: a form describes its solid

A form is a few plain numbers, such as a cube's three sizes. From them it describes its solid as slabs: flat regions, each with a depth. A floor is a rectangle one slab deep. A ring is a disc with a smaller disc taken out, as deep as the ring is tall.

A region is kept as geometry, in [core/src/geometry/region.rs](../core/src/geometry/region.rs): a rectangle, a disc, an oval, the room under a curve (which is how an arch's head is described), or one region less another (which is how a ring and an arch's band are described). A circle stays a centre and a radius here, never a list of cells. Each form has its own file in [core/src/form/](../core/src/form/), and reads nothing but its own settings.

## Step 2: one rule lays a region on the grid

A brick's corners are always on the grid, so a region's curved edge has to be moved onto it. [core/src/solid/quantise/mod.rs](../core/src/solid/quantise/mod.rs) does this for every form, in four steps:

1. **Sides.** Each side of each cell is judged in or out of the region at its middle. A cell is whole when three or four of its sides are in, or two opposite ones. It is a sloped wedge when two sides that meet at a corner are in, so the edge cuts off the opposite corner. Otherwise it is empty.

2. **Square corners.** A wedge where the edge comes in level and leaves upright would bevel a corner that is square, so that cell is left whole or empty.

3. **Ramps.** An edge nearer level than 45 degrees would come out as a level run, a wedge, and another level run. It is laid as one ramp stretched along the run instead, and the same is done up a column for an edge nearer upright.

4. **Taut outlines.** The first three steps move each place where the edge crosses the grid to its nearest grid point, each on its own. On a curve that leaves small dents, which the last step removes (below).

So a circle's top, which is nearly level, becomes a flat run with long ramps either side, and its shoulders, at 45 degrees, become a row of wedges. The rule treats every direction alike, so a region that is its own mirror image comes out as its own mirror image.

<img src="images/arch-face.png" width="640" alt="A round arch seen face on: its band is laid as upright rectangles on the legs and, round the curve, as ramps of several lengths and rectangles between them">

An arch 40 wide and 30 high, seen face on (`--scene arch --view 90,5,0.9`).

### Pulling the outline taut

A dent is a corner of the outline that bends the other way from the corners either side of it. [core/src/solid/quantise/taut.rs](../core/src/solid/quantise/taut.rs) walks each outline and removes dents, smallest first, by joining the corners either side with a straight edge. It keeps to these limits:

- **Less than one microbrick.** A corner is removed only if the new edge stays within one microbrick of the outline that the first three steps laid, so repeated passes can't drift.

- **Square corners stay.** A right angle between two edges along the grid is a corner of the region itself, so a staircase of whole cells stays a staircase.

- **Curves stay curved, and straight edges straight.** A new edge is cut into ramps that each rise one microbrick, with the longer ones at the end that keeps the outline bending one way, which follows a curve closely. Where the true edge is nearly straight, which happens over long stretches of a large circle, that would show as a wobble, so the edge is laid as wedges of its own slope instead, such as 2 by 3 for a slope of 2 in 3.

- **A wedge that doesn't fit is made of two gentler ones.** In a thin band the wedges of its two sides can want the same cell. Such an edge is made of the two nearest simpler slopes in turn, such as 2 along and 3 up then 1 along and 1 up for an edge 3 along and 4 up, which keeps its ends where they were.

The result for a disc is an outline that bends one way all the way round. The test `a_disc_is_laid_with_a_convex_outline` checks this for every radius from 2 to 60 microbricks in steps of a tenth, and `a_curved_arch_grows_gentler_from_its_feet_to_its_crown` checks that each side of a curved arch is steepest at its feet and never steeper than the part below it.

### Fewer, larger pieces

Two more things are done to the taut outline, and neither moves it.

**Wedges are joined.** Ramps of one size that lie end to end on one straight line make one larger wedge with the same sloped face: three ramps 2 by 1 are one wedge 6 by 3, which also takes the place of the whole cells under them. They are joined only where no other edge needs any of the larger wedge's cells, so on a thin ring a wedge never reaches through the band.

**Whole cells become rectangles, the largest first.** The largest rectangle among the whole cells is taken, then the largest in what is left, and so on.

**A symmetric region is laid out symmetrically.** Where the whole cells are their own mirror image, left to right, top to bottom or across the diagonal, the rectangles are found in one half, quarter or eighth and mirrored into the rest. A circle's bricks are therefore the same in all eight directions. This costs a few bricks: a ring of radius 30 and thickness 4 is 100 bricks laid out symmetrically, where it could be 84.

<img src="images/ring-from-above.png" width="640" alt="A ring seen from straight above: each eighth of it is laid in the same bricks as the others, mirrored">

A ring of radius 40, 8 thick and 4 deep, from straight above (`--scene circle:40x8x4 --view 0,89,0.75`). It was 222 bricks before these steps, with the same outline.

The test `joined_wedges_fill_what_the_ramps_filled` checks that joining leaves the same cells filled in the same way, and `a_circle_is_laid_out_with_its_own_symmetry` that every brick of a circle has its mirror image.

### Straight-sided regions skip the rule

A region made only of straight edges between grid points is on the grid already, and the rule above would bend its straight sides into small ramps. So such a region is described by its corners (`Region::Polygon`) and cut up as it stands: each sloped side becomes wedges of that side's own slope, and the rest rectangles. The faces of a pyramid on a triangle are described this way.

## Step 3: depth makes bricks, and bricks are joined

Each piece of a slab is given the slab's depth, which makes it a brick ([core/src/solid/mod.rs](../core/src/solid/mod.rs)). Then [core/src/solid/merge.rs](../core/src/solid/merge.rs) joins bricks that stand one above another through the depth. Two bricks become one only where the solid stays exactly the same: they must have the same shape, colour and material, touch on a whole side, and match across it. So a solid cube of any size is one brick, up to the game's longest brick of 4,000 microbricks.

Fewer bricks are never bought with a changed outline. The check is `digest`, in the same file: it samples every cell of every brick at eight points and mixes the results into one number, so two lists of bricks that fill space identically give the same number. The tests compare it before and after joining.

A form whose depth or colour changes keeps the outline it had from the last time it was laid, so only its bricks are made again ([core/src/solid/mod.rs](../core/src/solid/mod.rs)).

## How each form is built

### Circles, tori and bands

A circle, an arch, a spline and a Bézier path are bands, and their band's cross-section can be rounded ([core/src/form/profile/mod.rs](../core/src/form/profile/mod.rs)).

**Stepped bands** build the band from one slab for each layer of its depth, each as wide as the oval that fits in the cross-section is at that layer's middle height.

<img src="images/arch-bands.png" width="640" alt="An arch whose band is built of level layers, the middle layers widest and each layer above and below them a step narrower">

An arch whose band is 10 thick and 12 deep, in stepped bands (`--scene arch:curved:40x30x0x10x12x0x50:bands --view 60,15,0.85`).

**A round tube**, which makes a circle a torus, is outlines stacked one on another and joined by sloped bricks ([core/src/form/profile/tube.rs](../core/src/form/profile/tube.rs)). Its cross-section has an upright wall each side, a level top and foot, and a slope between that goes one microbrick in for each one up. Seen from above, the tube is its outlines, so each outline must be smooth: it must bend one way all round, with no small kinks where rounding row by row would make steps of 3, then 2, then 3. So the outline is searched for. Of all the outlines that bend one way and are made of edges the slope can carry, the tube takes the one nearest the circle. With a slope two microbricks deep, as a tube 8 across has, that outline is within 0.4% of the radius. Each next outline in is the same edges moved one microbrick, so between an edge and where it moves to lies one flat sloped face, built from corner bricks.

<img src="images/torus.png" width="640" alt="A torus: a ring with an upright wall round its outside and inside, a level top, and sloped bricks between them">

A round tube 12 thick and 12 deep round a circle of radius 24 (`--scene circle:24x12x12x0x0:tube --view 35,30,0.8`).

An arch, a spline and a Bézier path are round tubes by the same stacking ([core/src/form/profile/rounded.rs](../core/src/form/profile/rounded.rs)), but their outline is the one their flat band already has. A square corner, such as the end of a spline or the foot of an arch, is cut off just enough for the slope to go round it. A band whose outline can't carry the slope, such as one that doubles back sharply, is built in stepped bands.

### Splines

A spline is a band along a smooth curve drawn towards control points ([core/src/form/spline.rs](../core/src/form/spline.rs), [core/src/geometry/curve.rs](../core/src/geometry/curve.rs)). Join the control points in turn by straight lines: the curve touches the middle of each line, heading along it, and between two such middles it bends inside the control point they share. So the curve has no corners, never leaves the outline of its control points, and moving one point changes only the curve near it. In mathematical terms it is a rational quadratic B-spline, the curve of a NURBS of degree 2 with evenly spaced knots.

Each piece of the curve runs from one middle, $`P_0`$, to the next, $`P_2`$, with the control point $`P_1`$ between as its handle. Each point has a weight $`w`$, and a place on the piece is

```math
\frac{(1-t)^2 w_0 P_0 + 2t(1-t) w_1 P_1 + t^2 w_2 P_2}{(1-t)^2 w_0 + 2t(1-t) w_1 + t^2 w_2}
```

which reads: a weighted average of the three places. As $`t`$ goes from 0 to 1 the weight passes from the first place to the last by way of the handle, and a handle with a larger weight takes more of the average, so the curve comes nearer to it. A point's pull, from 0 to 100, sets its weight: 1 at 50, 16 at 100, and a sixteenth at 0.

The band is every point within half the thickness of the curve. An open band ends square across each end of the curve; a closed one comes back round, and filled, the space it goes round is in the band too. It is laid on the grid as a circle is. Where it can't be laid with a taut outline, as in a narrow slot between two parts of the curve, the change that caused it is passed over ([core/src/document/mod.rs](../core/src/document/mod.rs)).

<img src="images/spline.png" width="640" alt="A flat band one microbrick deep winding round two bends, laid as rectangles and ramps"> <img src="images/spline-tube.png" width="640" alt="The same winding band as a round tube: upright sides, a level top and sloped bricks between them, with its two ends cut at the corners">

The spline the Add list starts with, a band 8 thick and 1 deep (`--scene spline --view 35,45,0.85`), and the same spline as a round tube 8 thick and 8 deep (`--scene spline:8x8x0x0:tube --view 35,40,0.85`).

### Bézier paths

A Bézier path is the same band along another curve ([core/src/form/bezier.rs](../core/src/form/bezier.rs)): cubic Bézier curves from each anchor to the next, leaving each anchor towards its leaving handle and arriving at the next from its arriving handle. A new anchor splits the longest stretch where it stands, which leaves the curve as it was.

<img src="images/bezier.png" width="640" alt="A flat band through four anchors, round two bends, laid as rectangles and ramps">

The Bézier path the Add list starts with, a band 8 thick through four anchors (`--scene bezier --view 35,45,0.85`).

### Pyramids

A pyramid needs no laying on the grid, because the game has a brick for each of its parts ([core/src/form/pyramid.rs](../core/src/form/pyramid.rs)). Its four flat slopes are ramps, and its four ridges are hips. So a pyramid whose base has even sizes is four hips and nothing else, and one with an odd size has a ramp between each pair of hips and a column under its top.

<img src="images/pyramid-even.png" width="400" alt="A pyramid of four bricks: four hips meeting at the top, one on each quarter of the base"> <img src="images/pyramid-odd.png" width="400" alt="A pyramid on a base of odd sizes: four hips, a long thin ramp between each pair of them, and a small column at the top">

Left, a pyramid 24 by 24 and 16 high, 4 bricks (`--scene pyramid:square:24x24x16x0`). Right, one 25 by 17 and 12 high, 9 bricks (`--scene pyramid:square:25x17x12x0`).

Both pyramids are built by one small rule ([core/src/solid/numbered.rs](../core/src/solid/numbered.rs)). Space is cut into boxes, and each corner of a box is numbered by how many steps it is in from the edge and how many up. A corner is in the pyramid when it is no higher than it is far in from the nearer edge. Each box then gets the one brick whose corners are its corners in the pyramid, which is a ramp on a slope and a hip on a ridge, so neighbouring bricks meet face to face with no steps.

A hollow pyramid is only its surface, open underneath, with a wall of the same thickness everywhere. For the wall to be whole bricks, the slope is walked in whole steps: a pyramid 24 by 24 and 16 high rises 16 over 12, which is 4 steps of 3 along and 4 up, and the wall is one step thick. Sizes that share no step, such as a run of 12 and a height of 7, leave no room for a hollow, so they are passed over and the nearest sizes that do are built.

<img src="images/pyramid-hollow-under.png" width="640" alt="A hollow pyramid seen from below the ground: inside its rim of sloped bricks, the inner surface rises in slopes to a point, with a ridge brick along each corner">

A hollow pyramid 24 by 24 and 16 high, seen from below the ground, which is drawn partly see-through from there (`--scene pyramid:square:24x24x16x1 --view 35,-30,1`).

A pyramid on a triangle with three equal sides can't be built on one grid. Its faces lean at an angle, and its ridges run at another, that no brick's slope matches. So each face stands on a grid of its own, tilted to lie in the face, where the face is a flat triangle between grid points and is exact. Each face is two bricks, one each side of its middle line. The slope's length is a whole number of microbricks, so the height is the nearest that gives: one 48 wide asked to be 30 high is 29.95 high. Solid, it also has a floor a microbrick thick, made of three triangles on level grids, one along each side. Such a pyramid is 12 bricks on 6 grids, and hollow, 6 bricks on 3.

<img src="images/pyramid-triangle.png" width="640" alt="A pyramid on a triangle: smooth flat faces, each split by a line from the apex to the middle of its base">

A hollow pyramid on a triangle with sides of 48, 30 high (`--scene pyramid:triangle:48x42x30`).

A form's parts on grids of their own are described in its solid (`Part` in [core/src/solid/mod.rs](../core/src/solid/mod.rs)). The editor draws each as a set of its own, and export writes each as a grid of the game's (see [export.md](export.md)).

### Cones

A cone can't be built exactly either. A sloped brick's face is flat, but a cone's slope turns all the way round, so no one brick's slope fits it. So a cone is built the way players build one by hand in the game ([core/src/form/cone.rs](../core/src/form/cone.rs)): circles of lessening radius, one on another, each laid as a circle is. Every circle is as high as the next, because steps of uneven height catch the eye, and each is as few microbricks high as lets every circle be narrower than the one under it. A cone 48 across and 32 high has 16 circles, each 2 high, and is 339 bricks.

<img src="images/cone.png" width="640" alt="A cone built as a stack of round layers of equal height, each a little narrower than the one under it">

A cone 48 across and 32 high (`--scene cone:48x48x32x0`).

### Spheres

A sphere is built by the same rule as the pyramid, with a different test ([core/src/form/sphere.rs](../core/src/form/sphere.rs)). A sphere of radius $`r`$ is every point where

```math
x^2 + y^2 + z^2 \le r^2
```

which reads: the three distances from the middle, each squared, add up to no more than the radius squared. That is one term for each axis, which is what makes the rule fit. Each axis is cut at distances numbered 0 to $`K`$ from the middle, with cut $`i`$ where its own term is $`i / K`$ of $`r^2`$, that is at $`r \sqrt{i / K}`$. A corner of a box is then inside the sphere when its three numbers add up to $`K`$ or less, and a corner whose numbers add up to exactly $`K`$ lies on the true sphere. The cuts are far apart near the middle, where the sphere is nearly flat, and close together at the side, and each box holds a corner brick, so the surface is flat facets with no steps. Different radii along the axes give an ellipsoid the same way.

<img src="images/sphere.png" width="400" alt="A sphere made of flat triangular and four-sided facets, with no steps"> <img src="images/ellipsoid.png" width="400" alt="A ball longer one way than the others, made of flat facets in the same way">

Left, a sphere 32 across (`--scene sphere:32x32x32`). Right, an ellipsoid 48 by 32 and 24 high (`--scene sphere:48x32x24`).

The cuts must lie on whole microbricks, and each axis's cuts are chosen together, so that the gaps between them never grow going outward and the solid stays convex. More cuts give finer facets and more bricks. The count starts at about twice the square root of the smallest radius, and is then tuned by how far the faceted surface stands from the true one. Over every size from 9 to 59 across, and at 100, 200 and 400, the built sphere holds between 92% and 105% of the true volume.

A hollow sphere is the solid less a smaller one from the same cuts, so its wall is evenly thick. The wall is at least 3 cuts thick, since a thinner one would need a shape no brick has, so a thin wall on a large sphere needs finer cuts and many more bricks: a sphere 400 across with a wall 4 thick is 107,000 bricks, where the solid one is 8,000.

### Revolves

A revolve is an outline turned round an upright axis, such as a dome, a bell, a vase or a hat ([core/src/form/revolve.rs](../core/src/form/revolve.rs)). The outline is a smooth curve through four control points, each a distance from the axis and a height. Hollow, which is how it starts, the form is a wall whose outer face is the curve. Solid, it is everything between the curve and the axis.

<img src="images/vase.png" width="400" alt="A vase with a round belly, a narrow neck and a flared lip, its surface made of flat facets"> <img src="images/hat.png" width="400" alt="A hat: a pointed crown on the axis and a wide brim that dips and turns up at its rim">

Left, the vase the Add list starts with, a wall 8 thick (`--scene revolve --view 35,20,1`). Right, a hat whose brim dips to 4 high and turns up to 12 at its rim (`--scene revolve:0x30x16x4x30x7x36x12 --view 35,25,0.85`).

It is built on cuts like the sphere's. Seen from above, every level is a circle, and $`x^2 + y^2 = r^2`$ is again one term for each axis, so x and y are cut as a sphere's are and the corners whose two numbers add up to the same total lie on one ring. Height is cut wherever the outline crosses a ring. Each box is then filled with the bricks whose corners are its corners inside the solid, two corner bricks where a box sits at the bottom of a dip. The cuts are finer near the axis, so that a narrow crown is round rather than four-sided.

## Cuts

A form can have blocks cut out of it with the editor's Box Cut tool ([core/src/solid/mod.rs](../core/src/solid/mod.rs)). A block is a box, given as shares of the form's size in 65536ths. That number is a power of two, so halves, quarters and eighths are exact, and fine enough that a cut placed at a whole microbrick stays there for any form under 65536 microbricks across. A form built from regions is cut before it is laid on the grid, so its cut edges are straight edges of the outline and can fall anywhere. A form built of bricks directly has its bricks cut: a cube is cut through, and a sloped brick is kept or left out by where its middle is. So such a form places its bricks' edges where a cut is to go, where it can: a sphere and a revolve each hold a cut at every side.

<img src="images/dome.png" width="640" alt="A dome: the upper half of a faceted sphere, its flat cut face underneath">

A sphere 64 across with its lower half cut away, left 32 microbricks above the ground (`--scene sphere:64x64x64x0x4x0x65536x0x65536x0x32768`).

## Large forms: the work follows the edge

A circle of radius 2000 covers twelve million cells, nearly all of them far from its edge. Three things keep the work in proportion to the edge instead of the area ([core/src/solid/quantise/mod.rs](../core/src/solid/quantise/mod.rs)):

- A region can say how far a point is from its edge (`Region::far`), so a point 300 microbricks inside a disc answers for the next 299 along its line.

- The search for ramps starts only where the edge crosses a line.

- Cells whose four neighbours are all whole are set apart from those along the edge, and filled with rectangles afterwards.

The pieces that come out are the same, piece for piece, as when every cell is asked about, and a test compares the two. Measured on one processor core, in a release build:

| Circle | Before | After |
|---|---|---|
| Radius 1000, thickness 200 | 594 ms | 170 ms |
| Radius 2000, thickness 400 | 2300 ms | 285 ms |
| Radius 2000, thickness 4 | 437 ms (with only the first of the three) | 258 ms |
| Radius 2000, filled | not measured | 309 ms |
