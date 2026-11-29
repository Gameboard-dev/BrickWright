# The editor

The editor holds a document: grids, and the forms on them. Each form has its settings, its place on its grid and its colour. Bricks are never kept. They are built from the document whenever it changes, and built again when a save is opened.

The mouse and keys are listed in [usage.md](usage.md).

## The panel

<img src="images/editor.png" width="700" alt="The editor: the panel down the left side, with the Add list, the grids and the torus's settings, and a torus in the view with its blue dots">

The editor with a torus selected (`--scene torus:24x8x8x0x0 --panel`).

The panel on the left has, from the top:

- **Controls** and **Graphics**, side by side. Controls opens the menu of keys and mouse controls, where each key can be changed (see [usage.md](usage.md) and the controls menu below). Graphics opens the menu of how the view is drawn (see the graphics menu below).
- A line of counts: "N bricks, N faces, N ms a frame". The bricks are those the forms make, the faces are those that can be seen and are drawn, and the time is a running mean of the time from one frame to the next. The time is brought up to date twice a second, so that the panel stays the same from frame to frame while the camera moves, and is not sent to the card again (see [renderer.md](renderer.md)).
- **Add**: a list of the forms, each a small picture with its name. It shows one row and scrolls to the rest; drag its bottom right corner down to show more rows at once. The box above the list searches it: type part of a name, and only the forms with that in their names are listed. Click a picture to add that form, or drag it into the view. While it is dragged over the view, the form itself is shown where it would stand: with its middle under the pointer, on the plane of the grid it goes on, or on the ground where it gets a grid of its own. Let go there and it is added; let go anywhere else and nothing is added. The new form is selected. The pictures are drawn by the renderer from each form's own bricks ([app/src/thumbs.rs](../app/src/thumbs.rs)), so a new form needs no picture made for it. A picture is drawn the first time its place in the list is seen, so starting the editor draws only the row that shows.
- **New forms go on**: one choice that every added form follows. **The same grid** puts a new form on the selected form's grid, beside the forms already there. **A new grid** gives it a grid of its own. With no form selected, The same grid means the grid a form was last selected on, or the first grid there is.
- **Work on**: what the view's keys and the mouse act on, **Within a grid** or **Whole grids** (see the section on the two ways of working below).
- **The grids**, each with its forms beneath it, one row each, in the order of the alphabet. Click a row to select the form; Remove takes it away. The arrow by a grid's name folds its list away, and the Collapse All button at the right of the word Grids, a square with a bar across it, folds every list away. Every box for a number takes what is typed when it is left or Enter is pressed, so that a number changed as it is set is not put back into the box while it is typed. A list of more than about eight forms scrolls.
- **The selected form's settings**, then its place on its grid and its colour. These show only within a grid: for whole grids the panel shows the grid's settings alone.
- **The selected form's grid**: whether it is level or turned, where it stands, and the buttons Own grid and Level the grid.
- **To Brickadia**: Save as World (see [export.md](export.md)). Copying is done with Ctrl+C in the view.

Hold the pointer over any control to read what it does.

Four white buttons stand over the top right corner of the view, one under another: Ruler, Reset Camera, Multi-select and Box Cut. Multi-select is described under moving in the view, and Box Cut below the settings, with flipping, which a held key does.

**Ruler** draws two rulers on the face of the selected form's box that the camera is looking at: the face most nearly turned towards it. One runs across that face, along its lower edge, and reads from left to right. The other runs up it, along its left edge, and reads from the bottom up. Each lies flush with its edge and reaches from one end of it to the other. As the camera moves round the form, the rulers move to the face it comes to look at. Each ruler is drawn leaving out whatever part of it is behind a form, with a tick for every microbrick and the distance written at regular ticks; the button is tinted while the rulers are shown. While Ruler is on, a double click on a brick puts the rulers along that brick alone, which gives its length, width and height; a click on the form puts them back along the whole form, and so does changing the form. **Reset Camera** puts the camera back where it takes in the selected form, or its whole grid where whole grids are worked on. It looks down on it from its front right corner, at the low y and high x side of its grid, along the diagonal that is at the same angle to x, y and z: 45 degrees round and about 35 degrees down on a level grid. Undo and redo have no buttons: they are Ctrl+Z and Ctrl+Y.

<img src="images/editor-rulers.png" width="700" alt="An arch with its rulers on, one up its side with a tick for every microbrick and numbers every five, and the three arrows that move it: red for x, green for y and blue for z">

An arch with Ruler on and the arrows key held (`--scene arch --panel --show rulers,arrows`, in a build for development).

### Settings come from a table

The panel has no code for any one form. Each form declares its settings once, as a table, in its own file. This is the cube's, from [core/src/form/cube.rs](../core/src/form/cube.rs):

```rust
form! {
    /// A box.
    Cube, "cube" {
        /// Its size along x, in microbricks.
        width: SIZE => 17,
```

