# Grids

Every form stands on a grid. A grid holds one form or several, and the panel lists every grid with the forms on it. Two rules, the game's own, decide everything else:

- **A form keeps to its grid.** On its grid a form stands on half microbricks, as the game places a brick, and turns only by quarter turns, so its bricks stay on the lattice of every other brick of that grid. Its sizes are whole microbricks, as the game sizes a brick, so a form can stand half a microbrick over from another.

- **A grid is free.** It can stand anywhere, at any angle, and it carries its forms with it.

So there are two kinds of turning. To lean something by 30 degrees, turn its grid. To stand a form on its side within a build, give it a quarter turn.

**Example:** A cube and a circle are on one grid. Set Select to Grids, hold {key:rings} and drag a ring by 23.7 degrees: both forms lean together and still fit each other exactly. Then set Select to Forms, select the circle and tap {key:rings}: only the circle turns, a quarter turn about the grid's upright axis.

## The list of grids

The panel lists each grid with its forms beneath it.

- **Click** a form's row to select that form alone. The camera moves to take it in, as Reset Camera does.

- **Shift and a click** on a row adds that form to the selection, or takes it out if it is selected already, as in the view. The camera stays where it is.

With Select set to Grids, a row stands for every form on its grid.

## Level and rotated grids

- **Level,** listed as Grid 2: The grid is the world's own. It is not turned and stands on half microbricks, and its bricks go to the game as ordinary bricks.

- **Rotated,** listed as Grid 2 (Rotated): The grid is turned, or stands between the world's half microbricks. It goes to the game as a grid of its own, frozen at its place and angle.

**Reset Rotation** takes away a grid's turn, so that its forms lie along the world's grid again. The grid is levelled about the middle of what is on it, and then moves to the nearest half microbrick.

**Move to New Grid** moves the selected form onto a new grid of its own, exactly where it stands, so that it can be moved and turned apart from the forms it shared a grid with. It is shown while Select is set to Forms.

## A grid's position and rotation

With Select set to Grids, the panel shows the selected grid's Position and Rotation, which can be typed in.

- **Position:** Where the grid stands in the world, in microbricks, to a hundredth of a microbrick. A level grid put between half microbricks becomes a turned grid. A turned grid's x and y are the middle of what is on it, and its z is the height of its lowest point above the ground, so z 0 rests it on the ground.

- **Rotation:** Angles in degrees about x, y and z, each from -180 to 180, where 0, 0, 0 is level. The grid turns about the world's x first, then y, then z, and about the middle of what is on it, which stays where it is.

## Forms on one grid do not overlap

The game cannot have two bricks of one grid in the same space, so the editor keeps forms on one grid apart. Only a brick's solid counts: two sloped bricks may share a box where their slopes meet flush, so a ramp turned over fits against another. Forms on different grids may overlap, and so may grids.

- A form dragged along the ground over another climbs onto it, and onto anything stacked on that, following its slopes. Past it, the form comes down to the height it was dragged from.

- A form moved any other way, by Shift and a drag or by an arrow, stops where it last stood clear.

- A form that grows pushes the forms it would overlap out of its way, and one undo takes back the change and the pushes.

- A form added or pasted where others stand is set down on top of them.

The opening of a ring or an arch is free, so a form can stand inside it.

## Select

What the keys and the mouse act on in the view.

### Forms

The keys and the mouse act on single forms.

- **Click** a form to select it.

- **Drag** it to move it on its grid by half microbricks.

- **Hold {key:arrows}** to show arrows along the grid's axes that move it the same way.

- **Tap {key:rings}** for a quarter turn. **Hold** it to show the box whose faces stand the form another way.

- **Drag the blue dots** to resize it. With several forms selected, a dot of one resizes every selected form that has a dot for the same setting on that side, by the same number of microbricks, or with Shift in the same proportion.

### Grids

The keys and the mouse act on whole grids.

- **Click** a form to select its whole grid. The panel then shows the grid's settings alone.

- **Drag** it to move the grid, with everything on it, anywhere over the ground.

- **Hold {key:arrows}** to show arrows that move it along one axis of the world.

- **Hold {key:rings}** to show the rings, which turn it by any angle.

## Add To

Where a form you add is put.

- **Same Grid:** The selected form's grid. With no form selected, the grid a form was last selected on, or the first grid there is. Forms on one grid move and turn together, and each keeps to the grid's lattice.

- **New Grid:** A grid of its own, which can be moved and turned freely, apart from every other grid.
