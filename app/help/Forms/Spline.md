# Spline

A spline is a flat band along a smooth curve, lying on the ground: a winding wall, a path, or with its loop closed and filled, the floor of a pond. The curve is drawn towards control points, which you drag in the view. Turn it to stand it upright.

![A flat band one microbrick deep winding round two bends, laid as rectangles and ramps](../../../docs/images/spline.png)

## Control points

Each control point has a blue dot, joined to the next by a thin line. The curve passes through the dots at its two ends only. Elsewhere it touches the middle of each line and bends inside each dot.

- **Drag a dot** to move its point along x and y. Nothing else moves.

- **Points**, in the panel, sets how many there are.

## Pull

Each point has a pull: how hard it draws the curve towards itself.

- **Choose a point:** Take hold of its dot. A double arrow over it shows its pull.

- **Turn the wheel away from you** to draw the curve closer to the point, into a sharper bend.

- **Turn it towards you** for a wider, gentler bend.

- **Let it go:** Click anywhere else.

While a point is chosen the wheel does not zoom the view, and words at the bottom right of the view say what the wheel does. The pull runs from 0 to 100, and every point starts at 50. A point whose pull is turned right down is passed by.

## Points

How many control points the curve has, from 2 to 64. Dragging never adds a point or moves another one.

- **One more:** The new point is put half way along the longest line between two control points.

- **Fewer:** The last ones are let go.

A closed loop has 3 points at least: with 2, a third is added.

## Thickness

How wide the band is in the curve's plane: half of it lies either side of the curve. The orange dot at the band's side sets it too.

## Depth

How deep the band is: its height as it lies flat. A new spline is 1 microbrick deep, as a footpath is. The orange dot above the band's middle sets it too.

The two size dots are orange so that they are not taken for control points.

## Closed loop

Joins the last point back to the first, so that the curve comes back round and the band is a loop.

## Fill the area the curve encloses

Fills what a closed loop goes round: the floor of a pond, as well as its bank. It is shown only for a closed loop.

## Where the curve comes close to itself

A place where the curve would come back too close beside itself leaves a slot too narrow to build with a smooth outline, and is passed over. As a dot is dragged through such a place, the spline stays as it last was. It follows the pointer again once the two parts are well apart, or run together as one.