Each row gives a setting's key, its kind and range, and its usual value. The panel draws a row of controls from each row of the table. Saves, the MCP tools and the launch arguments read the same table, so a new setting appears in all of them at once. Its label and help are in [app/languages/en.json](../app/languages/en.json) under the same key.

The panel shows a setting only while it does something. A row of the table says when its setting is used, and a row that says nothing is always shown. A wall's thickness is shown only while Hollow is ticked. A row can also name a section, whose rows the panel would fold away under its name. The only section so far is `cut`: its rows are the blocks that the Box Cut tool cuts out of a form, and the panel never shows them. It shows the Remove cuts button in their place once there are any.

A spline's control points each have a blue dot, at the height of the band's top, and a thin line joins each dot to the next. The curve is drawn towards the dots and does not pass through them, but for the two ends of an open spline: it touches the middle of each line and bends inside each dot. A dot is dragged to move its point along x and y. Nothing else moves, and the spline keeps the number of points it has: **Points** in the panel sets that, from 2 to 64, and a point added goes half way along the longest line between two. Taking hold of a dot chooses its point, and a double arrow appears over it, lying the way the curve runs past. The arrow shows the point's pull, which is how hard the point draws the curve towards itself. The wheel turned away from you raises the pull: the arrow grows and the curve comes closer to the point, into a sharper bend. Turned towards you it lowers the pull, and the bend is wider and gentler. While a point is chosen the wheel does not zoom the view, wherever the pointer is, and words at the bottom right of the view say what the wheel does. A click on anything else lets the point go, and the wheel moves the camera as before. A number typed into a field of the panel is taken when Enter is pressed or the field is left, not a digit at a time. Two orange dots set sizes of the whole band: the one above the middle of its box sets its Depth, and the one at the middle of the box's far side its Thickness. They are orange so that they are not taken for control points. Over a control point the pointer is the four arrows of a move, since the point moves both ways.

A spline whose curve comes back close beside itself leaves a slot between its two legs too narrow to build with a smooth outline. Such a place is passed over: as the dot is dragged through it the spline stays as it last was, and it follows the pointer again once the legs are well apart or run together as one.

A **Bézier Path** is a band along a curve through anchors, each with two handles, as a drawing program's path has. An anchor's blue dot is on the curve, and moves the anchor with its handles. Taking hold of an anchor's dot chooses it, and its two handles then show: each a dot of its own, joined to the anchor by a thin line, which sets how the curve arrives at the anchor or leaves it. A click on anything but the anchor and its handles puts them away again, so a path shows the handles of one anchor at a time. Of a handle: the curve heads for the handle, and the farther off the handle is the wider the bend. Two handles in one line through their anchor make a smooth bend, and any other way a corner. **Anchors** in the panel sets how many there are; one added goes on the curve, half way along its longest stretch, and the curve stays where it was. It differs from a spline in that its curve goes through its dots and each bend is set by hand, where a spline's curve is smooth of itself and is only drawn towards its dots.

A **Circle** and a **Torus** are one form under two names, with one set of settings: the Torus starts with a round tube. The grid list and the panel name each by what it is now: a Torus while its Cross-Section is Round Tube, an Ellipse while it is stretched into an oval, and a Circle otherwise. An Ellipse is only a name, not a form in the Add list: a circle dragged into an oval is listed as an Ellipse, and made round again as a Circle. A **Sphere** is named the same way: an Ellipsoid while its three sizes are not all alike, and a Sphere when they are.

**Radius**, which a circle, an ellipse and a torus have, is shown while the circle is round. Stretched into an oval by the dots on its sides, it shows **X** and **Y** in its place: how far the oval reaches from its middle along each, to the middle of its band. Made the same, X and Y are a radius again. A setting shown so, added to another, is kept and given to MCP as itself: X is the radius and the stretch along x (`wide`), and it is the stretch that is kept.

**Cross-Section**, which a circle, a torus, an arch, a spline and a Bézier path have, is the section across their band. The band is as wide as its Thickness and as deep as its Depth, and its section is that rectangle with **None**. **Round Tube** rounds it with sloped bricks: its section is an octagon, with an upright wall each side, a level top and foot, and a chamfer between, and from above it is as round as the flat circle. **Stepped Bands** builds the oval from level bands, each narrower than the one nearer the middle by a whole microbrick or more on each side. A band is a microbrick deep at the least, since that is the least a brick can be, so a band 4 deep has four layers and one step each side of its top and of its foot, and a deeper band has more. A **Torus** is a circle that starts as a round tube 5 across, round a circle of radius 10: it has the circle's settings and its dots, and is listed beside it. A round tube is stretched by the dots on its sides as a circle is. It is then as thick as asked where it crosses each axis. With Shift, a side's dot of a round tube resizes all of it in proportion: the tube is first made round, as deep as it is thick, and then its radius, thickness and depth grow together, so a torus keeps its shape at any size. Choosing Round Tube or Stepped Bands makes the band as deep as it is thick, since a rounded section is round only so; a path, which starts a microbrick deep, would show no rounding at all. Choosing None again puts its depth back to what the form starts as.

