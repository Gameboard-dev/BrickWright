# Bézier Path

A Bézier path is a flat band along a curve through anchors, as a drawing program's path has. Each anchor has two handles, which set how the curve arrives at it and leaves it. The path lies on the ground: turn it to stand it upright.

![A flat band through four anchors, round two bends, laid as rectangles and ramps](../../../docs/images/bezier.png)

Its curve goes through its anchors, and each bend is set by hand. A spline's curve differs: it is smooth of itself, and only drawn towards its dots.

## Anchors

How many anchors the path has, from 2 to 32. Each anchor has a blue dot on the curve. Drag the dot to move the anchor, and its handles come with it.

- **One more:** The new anchor is put on the curve, half way along its longest stretch, and the curve stays where it was.

- **Fewer:** The last ones are let go.

## Handles

Take hold of an anchor's dot to choose it, and its two handles show. Each is a dot of its own, joined to the anchor by a thin line. Drag a handle's dot to set how the curve arrives at the anchor or leaves it. Click anything else and the handles are put away again, so the path shows one anchor's handles at a time.

- The curve heads for the handle, and the farther the handle is from its anchor, the wider the bend.

- Two handles in one line through their anchor make a smooth bend. Any other way, they make a corner.

- A handle at its anchor does nothing.

## Thickness

How wide the band is in the curve's plane: half of it lies either side of the curve. The orange dot at the band's side sets it too.

## Depth

How deep the band is: its height as it lies flat. A new path is 1 microbrick deep. The orange dot above the band's middle sets it too.

The two size dots are orange so that they are not taken for anchors.

## Closed loop

Joins the last anchor back to the first, so that the curve comes back to its first anchor and the band is a loop.

## Fill the area the curve encloses

Fills what a closed loop goes round: the floor of a pond, as well as its bank. It is shown only for a closed loop.
