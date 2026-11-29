# Pyramid

A pyramid slopes from a base on the ground up to an apex. Its base is a rectangle or a triangle, and it can be hollow. A new pyramid is hollow.

![A pyramid of four bricks: four hips meeting at the top, one on each quarter of the base](../../../docs/images/pyramid-even.png)

## Shaping it in the view

A pyramid has a blue dot on each side of its base and one on its apex. Each dot moves its own side. With Shift, any dot resizes all of it in proportion: its width, its depth and its height grow as many times over as the dot's own size, so it keeps its shape.

## Base

The shape of the base.

- **Square:** A rectangle, built exactly of the game's corner bricks.

- **Triangle:** Three equal sides, one of them along x. Its faces lean at angles no brick has, so each face is flat and lies on a grid of its own. Its height is the nearest to Height that a whole number of microbricks up the slope gives.

## Size along X

How long the base is along x. An odd size puts the apex over the middle of a microbrick, which gives the pyramid a ridge one microbrick wide.

On a triangle the size along x is even, so that the apex is over a whole microbrick of each face. An odd size is raised by one.

## Size along Y

How long the base is along y. An odd size gives the pyramid a ridge one microbrick wide, as along x.

A triangle's size along y is set from its size along x, so that its three sides are equal: it is the size along x times 0.866, rounded.

## Height

How high the apex is above the base.

## Hollow

Leaves only the pyramid's surface, open underneath.

On a square, the wall is one step of the slope thick. The number of steps divides half of each base size and the height, and it is the largest such number up to 16. More steps make a thinner wall of smaller bricks. Sizes that share no such number are moved to the nearest sizes that do.

**Example:** Sizes of 24, 24 and 16 give 4 steps, and a wall 3 microbricks wide at the foot.

On a triangle, the faces are a shell either way. Without Hollow, a floor a microbrick thick closes it underneath, and Hollow leaves the floor out.