**Preset**, which a revolve has, is a list of outlines to start from: bell, bowl, bulb, jet, tube, vase and vortex. Choosing one moves the four control points to that outline and sets the wall's Thickness to what suits it (4 for the vortex and 8 for the others). The form stays resting where it was, its lowest point at the height it had, so a bell chosen over a vase sits on the ground as the vase did. It changes nothing else, and the dots can then be dragged as before. With Shift, a control point's dot resizes the whole revolve: every point moves out from the axis and up from the ground in proportion, as far as the dot does, so the outline keeps its shape.

**Remove cuts** shows in the panel, on a row named Cuts, once a part of the form has been cut out with the Box Cut tool (below). It takes every cut away, so the form is whole again; undo takes back one cut at a time.

**Box Cut** is a white button at the top right of the view, under Multi-select. It cuts a part out of the selected form by up to three planes, one across each of its axes: X first, then Y, then Z. While it is on, the corner of the view says what to do next, under short headings.

1. Move the pointer over the form. A line round its surface shows where a plane across X would go: red for X, green for Y and blue for Z, as the axes are coloured. Rows of black lines, edged in pale, show every other place the plane can go as it snaps now; a brick's own edges are grey with no pale edge. Click to keep the plane there.
2. The planes kept so far split the form into parts: two after one plane, four after two, eight after three. The part under the pointer is darkened. Click it to cut it out, which ends the tool.
3. A right click passes over the step the tool is at: the plane, or the cut. Passing over the cut keeps the plane and goes on to the next axis, whose plane splits the form further. A right drag still turns the camera.
4. Escape leaves the tool with nothing cut. So does a click on another form or on the ground, which then selects that form, or nothing, as any click does.

A plane snaps to the middle of the form at first. The wheel turned forward snaps it more finely, to quarters, then eighths, and on down to whole microbricks; turned back, more coarsely again. Wherever it snaps, the plane is put on the nearest whole microbrick, where the cut's edge will be. The axes are those of the form as it stands on its grid. A cut is kept as shares of the form's box, so it grows with the form: a sphere with its lower half cut out stays a dome however it is resized. A form has room for 8 cuts, and the button is grey for a form that has used them all.

**Flipping** is done with the F key held. While F is down, three buttons, X, Y and Z, show on a small dark ground where the pointer was: the axes of the selected forms' grids. A click on one flips every selected form along that axis: each becomes its mirror image about the middle of its box, so an arch flipped along Z stands on its crown. Clicked again, it flips back, and one undo takes back each click. Letting go of F hides the buttons; let go with the pointer over one, and that flips along it too, unless a click already flipped during that hold. It does what `/flip` does in the console, and the key can be changed in the Controls menu, where it is called Flip.

### When a setting cannot be built

Some combinations of settings cannot be built. A pointed arch is two arcs that meet at a point, and they cannot meet lower than half the arch's span. The editor then builds the nearest thing it can and sets the control to what it built: a pointed arch 40 wide asked to rise 12 is built with a rise of 20, and Rise shows 20. Nothing is said about it. As a side is dragged, sizes that cannot be built are passed over, and the controls always show what stands in the view.

## Grids

Every form is on a grid. The rule that decides everything else is the game's own:

- **A grid is free.** It can stand at any place and at any angle, and it carries its forms with it.
- **A form keeps to its grid.** On its grid a form stands on whole microbricks and turns only by quarter turns, so its bricks stay in line with every other brick of that grid.

These are two different kinds of turning, and the editor keeps them apart. To turn something by 30 degrees, turn its grid. To stand a form on its side within a build, give it a quarter turn.

A small example. A cube and a circle are on one grid. Choose **Whole grids** in the panel's Work on, hold R and drag a ring of the gyroscope by 23.7 degrees: the grid turns, so both forms lean together and still fit each other exactly. Then choose **Within a grid**, select the circle and tap R: only the circle turns, by a quarter turn about the grid's upright axis, and the cube stays as it was.

Forms on one grid do not overlap, since the game cannot have two bricks of one grid in one place; forms on different grids may ([core/src/overlap.rs](../core/src/overlap.rs)). Two forms overlap where a brick of one shares any space with a brick of the other. A brick's whole box counts, so a sloped brick's empty corner is not free, but the opening of a ring or an arch is: a form can stand inside it. The editor keeps the rule three ways. A form dragged over another is passed over it: it stays where it last stood clear while the pointer is over the other, and goes on once the pointer is past, and the other form does not move. The same holds for the arrows, for forms selected together, and for a place typed in the panel, which is refused in words. A form that grows, by its dots, the panel or a turn, pushes the forms it would overlap out of its way, each the shortest way that clears it, along x or y either way, or up, and a form pushed into a third pushes that one too; one undo takes back the change and the pushes. A form added or pasted where others are is set down on top of them.

