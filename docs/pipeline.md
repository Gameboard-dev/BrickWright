# From a form to its bricks

Every form becomes bricks by the same path. A form first describes its solid exactly, as geometry. The solid is then laid on the grid of microbricks once, by one rule. Last, bricks that can be one brick are joined. Because there is one path, a fault in an outline is fixed in one place and every form gains.

```
form's parameters → slabs (exact) → cells and ramps (one rule) → bricks → joined bricks
```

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

A circle is a centre and a radius here, never a list of cells. Nothing is rounded until the next step, and it is rounded only once. That is what keeps a form symmetric.

Each form has its own file in [core/src/form/](../core/src/form/). A form reads nothing but its own parameters.

## One rule lays a region on the grid

Every brick's corners are on the grid, so a region's edge has to be moved onto it. [core/src/quantise.rs](../core/src/quantise.rs) does this for every form, in three steps.

1. **Sides.** Each side of each cell is in the region or out of it, judged at the side's middle. A cell is whole where three or four of its sides are in, or two opposite sides. It is a wedge where two sides that meet at a corner are in: the edge cuts the opposite corner off. Otherwise it is empty.
2. **Square corners.** A cell whose sides say "wedge" may be the square corner of the region, where the edge comes in level and leaves upright. Cutting it would bevel a corner that is square, so it is left whole or empty.
3. **Ramps.** Where an edge is nearer level than 45 degrees, step 1 would lay it as a level run, one wedge, and another level run. It is laid as one ramp stretched over the run instead. The same is done down a column for an edge nearer upright.

For example, a circle's top is nearly level, so it becomes a flat run with long ramps on either side. Its shoulders are at 45 degrees and become a row of wedges.

The rule treats every direction alike, so a region that is its own mirror image comes out as its own mirror image.

### What the rule does not yet do

A laid circle is not perfectly smooth. The rule moves each crossing of the edge to its nearest grid point on its own. A run of ramps can therefore come out 3, 2 and 3 cells long where the curve wants 3, 3 and 2, which leaves a dent a fraction of a cell deep. Measured over radii from 2 to 60 microbricks, 87% of discs have between 4 and 40 such dents round their outline. The test `a_disc_is_laid_with_a_convex_outline` in the same file states the target and is switched off until the rule meets it.

## Depth makes bricks, and bricks are joined

Each cell and each ramp of a slab is given the slab's depth, which makes it a brick ([core/src/solid.rs](../core/src/solid.rs)). Then [core/src/merge.rs](../core/src/merge.rs) joins bricks.

Two bricks become one only where the solid stays exactly the same. They must have the same shape, colour and material, touch on a whole side, and match across that side. The shape must also be the same all the way along: a cube can be joined along any axis, but a ramp only along its length and never down its slope.

A solid cube of any size is therefore one brick, up to the game's longest brick of 4,000 microbricks.

Fewer bricks are never bought with a changed outline. The check is `digest` in the same file. It samples every cell of every brick at eight points and mixes the results into one number, so two lists of bricks that fill space identically give the same number. The tests compare it before and after joining.
