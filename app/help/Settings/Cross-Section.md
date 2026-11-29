# Cross-Section

Cross-Section is the shape you would see if you sawed straight across a band. A circle, a torus, an arch, a spline and a Bézier path are bands. A band is as wide as its Thickness and as deep as its Depth, and Cross-Section says what fills that rectangle.

![A winding band with a round cross-section: upright sides, a level top and sloped bricks between them](../../../docs/images/spline-tube.png)

## The choices

- **None:** The section is the rectangle itself, a band with square edges.

- **Round Tube:** The band is rounded with sloped bricks. Its section is an octagon: an upright wall each side, a level top and foot, and a chamfer between that goes one microbrick in for each one up. Seen from above it is as round as a flat band. A circle with a round tube is a torus.

- **Stepped Bands:** The oval that fits in the rectangle, built of level bands a microbrick deep that step in towards the top and the foot.

## Depth

Choosing Round Tube or Stepped Bands makes the band as deep as it is thick, since a rounded section is round only then. A path starts a microbrick deep, and at that depth it would show no rounding at all. Choosing None again puts the depth back to what the form starts as.

## Steps

A microbrick is the least a brick can be deep, so a band in stepped bands has no more steps than its depth has layers for. A band 4 deep has four layers and one step each side of its top and of its foot. A deeper band has more steps.

## Corners

The Round Tube's chamfer goes round every corner of an arch, a spline or a path, so their square corners are cut off by as much as the chamfer is deep. A pointed arch's tip is a little blunter and lower.

## Small tubes

A circle's round tube is at least 3 microbricks thick and 2 deep, which leaves room for a chamfer and a top. A round tube too small for its sloped bricks to fit the lattice is built in stepped bands.