A grid that is not turned and stands on whole microbricks is **level**. A level grid is the world's own grid, and its bricks go to the game as ordinary bricks. Any other grid, turned or at a place between whole microbricks, goes to the game as a frozen grid of its own (see [export.md](export.md)). Grids may overlap each other.

The panel's buttons for grids:

- **New forms go on** says whether a form you add joins the selected form's grid or gets a grid of its own.
- **Own grid** moves the selected form onto a new grid of its own, exactly where it stands, so that it can be moved and turned apart from the forms it shared a grid with.
- **Level the grid** takes away the grid's turn. The grid is levelled about the middle of what is on it, as it is turned about that middle, so a grid that stood on the ground before it was turned stands on the ground again. It then moves to the nearest whole microbrick.
- **A grid's place** is shown in the panel, as three numbers, only where whole grids are worked on: within a grid it is its forms that are moved. The numbers put the grid exactly where they say, to a hundredth of a microbrick; a level grid put between whole microbricks becomes a grid of its own. Dragging a grid in the view keeps a level grid on whole microbricks. Below it is the grid's **Turn**, as angles in degrees about x, y and z, each from -180 to 180: about x first, then y, then z, each about the world's axes; typed in, the grid turns about the middle of what is on it, which stays where it is. **Own grid** is shown only within a grid, where it gives the selected form a grid of its own. Forms clicked while whole grids are worked on do not glow: the box of each grid selected is drawn instead.
- **A turned grid's place** is shown as the middle of what is on it along x and y, and as the height of its lowest point above the ground along z, so z 0 rests it on the ground. A form's own place is along its grid's axes, in whole microbricks, and is tilted with the grid. A form that is alone on a turned grid takes the grid with it when it is dragged, so it follows the pointer over the ground; with other forms on the grid, it moves along the grid's own axes.

The grid's code is in [core/src/document.rs](../core/src/document.rs).

## Moving, turning and resizing in the view

The arrows, the box of faces and the gyroscope are drawn only while their key is held, so the view stays clear the rest of the time. The keys named here are the usual ones; the Controls menu changes them.

- **Drag a form** by its bricks to slide it on its grid, along the ground, by whole microbricks. Hold Shift to move it up and down instead; a line at the bottom right of the view says so while you drag. Dragging a form also selects it.
- **Multi-select** is a white button at the top right of the view, under Reset Camera: a tool that is put away again once used. Press it, then drag in the view to draw a rectangle: every form whose middle is in it is selected with those already selected, and the tool goes off. While it is on, a click on a form adds it to the selection or lets it go, and no dot or form is dragged. Shift is left to its other uses. Within a grid these are single forms, and they can be on different grids: two of the forms on one grid and one on another. For whole grids, a form stands for every form on its grid, so whole grids are selected. Forms selected together are shown by their dots and do not glow, and the panel shows the settings of the last one selected.
- **Shift and a click** on a form selects it with those already selected, as the tool does, and shows its settings; Shift and a click on a form already selected lets it go. A click without Shift, on a form or on nothing, selects that alone.
- **Forms selected together** each show their dots, and any of them can be taken hold of. Within a grid, holding the arrows key shows each one's arrows, and holding the turning key each one's box of faces; a tap or a choice of face turns them all, in one step of undo. Dragging one of them, by its bricks or by an arrow, moves them all as far and leaves them selected. With Shift, a blue dot of one resizes every one in proportion, as many times what it was as the dragged form is along the dot's axis, each about its own middle. For whole grids, every selected grid has its box drawn, and dragging a form, an arrow or a ring moves or turns them all alike: a ring turns each about the same centre. While more than one is selected, a row of tabs above the settings names each: the lit one's settings are shown, and a click on another shows its. A tab goes when its form is no longer selected.
- **Ctrl+C** copies the selected forms, and **Ctrl+V** adds the copies beside where they were copied from and selects them. Forms copied within a grid go on the grid they came from. A whole grid is pasted as a new grid with everything that was on it. Ctrl+C also puts the selected forms on the clipboard as a prefab, to paste in Brickadia with Ctrl+V. While a box of the panel or the console is being typed in, Ctrl+C and Ctrl+V are that box's, for its words. **Delete** removes every selected form.
- **Hold M** to show three arrows: red for x, green for y and blue for z. What they move depends on Work on. Within a grid they stand on the selected form and point along its grid's axes, and dragging one moves the selected forms along that axis by whole microbricks. For whole grids they stand on the selected grid and point along the world's axes, and dragging one moves the grid along that axis, with every form on it. A level grid moves by whole microbricks. A turned grid moves by any distance.
- **Tap R**, within a grid, to turn the selected form a quarter turn on its grid, clockwise seen from above. With Shift it turns the other way. For whole grids a tap does nothing.
- **Hold R**, within a grid, to show a box round the form, which the form shows through, with a face for each of the six ways the form's top can face. Point at a face and let go of R, and the form is turned so that its top faces that way: this is how a circle is stood upright or an arch laid on its back. For whole grids, holding R shows the gyroscope instead: three rings in red, green and blue. Drag a ring to turn the grid about that axis by any angle, with every form on it. The grid turns about the middle of what is on it.
- **The blue dots** on the sides of the selected form resize it. Each dot is drawn as a small blue ball that is seen through a little, resting on its side of the form. A dot behind the form is hidden, and cannot be taken hold of through the form. With the pointer over a dot, the dot lights up and the pointer becomes the resize arrows that lie the way the dot moves. The pointer does the same over an arrow or a ring of the grid. A cube has one on each of its six sides, and each moves its own side by whole microbricks while the opposite side stays where it is, so a floor laid against a wall stays against it. A circle has one on each of its four sides, which stretches it into an oval along that axis, and one on its top for its depth. An arch has dots for its span, its rise and its depth, and one under the middle of each leg for its legs: dragging either down makes both legs longer, and the crown stays where it is. A new arch is set down 8 microbricks above the ground, because the ground would hide the dots under an arch that stands on it. The legs are never shorter than nothing, so they cannot be raised past where the arch's curve begins. A pyramid has one on each side of its base and one on its apex.
- **The pointer** over a form is the four arrows of a move, since a form is moved by taking hold of it. Over a dot, an arrow or a ring it is instead the arrows of the way that dot moves.

- **Shift and a blue dot** resize the form evenly about its middle, with no stretch: each side moves out as far as the one opposite it, and the foot as far as the top. A cube grows along all three axes. A sphere is first made as large every way as the dot's own size, so it becomes round, and then grows. A circle's side dot grows its radius and its top dot its depth, upward and downward alike; an arch's span and rise grow together. Any dot of a pyramid or a cone resizes all of it in proportion: its width, its depth and its height grow as many times over as the dot's own size, so it keeps its shape. A circle's and an arch's thickness stay as they are: that is set in the panel. Shift is read all through the drag, so it can be pressed or let go part-way. A stretched circle has a **Make round** button in the panel, which makes it as wide both ways as its longer side.

A whole drag is one step of undo.

Which dots a form has is also declared by the form, beside its table.

## Two ways of working: within a grid, or on whole grids

There are two levels to build at, and the panel's **Work on** dropdown chooses which the view's keys and mouse act on.

- **Within a grid** is for the forms on a grid. A form keeps to its grid's lattice: whole microbricks and quarter turns. Clicking a form selects it. Dragging it moves it by whole microbricks. Holding the arrows key shows arrows along the grid's own axes, which move it the same way. A tap of the turning key is a quarter turn, and holding it shows the box whose faces stand the form another way. The blue dots resize it.
- **Whole grids** is for a grid with everything on it. A grid can stand anywhere in the world at any angle. Clicking a form selects its whole grid, and the panel shows the grid's settings only. Dragging moves the grid over the ground. Holding the arrows key shows arrows along the world's axes, which move it along one. Holding the turning key shows the rings, which turn it by any angle.

## The console: flip and the ground's grid

Some things are done now and then and would otherwise each need a button. They are typed instead. Flipping can be done with a held key as well (see above). Press the key under Escape (`` ` ``) in the view and the console opens at the top left of the view: a line to type on, with what was typed and answered above it. Every command begins with `/`; a line without one is no command, and the console says so. Enter carries the line out, and the console stays open for the next. The up arrow brings back the command entered before, and again the one before that; the down arrow goes forward again, and past the latest it leaves the bare slash. The same key closes it, and so does Escape. A command that cannot be carried out is answered with what to type instead.

| Command | What it does |
|---|---|
| `/flip x` | Flips the selected form along that axis of its grid (`x`, `y` or `z`): it becomes its mirror image about the middle of its box. Typed again, it flips back. |
| `/grid`, `/grid 2` | Hides the grid on the ground, or shows it. The editor starts with it shown, one microbrick to a cell. With a number, its cells are that many microbricks across. Every tenth line is heavier. |
| `/brickcount` | Says how many bricks the build is. |
| `/gridcount` | Says how many grids the build is, as it goes to the game: the world's own grid, if anything is on it, and each turned grid. Grids that are turned alike and whose microbricks line up are counted as the one grid they are made into. |
| `/debug grids` | Looks into grids, or stops. While it is on, a line at the bottom left of the view says so. Point at a form, and that form and every other form on its grid glow white, with their own colours still showing, and a white frame is drawn round the grid's box. |
| `/clear` | Wipes away what was typed and answered in the console. |
| `/set_preview` | For working on the editor itself, and there only in a build for development (`--features dev`, see [usage.md](usage.md)): shows the selected form's box, and the face, edge or corner clicked is where its kind's picture is taken from; the form as it is now is what its kind starts as. See below. |
| `/help` | Lists the commands. |

A small example: select an upright arch and type `/flip z`. It stands on its crown, in the same box. Turning, undo, redo, removing and fitting the view have keys and buttons of their own, so they are not commands.

Flipping is done to the form's exact outline, before it is laid on the grid, so a flipped form is laid out with the same care as any other, and its bricks are the mirror image of the unflipped form's. A form remembers its flips along its own axes, so turning it afterwards turns the whole of it.

The console closes with the key that opened it, with Escape, or with a click anywhere outside it.

The commands are the rows of one table in [app/src/console.rs](../app/src/console.rs), and what each does is in [app/languages/en.json](../app/languages/en.json) under `console`.

### What a form starts as, and its picture

Each form starts with the usual values of its table, but where its preview says otherwise, and its picture in the panel is taken as the preview says ([app/src/previews.rs](../app/src/previews.rs)). The previews are kept in [app/assets/previews.json](../app/assets/previews.json), which is built into the editor, and every form has one. A preview holds the settings that differ from the form's table, and where the camera stands for the picture. A torus, for example, is a circle by another name whose preview makes it a round tube 5 across, round a circle of radius 10:

```json
"torus": {
  "view": [0, 0, 1],
  "settings": { "radius": 10, "thickness": 5, "depth": 5, "profile": "tube" }
}
```

The camera is at one of twenty-six places round the form's box: the middle of one of its six faces, the middle of one of its twelve edges, or one of its eight corners. It is written as which way it is from the middle along x, y and z: `[0, 0, 1]` is over the middle of the top, `[1, 0, 1]` the middle of the top edge at high x, and `[1, -1, 1]` the corner at high x, low y and the top. The way from the box's middle to the camera leans towards the box's thinnest sides, which are the faces that show a flat form: along each axis it is one over the square root of the box's half size that way. A cube's corner is seen along its diagonal, an arch's top corner from 20 degrees round from its front, and a path lying flat from well above it, where the corner of its own box would see either nearly edge on; a face is seen square. The camera stands back as far as it takes to see all of the box. The picture is framed on the form's bricks, not on its box ([app/src/fly.rs](../app/src/fly.rs), `Fly::fitting`): the camera is aimed at the middle of where the bricks' corners fall across the picture and up it, and stands as near as lets them all in. A round form such as a vase then fills its picture, where framed on its box it would leave the box's empty corners round it. A choice is written as its word, any other setting as its number, and a form that starts as its table says has no settings at all. Numbered settings set alike in a row, such as a path's anchors, are one line: `"in_y_1-4": 12`.

`/set_preview` makes a preview from the selected form as it is now. The console makes way, and the form's box is drawn as white lines. The place under the pointer glows: a corner if the pointer is within 16 points of one, else an edge if within 10 points of one, else the face it is over that is nearest the eye. A click on that place is where the picture is taken from, as the form's own frame has it, so a form that is turned or flipped is pictured as it is before that; Escape, or a click on nothing, stops. Only the settings it takes to make the form again are kept: those the editor would set to as much anyway, such as a path's anchors past its last, which follow the last, are left out. The previews file in the folder the editor was built from is written, with the other forms' previews as they were, and the form's picture in the panel is taken again. Forms added from then on start as the preview. The file is part of the source, so the change is kept by committing it. The command, and all the code behind it, is only in a build for development: a release build and the web page have no `/set_preview`, and `/help` does not list it.

## The ground

The level plane at height 0 is drawn as the ground, as far as the horizon, and it never moves. A new form stands on it. Raise a form on its grid, or raise the grid, and it is seen above the ground, with its shadow beneath it while the Graphics menu's Shadows is on. The ground is the game's ground too: Save as World keeps every form as far above it as it is here (see [export.md](export.md)).

It is drawn by [render/src/shaders/ground.wgsl](../render/src/shaders/ground.wgsl), which works out for each pixel where its line of sight meets the plane, so the ground has no edge and costs the same however far it reaches.

## The camera

The camera is flown, as in the game. W, A, S and D fly it forward, left, back and right, and E and Q raise and lower it. Forward is the way the camera looks, so looking at something and holding W goes to it. It flies 80 microbricks a second, and four times that while Shift is held. It eases to its speed and to rest in a fraction of a second, so a tap of a key is a short glide and not a jump.

A right-drag turns the camera where it stands. It can be turned right over backwards. A middle-drag slides it sideways and up and down, keeping what was under the pointer under it. The wheel moves it nearer to what the pointer is on.

The camera's code is in [app/src/fly.rs](../app/src/fly.rs).

## The controls menu

The **Controls** button at the top of the panel opens a menu over the view. It lists every control: its name, what it does in small text beneath, and its key. Clicking a key and pressing another changes it. The **Usual keys** button puts every control back to the key it had at first. The X at the top right closes the menu, and so does Escape. While the menu is open the keys do nothing in the view, because the next key pressed may be a control's new key.

Each control is one row of a table in [app/src/controls.rs](../app/src/controls.rs). The view asks that table whether a control's key is down, so a key is named in one place. The names and help are in [app/languages/en.json](../app/languages/en.json) under `controls`.

Changed keys are written to `controls.json` in the program's own folder. That file is checked as it is read: only the controls' own names are accepted, each with a key that exists, and no key may be given to two controls. A file that fails a check is not used, the log says why, and the usual keys apply.

## The graphics menu

The **Graphics** button beside Controls opens a menu of how the view is drawn ([app/src/graphics.rs](../app/src/graphics.rs)). It is made as the controls menu is: a row for each setting, with its name, its help beneath, and its control on the right. Only what this computer can do is offered, and a change is seen at once.

- **Smoothing** is how many samples each pixel is drawn with: Off (one sample), 2, 4 or 8. More samples smooth the edges of bricks. Only the counts that this graphics card can draw are listed.
- **View size** is how large the scene is drawn before it is stretched over the view: Full, or 1/2, 1/3 or 1/4 of the view each way. A smaller scene is coarser and quicker to draw. The panel is drawn at full size whatever this says, so it stays sharp.
- **Shadows** is whether bricks cast shadows on each other and on the ground. On DirectX 12 shadows do not come out right yet, so the box is greyed out there and cannot be ticked.
- **Wait for the screen** draws a frame only when the screen shows one, which saves power and stops tearing. Unticked, frames are drawn as fast as they can be.
- **Best for this computer** sets each of these to what suits this computer. On a graphics card of its own that is 8 samples, or the most it can draw under 8; on graphics built into the processor, 4 or the most under 4. Either way it is the view at full size, shadows where they come out right, and waiting for the screen. On the processor it is the view at full size with no smoothing, so that drawing keeps up (see [renderer.md](renderer.md)).

What the card can do is found when it is opened ([render/src/graphics.rs](../render/src/graphics.rs), `Allowed`). The choices are kept in `graphics.json` in the program's own folder, beside `controls.json` (see [usage.md](usage.md)). That file is read as input from outside, as `controls.json` is. Only its known keys are accepted, each of its own type, and a file larger than 4 KB is not read. What it asks for is then held to what the card can do, however the file was written: a sample count the card cannot draw becomes the most it can up to that count. A file that fails a check leaves what is best, and the log says why. The web page keeps no file: it starts with what is best, and a change lasts until the page is closed.

## Colour

The colour button sets the colour of every brick of the form: red, green and blue. **Material** is what the bricks are made of in the game, chosen from the game's own list, which the editor takes from the `brdb` crate and does not keep a copy of. Plastic is the usual one. Every material but Plastic has a slider beneath it, from 0 to 10, as in the game, named for what it does to that material. For Glass and Translucent Plastic it is **Transparency**: 0 is not seen through and 10 is wholly clear. For Glow it is **Glow**, how brightly it glows. For Metallic it is **Reflectivity**, which runs as the game's does: 0 is like a mirror and 10 does not reflect at all. For Hologram it is **Opaqueness**, how opaque the effect is. A form first given such a material starts at 5, the game's usual. The editor's view draws every material alike for now. The web page has no Material list, since it makes nothing for the game. **Pick**, beside the colour button, takes the colour of the next form you click and gives it to the selected one.

## Saves

A save holds the grids and their forms and nothing else, as readable JSON:

```json
{"brickwright": 2,
 "grids": [{"id": 0, "at": [0, 0, 0], "turn": [0, 0, 0, 1]}],
 "forms": [
  {"id": 0, "grid": 0, "form": "cube", "at": [0, 0, 0], "quarter": 16,
   "flip": [false, false, false],
   "colour": "#d6d0c4ff", "material": 0,
   "settings": {"width": 17, "depth": 17, "height": 17}}]}
```

A grid's `at` is where it stands in the world, in microbricks, and its `turn` is a quaternion (x, y, z, w), where 0, 0, 0, 1 is level. A form's `at` is its place on its grid. Its `quarter` is one of the game's 24 orientations, which are all the ways of turning by quarter turns; 16 is not turned. Its `flip` says, for the form's own x, y and z, whether it is flipped along that axis, as the Flip tool does. Its `material` is the place of its material in the panel's Material list: 0 is Plastic, 1 Glass, 2 Translucent Plastic, 3 Glow, 4 Metallic and 5 Hologram. The last two digits of `colour` hold the material's slider, where a material has one ([app/src/saves.rs](../app/src/saves.rs)).

A save has no file of its own. It is kept inside the game's own files that the editor writes: the prefab that Ctrl+C puts on the clipboard, and the world that Save as World writes. Each holds the bricks for the game and, as one more entry that the game passes by, the save shown above. So one file is the build for the game and the save for the editor.

To open one, drop the `.brz` or `.brdb` file on the window, or copy the file in Explorer and press Ctrl+V in the view. Its forms are added to what is there, where they stood, and are selected. The save is what is opened, and the file's bricks are not looked at.

A prefab or a world made in the game has no save in it, so its bricks are read. Each brick the editor has a shape for comes in as it is. They stand with the forms and go out with them, but they are bricks and not forms, and cannot be edited. Bricks of kinds the editor has no shape for are left out, and a window lists them by the game's own name for each kind, with how many of each. Bricks on grids of their own, such as a vehicle's, are not read yet, and the window says how many.

A file is checked as it is opened. It may be at most 1 GB, at most 2,000,000 bricks are read from it, and the save in it may be at most 8 MB. Only the keys shown above are accepted in the save, and each value must be of its setting's kind and within its range. A file that fails any check is refused with the reason, and nothing is changed.

## Notices

What the editor has to say goes over the foot of the view as a notice ([app/src/notices.rs](../app/src/notices.rs)): what was done, as a file opened; why something could not be done, as a form moved onto another; and what the program had to give up to run on this computer. A notice of what was done goes after 4 seconds, and one of why something was refused after 8, long enough to read a line or two. A warning stays until its X is pressed, since it stays true while the program runs. The same words twice are one notice, shown afresh, and at most four are shown, the newest at the bottom. Every message goes through this one place, so they all look and behave alike.

The warnings are about the graphics card. Brickwright draws with Vulkan on Windows and Linux. A Windows computer without Vulkan, as a virtual machine or a remote desktop often is, draws with DirectX 12 instead. A computer with no graphics card that can draw draws on the processor: with Windows' own software renderer, WARP, on Windows, and with Mesa's lavapipe on Linux. Each says so in a warning, and in the log. On the processor the view is drawn at full size with one sample a pixel, so the edges of bricks are jagged and drawing keeps up. A card that cannot smooth the edges of bricks draws them jagged, and says that too. What is built is the same in every case. On DirectX 12, which WARP is, shadows do not come out right yet, so they are off, and the Graphics menu's Shadows box cannot be ticked.

## Work that takes long

Opening a file and saving a world can take a while when the build is large, so each is done away from the window, which goes on drawing ([app/src/task.rs](../app/src/task.rs)). While one is under way, a bar stands at the top right of the view, under the tools, with what is being done above it and the time left beneath it. The time left is worked out from the time taken so far and the share still to do. It is written in hours, minutes and seconds, each only if it is not nothing: "5 secs", "2 mins, 5 secs", "1 hr, 3 secs". One such piece of work is done at a time. Asking for another while the bar is showing is refused, with a notice that says to wait for the bar to finish.

A form is built away from the window too ([app/src/stage.rs](../app/src/stage.rs)), so resizing a very large form never holds the window still. Until the new shape is built, the form is shown as it last was, where it last was. One build runs at a time. When it comes back it is shown, and the form is then built as its settings stand by that time. So during a long drag the view keeps moving, one finished build after another, sizes the drag only passed through are never built, and once the drag stops the form as it was left is at most two builds away. A build that goes on for more than a third of a second shows the same bar, with the time left taken from how long the last build took. Pictures taken with `--screenshot` and by the MCP tools build in place, so they always show the forms as they are.

## How it is put together

The pieces every part of the interface is drawn with are in one file, [app/src/ui.rs](../app/src/ui.rs): a window's frame with its title and its X, the console's frame, and bold and small text. The controls menu and the console are both made of them.

Everything that changes the document is a command, defined in [app/src/editor.rs](../app/src/editor.rs). The panel, the mouse in the view and the MCP tools all make commands and hand them to the same function. Settling a form and undo are therefore written once.

The window and hidden mode draw the same frame, in [app/src/shell.rs](../app/src/shell.rs). A screenshot taken with no window shows exactly what the window would.

After a change, only what changed is rebuilt ([app/src/stage.rs](../app/src/stage.rs)). A form whose settings, colour or quarter turns changed is built again. A form that only moved, or whose grid moved or turned, has its place changed on the card and builds nothing.

A tooltip is written with the little of Markdown it needs ([app/src/ui.rs](../app/src/ui.rs), `written`): a blank line begins a new paragraph, a paragraph that begins `# ` is a heading, a line that begins `- ` is a point of a list, and within a line `**words**` are strong and `*words*` slanted. Nothing else is read as Markdown, so the words can ask for nothing but how they look. A test sees that every text's marks are in pairs.

The window is shown once its first frame is drawn ([app/src/window.rs](../app/src/window.rs)). Opening the graphics card takes most of a second, and nearly all of it is the driver: measured on an RTX 4060 Ti, about 270 ms to start Vulkan, 250 ms to make the window's chain of frames, and 25 ms for all of the editor's own setting up and its first frame. Nothing can be drawn sooner, a loading screen included, since drawing is the card's, and a window shown before then would be blank.

The window sleeps until something happens, or until egui says a frame is due: a tooltip appears a moment after the pointer comes to rest, when nothing else is happening, so that frame has to be drawn by the clock. A key held down sends no events of its own. So while a key that flies the camera is down, the view says so, and the next frame is drawn at once without waiting for an event. Without that, the camera would move only when some other event arrived, in jumps.
