# The editor

This is the guide to building in Brickwright. It explains what is on the screen, how to add forms and set their sizes, how grids decide where forms can stand and how they turn, the tools and menus, and how a build is saved and opened again. The last section, for contributors, says how the editor is put together.

Every key named here is the usual one, and the Controls menu can change any of them. [usage.md](usage.md) lists all the keys in one place. Inside the editor, the small circled i beside a control opens the help window at the page about it.

## The screen

<img src="images/editor.png" width="700" alt="The editor: the panel down the left side, with the Add list, the grids and the torus's settings, and a torus in the view with its blue dots">

The editor with a torus selected.

The panel down the left side holds, from the top:

- **Controls** and **Graphics**, which open the menu of keys and the menu of how the view is drawn.

- A line of counts: how many bricks the forms make, how many of the bricks' faces can be seen and are drawn, and how many milliseconds a frame takes.

- **Add**, the list of forms you can add.

- **Add To**, which says whether an added form joins the selected form's grid or gets one of its own.

- **Select**, which says whether the mouse and keys act on single forms (Forms) or on whole grids (Grids).

- **Grids**: Each grid, with its forms listed beneath it. Click a row to select that form alone, and the camera moves to take it in, as Reset Camera does. Shift and a click on a row adds that form to the selection, or takes it out, as in the view, and leaves the camera where it is. Remove takes a form away. The arrow by a grid's name folds its list away, and the button beside the word Grids folds every list away.

- **The selected form's settings**, its place on its grid, and its colour and material.

- **The selected form's grid**: Where it stands, how it is turned, and the buttons Move to New Grid and Reset Rotation.

- **To Brickadia**: The world's name, Overwrite, and Save as World.

The rest of the window is the view, where the build is drawn. Four white buttons stand at its top right corner, one under another: Ruler, Reset Camera, Multi-select and Box Cut. The ⓘ beside a control opens the help at the page about it.

## Adding a form

Brickwright calls each shape a form: a cube, circle, torus, arch, spline, Bézier path, pyramid, cone, sphere or revolve. The Add list shows a small picture of each. It shows one row at first; drag its bottom right corner down to show more, or type part of a name in the box above it to list only the forms whose names have that in them.

- **Click a picture** to add that form beside the forms already there.

- **Drag a picture into the view** to put the form where you let go. While you drag, the form is shown where it would stand. Let go outside the view, and nothing is added.

The new form is selected, so its settings show in the panel. **Add To** decides its grid: Same Grid puts it on the selected form's grid, beside the forms already there, and New Grid gives it a grid of its own. Grids are explained [below](#grids).

## A form's settings

The panel shows the selected form's settings, such as a cube's width, depth and height, or an arch's span and rise. A number typed into a box is taken when you press Enter or leave the box, so a half-typed number is never built. A setting shows only while it does something: a wall's thickness, for example, shows only while Hollow is ticked.

Most settings can also be changed in the view, by dragging the form's blue dots (see [Moving, turning and resizing](#moving-turning-and-resizing)).

### Names that change with the shape

Some forms are named by what they look like at the moment. The grid list and the panel call a circle a Torus while its band is a round tube, an Ellipse while it is stretched into an oval, and a Circle otherwise. A sphere is an Ellipsoid while its three sizes aren't all alike. The Torus in the Add list is a circle that starts as a round tube. Ellipse and Ellipsoid aren't in the Add list at all: you get one by stretching a circle or a sphere.

A round circle has a **Radius**. Stretched into an oval, it shows **X** and **Y** in its place: how far the oval reaches from its middle along each axis, to the middle of its band. Shift and a side's dot make a stretched circle round again, as wide both ways as its longer side, and then grow it evenly.

### Cross-section

A circle, a torus, an arch, a spline and a Bézier path are bands, and **Cross-Section** sets the shape of the band seen end on. The band is as wide as its Thickness and as deep as its Depth.

- **None** leaves it a rectangle.

- **Round Tube** rounds it with sloped bricks: an upright wall each side, a level top and foot, and a slope between.

- **Stepped Bands** builds it from level layers, each narrower than the one nearer the middle.

Choosing Round Tube or Stepped Bands makes the band as deep as it is thick, since a rounded section is round only then. Choosing None again puts the depth back to what the form starts with.

<img src="images/spline-tube.png" width="500" alt="A winding band as a round tube: upright sides, a level top and sloped bricks between them, with its two ends cut at the corners">

A spline with its cross-section a round tube.

### Splines and Bézier paths

A **spline** is a band along a smooth curve drawn towards control points. Each point has a blue dot, joined to the next by a thin line, and the curve touches the middle of each line and bends inside each dot. Drag a dot to move its point. **Points** in the panel sets how many there are, from 2 to 64; a new point goes half way along the longest line.

Each point also has a pull: how hard it draws the curve towards itself. Click a dot to choose its point, and a double arrow appears over it. Turn the wheel away from you to raise the pull, which brings the curve closer to the point in a sharper bend, or towards you for a wider, gentler bend. While a point is chosen the wheel doesn't move the camera; a click anywhere else lets the point go. Two orange dots set the band's Depth and Thickness; they are orange so that they aren't taken for control points.

A **Bézier path** is a band along a curve through anchors, as a drawing program's path is. Its curve goes through each anchor's dot, and each anchor has two handles that set how the curve arrives and leaves. Click an anchor's dot to show its handles, and drag a handle to bend the curve: the farther the handle, the wider the bend. Two handles in one line through their anchor make a smooth bend, and any other way a corner. **Anchors** in the panel sets how many there are; a new one goes on the curve, half way along its longest stretch, without changing the curve.

A spline whose curve comes back close beside itself can leave a slot too narrow to build. As a dot is dragged through such a place, the spline stays as it last was, and follows the pointer again once the curve's two sides are well apart.

### Revolves

A revolve is an outline turned round an upright axis, such as a vase or a bell. **Preset** offers outlines to start from: bell, bowl, bulb, jet, tube, vase and vortex. Choosing one moves the four control points to that outline and sets the wall's Thickness to suit it. The form keeps its lowest point at the height it had, and nothing else changes, so the dots can be dragged as before.

### When a setting can't be built

Some combinations of settings can't be built. For example, a pointed arch is two arcs that meet at a point, and they can't meet lower than half the arch's width. The editor then builds the nearest thing it can, and sets the control to what it built: a pointed arch 40 wide asked to rise 12 is built with a rise of 20, and Rise shows 20. As a side is dragged, sizes that can't be built are passed over. So the controls always show what stands in the view.

## Grids

Every form stands on a grid, and two rules, which are the game's own, decide everything else:

- **A grid is free.** It can stand at any place and at any angle, and it carries its forms with it.

- **A form keeps to its grid.** On its grid, a form stands on half microbricks and turns only by quarter turns, so its bricks stay on the lattice of every other brick of that grid.

So there are two kinds of turning. To lean a build by 30 degrees, turn its grid. To stand one form on its side within a build, give that form a quarter turn.

For example, put a cube and a circle on one grid. Set Select to Grids, hold R and drag one of the rings by 23.7 degrees: the grid turns, and both forms lean together and still fit each other exactly. Then set Select to Forms, select the circle and tap R: only the circle turns, a quarter turn on its grid, and the cube stays as it was.

### Places in half microbricks

The game places a brick on its grid at any half microbrick, and sizes it in whole microbricks. Its unit of place, a cell, is half a microbrick along each side, so a microbrick is two cells on a side. Two bricks can therefore stand half a microbrick apart, and the editor places forms the same way. For example, a cube 4 microbricks wide can stand at x 3.5, with its sides at 1.5 and 5.5.

A form is built in whole microbricks about its own origin, since all its sizes are whole microbricks ([core/src/document/mod.rs](../core/src/document/mod.rs)). Its bricks are doubled into cells once, where they leave the form (`in_cells`). From there on everything is in cells: a form's place on its grid, the document's bricks, overlap, saves, export and the MCP tools, which take and give places as whole numbers of cells ([mcp.md](mcp.md)). What a person sees is in microbricks, such as the view, the rulers and the panel's numbers, through one helper each way (`microbricks` and `cells`). A grid's place in the world is held in microbricks, the view's unit, since a turned grid can stand anywhere; a save and the MCP tools give it in cells. Moving steps by half a microbrick, and resizing by a whole one, since a brick can be no smaller.

### Forms on one grid don't overlap

The game can't have two bricks of one grid in the same space, so forms on one grid don't overlap; forms on different grids may. Only a brick's solid counts. A sloped brick leaves part of its box empty, and another sloped brick may fill it: two ramps flipped one against the other can share a box, their slopes flush, as the game allows. The opening of a ring or an arch is free too, so a form can stand inside it.

Whether two bricks share space is found exactly ([core/src/brick/hull.rs](../core/src/brick/hull.rs)). Each brick is a convex solid, or two for an inner corner, with its corners on the lattice. Two convex solids share no space when a plane lies between them, and for these that plane faces along one of their faces' normals or along the cross product of an edge of each. So only those directions are tried, in whole numbers, and two faces flush on one plane touch without overlapping. Whole boxes are compared as boxes, so only sloped bricks pay for this, and only where their boxes meet. The editor keeps the rule in four ways:

- A form dragged along the ground over another climbs onto it, and onto anything stacked on that. It is raised by the least number of cells that clears every form it would meet, so it rests on a slope where it is over one. Past them, it comes down to the height it was dragged from. The forms selected with it climb with it, all by as much.

- A form moved any other way, by Shift and a drag or by an arrow, stops where it last stood clear.

- A form that grows pushes the forms in its way out of it, by the shortest way. One undo takes back the change and the pushes.

- A form added or pasted where others stand is set down on top of them.

### Level and turned grids

A grid that isn't turned, and stands on half microbricks, is level. A level grid is the world's own grid, and its bricks go to the game as ordinary bricks. Any other grid goes to the game as a frozen grid of its own (see [export.md](export.md)).

The panel's buttons for grids:

- **Move to New Grid** moves the selected form onto a new grid of its own, exactly where it stands, so that it can be moved and turned apart from the forms it shared a grid with.

- **Reset Rotation** takes away the grid's turn, about the middle of what is on it, and moves it to the nearest half microbrick. A grid that stood on the ground before it was turned stands on it again.

- **A grid's Position and Rotation** show where Select says Grids. The position is three numbers in microbricks, to a hundredth. On a turned grid it is the middle of what is on it along x and y, and the height of its lowest point along z, so z 0 rests it on the ground. Rotation is three angles in degrees, about the world's x, then y, then z.

## Two ways of working

The panel's **Select** chooses what the mouse and keys act on:

- **Forms** acts on the forms on a grid. Clicking a form selects it, and moving keeps it to its grid's half microbricks, turning to quarter turns, and resizing to whole microbricks.

- **Grids** acts on a grid with everything on it. Clicking a form selects its whole grid, and the panel shows the grid's settings only. The grid can then be moved anywhere and turned to any angle.

## Moving, turning and resizing

The arrows, the box of faces and the rings show only while their key is held, so the view stays clear the rest of the time.

**Selecting.** A click on a form selects it, and a click on nothing selects nothing. Shift and a click adds a form to the selection, or takes it out. A row of the Grids list in the panel selects the same way: a click selects its form alone, and Shift and a click adds it or takes it out. The **Multi-select** button turns on a tool for one use: drag a rectangle in the view, and every form whose middle is in it is selected. Forms selected together are moved, turned and resized together. When several are selected, a row of tabs above the settings names each, and a click on a tab shows that form's settings.

**Moving.** Drag a form by its bricks to slide it along the ground by half microbricks; hold Shift as the drag starts to move it up and down instead. Hold **M** to show three arrows, red for x, green for y and blue for z, and drag one to move along that axis. With Select set to Forms, the arrows point along the grid's axes and move by half microbricks. With Grids, they point along the world's axes, and a turned grid moves by any distance.

**Turning.** With Select set to Forms, tap **R** to turn the selected form a quarter turn, clockwise seen from above, or with Shift the other way. Hold R to show a box round the form with a face for each of six ways its top can face; point at a face and let go, and the form turns so that its top faces that way. That is how a circle is stood upright or an arch laid on its back. With Grids, holding R shows three rings in red, green and blue: drag one to turn the grid about that axis by any angle.

**Resizing.** The blue dots on the sides of the selected form resize it. A cube has one on each of its six sides, and each moves its own side while the opposite side stays where it is, so a floor laid against a wall stays against it. A circle has one on each side, which stretches it into an oval, and one on top for its depth. An arch has dots for its span, rise and depth, and one under each leg, which lengthens both legs while the crown stays where it is. A new arch is set down 8 microbricks above the ground, so that the ground doesn't hide the dots under it.

**Resizing evenly.** Hold Shift while dragging a dot to resize the form about its middle: each side moves out as far as the one opposite it. A pyramid, a cone and a round tube keep their shape as they grow, and a sphere is first made round. Shift can be pressed or let go part-way through a drag.

**Resizing several forms.** While several forms are selected, a drag of one form's dot resizes every selected form on that same side. Each form takes the change through its own dot, as if that dot were dragged: the same number of microbricks is added to its size, and with Shift it grows in the same proportion. For example, two cubes 17 and 10 microbricks wide, with the first one's right-hand dot dragged 5 microbricks out, become 22 and 15 wide, and each keeps its left side where it was. A form takes the change only if it has a dot on that side for a setting of the same name: a sphere has a width, as a cube has, so it grows with the cube, while a circle has none and stays as it is. Each form's new size is held to its own limits, and a size it can't build is passed over, as when its own dot is dragged. With Select set to Grids there are no dots, so nothing is resized this way.

A whole drag is one step of undo. Ctrl+Z undoes and Ctrl+Y redoes. Ctrl+A selects every form, and Delete removes every selected form.

**Copying.** Ctrl+C copies the selected forms, and Ctrl+V adds the copies beside where they were and selects them. Ctrl+C also puts them on the clipboard as a prefab for Brickadia (see [export.md](export.md)). While you type in a box of the panel or the console, Ctrl+C and Ctrl+V copy and paste its text instead.

## The tools

**Ruler** draws two rulers on the face of the selected form's box that the camera looks at most squarely: one along its lower edge and one up its left edge, with a tick for every microbrick and the distance written at regular ticks. As the camera moves round, the rulers move to the face it comes to look at. With Ruler on, a double click on one brick puts the rulers along that brick alone, which gives its length, width and height. A click on the form puts them back.

<img src="images/editor-rulers.png" width="700" alt="An arch with its rulers on, one up its side with a tick for every microbrick and numbers every five, and the three arrows that move it: red for x, green for y and blue for z">

An arch with Ruler on and M held.

**Reset Camera** puts the camera back where it takes in the selected form, or its whole grid when Select says Grids. It looks down on it from its front right corner.

**Box Cut** cuts a part out of the selected form. It uses up to three planes, one across each of the form's axes, X first, then Y, then Z, and a note in the corner of the view says what to do next.

1. Move the pointer over the form. A coloured line round its surface shows where a plane across X would go. Rows of black lines show the other places it can go. Click to keep the plane there.

2. The planes kept so far split the form into parts, and the part under the pointer is darkened. Click it to cut it out, which ends the tool.

3. A right click passes over the step you are at and goes on to the next axis, whose plane splits the form further.

4. Escape, or a click on another form or the ground, leaves the tool with nothing cut.

The plane snaps to the form's middle at first. Turn the wheel forward to snap it more finely, to quarters, then eighths, and on down to whole microbricks, and back to snap it more coarsely. A cut is kept as shares of the form's size, so it grows with the form: a sphere with its lower half cut away stays a dome however it is resized. A form can have 8 cuts. Once it has any, the panel shows a Remove Cuts button, which makes the form whole again.

<img src="images/dome.png" width="500" alt="A dome: the upper half of a faceted sphere, its flat cut face underneath">

A sphere with its lower half cut away.

**Flipping** mirrors the selected forms. Hold **F**, and three buttons, X, Y and Z, show where the pointer is. Click one, or let go of F over one, and every selected form becomes its mirror image along that axis of its grid, about the middle of its box. An arch flipped along Z stands on its crown. Flipped again, it flips back.

## The console

Some things are done too seldom to need a button, so they are typed instead. Press the key under Escape (`` ` ``) in the view to open the console at the top left of the view. Type a command, which begins with `/`, and press Enter. The up arrow brings back the commands typed before. The same key, Escape, or a click outside closes it.

| Command | What it does |
|---|---|
| `/flip x` | Flips the selected form along that axis of its grid (`x`, `y` or `z`), as F does. |
| `/grid`, `/grid 2` | Hides the grid drawn on the ground, or shows it. With a number, its cells are that many microbricks across. |
| `/brickcount` | Says how many bricks the build is. |
| `/gridcount` | Says how many grids the build goes to the game as. |
| `/debug grids` | Turns on or off a way to see grids: point at a form, and every form on its grid glows white, with a frame round the grid. |
| `/clear` | Wipes what was typed and answered. |
| `/rest`, `/rest on`, `/rest off` | Says whether the editor rests in the background, or switches it on or off for as long as the editor is open (see [usage.md](usage.md#resting-in-the-background)). |
| `/help` | Lists the commands. |

The development version has one more, `/set_preview`, described under [How it is put together](#how-it-is-put-together).

## The camera

The camera flies, as in the game. W, A, S and D fly it forward, left, back and right, and Space and Q raise and lower it; forward is the way the camera looks. It flies 80 microbricks a second, and four times as fast with Shift held. A right drag turns the camera where it stands, a middle drag slides it sideways and up and down, and the wheel moves it nearer to what the pointer is on.

## The menus

**Controls** lists every control by name with its key; its ⓘ opens the help's page on what each does. Click a key, then press the new one; Escape leaves it as it was. If another control already has that key, the two swap. **Reset to Defaults** puts every key back. Changed keys are kept in `controls.json` in Brickwright's own folder ([usage.md](usage.md#environment-variables) says where that is).

**Graphics** sets how the view is drawn. It offers only what this computer can do, and a change shows at once:

- **Anti-Aliasing**: How many samples each pixel is drawn with, Off or MSAA 2x, 4x or 8x. More samples smooth the edges of bricks.

- **Render Resolution**: How large the scene is drawn before it is stretched over the view, from 25% to 100% each way in steps of 5%. Smaller is coarser and quicker. The panel stays sharp either way.

- **Shadows**: None, Hard or Soft: whether bricks cast shadows on each other and on the ground, and whether a shadow's edge blurs with distance from what casts it. Soft on a graphics card, Hard on Linux's software renderer, and None with Windows' software renderer, which draws them so slowly that each frame takes many times longer.

- **Ambient Occlusion**: Darkens the light from the sky in corners and under overhangs.

- **Shiny Plastic**: Gives plastic a soft highlight and a faint reflection of the sky.

- **Vertical Sync**: Draws a frame only when the screen shows one, which saves power and stops tearing.

- **Recommended** sets all of these to suit the computer: up to MSAA 8x on a graphics card of its own, up to 4x on graphics built into the processor, and Off when drawing on the processor.

The choices are kept in `graphics.json`, beside `controls.json`. The web page keeps them in the browser's storage for its site, under `brickwright/graphics.json`, so a visit starts with the choices of the last. A browser that keeps nothing for the page, such as one with its site data turned off, starts each visit with what is best.

## Colour and material

The colour button sets the colour of every brick of the form. **Pick Colour**, beside it, takes the colour of the next form you click and gives it to the selected one.

**Material** is what the bricks are made of in the game: Plastic, the usual one, Glass, Translucent Plastic, Glow, Metallic or Hologram. The list is the game's own, taken from the `brdb` crate. Every material but Plastic has a slider from 0 to 10, as in the game, named for what it does: Transparency for Glass and Translucent Plastic, Glow for Glow, Reflectivity for Metallic (0 is like a mirror and 10 doesn't reflect at all), and Opaqueness for Hologram. A form starts at 5, the game's usual. The view draws each material as the game does (see [renderer.md](renderer.md#materials)): Glass and Translucent Plastic seen through by their Transparency, Glow unlit, Metallic mirroring what is round it, and Hologram seen through with moving bands. Each is written to the game as itself.

## Saves

Brickwright has no save file of its own. Its record of the forms is kept inside the game's files it writes: the prefab that Ctrl+C makes, and the world that Save as World writes. Each holds the bricks for the game and, as one more entry that the game passes over, the grids and forms. So one file is both the build for the game and the save for the editor ([export.md](export.md)).

To open one, drop the `.brz` or `.brdb` file on the window, or, on Windows, copy the file in File Explorer and press Ctrl+V in the view. Its forms are added to what is there, where they stood, and are selected.

A prefab or world made in the game has no such record, so its bricks are read instead. Each brick the editor has a shape for comes in as it is; such bricks stand with the forms and go out with them, but they can't be edited. Bricks of other kinds are left out, and a window lists them by the game's name, with how many of each. Bricks on grids of their own, such as a vehicle's, aren't read yet, and the window says how many there were.

Every file is checked as it is opened, since it may come from someone else. It may be at most 1 GB, at most 2,000,000 bricks are read from it, and the record in it may be at most 8 MB, holding only known keys with values of the right kind and range. The record's forms may build at most 2,000,000 bricks too. Each form's settings are bounded, but many forms at their largest would build more than the computer's memory holds, so the forms are built and counted while the file opens, before any is added. The forms of a file that is taken are then shown as they were built there, and not built again. A brick whose corner lies 268,435,456 microbricks (2 to the power 28) or more from the middle of the world, along any axis, is left out: the sums the editor makes of such a place and a size would pass the largest whole number it keeps, and the brick would land somewhere else. A file that fails is refused with the reason, and nothing changes. If reading a file fails in a way the editor did not foresee, the opening stops with a message, and Open and Save as World can be used again at once.

## The ground

The level plane at height 0 is the ground. It reaches to the horizon and never moves, and a new form stands on it. A form raised on its grid, or on a raised grid, stands above it, with its shadow beneath while Shadows is on. The ground is also the game's ground: Save as World keeps every form as far above it as it is here.

## Notices and long work

What the editor has to tell you shows at the foot of the view as a notice: what was done, such as a file opened, or why something wasn't, such as a form moved onto another. A notice of what was done goes after 4 seconds, and one of why something was refused after 8. A warning stays until its X is clicked. The warnings are about the graphics card, such as drawing on the processor because there is no card, which leaves the edges of bricks jagged ([renderer.md](renderer.md#opening-the-graphics-card)).

Opening a large file, saving a large world, and building a very large form can take a while. Meanwhile the editor goes on drawing, and a bar at the top right of the view shows what is being done and the time left. A form being built is shown as it last was until its new shape is ready. Only one file is opened or saved at a time, and asking for another while the bar shows is refused with a notice.

## How it is put together

This section is for contributors.

**Settings come from a table.** The panel has no code for any one form. Each form declares its settings once, as a table in its own file, such as the cube's in [core/src/form/cube.rs](../core/src/form/cube.rs):

```rust
form! {
    /// A box.
    Cube, "cube" {
        /// Its size along x, in microbricks.
        width: SIZE => 17,
```

Each row gives a setting's key, its kind and range, its usual value, and when the setting is used. The panel draws a row of controls from each, and saves, the MCP tools and `--scene` read the same table, so a new setting appears in all of them at once. Its label and help are in [app/languages/en.json](../app/languages/en.json) under the same key. The dots a form has are declared beside its table.

**One way to change the document.** Everything that changes the forms is a command, defined in [app/src/editor/mod.rs](../app/src/editor/mod.rs). The panel, the mouse and the MCP tools all make commands and hand them to the same function, so settling a form and undo are written once. After a change only what changed is rebuilt ([app/src/editor/stage.rs](../app/src/editor/stage.rs)): a form whose settings changed is built again, away from the window, while a form that only moved keeps its bricks and has its place changed on the graphics card.

**One frame for every use.** The window and hidden mode draw the same frame, in [app/src/run/shell.rs](../app/src/run/shell.rs), so a screenshot taken with no window shows exactly what the window would. The pieces the interface is drawn with are in [app/src/ui/mod.rs](../app/src/ui/mod.rs), and the small part of Markdown that the notes over the view and the help pages use is in [app/src/ui/written.rs](../app/src/ui/written.rs). Notices go through [app/src/panel/notices.rs](../app/src/panel/notices.rs), and long work through [app/src/task.rs](../app/src/task.rs).

**Drawing only when needed.** The window sleeps until something happens, or until egui asks for a frame, as when a notice is due to go ([app/src/run/window.rs](../app/src/run/window.rs)). A key held down sends no events of its own, so while a key that flies the camera is down, the next frame is drawn at once. While a hologram is in view, frames are drawn at the screen's pace ([app/src/run/pace.rs](../app/src/run/pace.rs), explained in [renderer.md](renderer.md#hologram)). While another window is in use or the window is minimised, it rests ([app/src/run/rest.rs](../app/src/run/rest.rs), explained in [usage.md](usage.md#resting-in-the-background)). The window is shown once its first frame is drawn. Opening the graphics card takes most of a second, nearly all of it in the driver, so a window shown sooner would only be blank.

**What a form starts as.** Each form starts with its table's usual values, except where its preview in [app/assets/previews.json](../app/assets/previews.json) says otherwise, and its picture in the Add list is drawn as the preview says ([app/src/panel/previews.rs](../app/src/panel/previews.rs), [app/src/panel/thumbs.rs](../app/src/panel/thumbs.rs)). A preview holds the settings that differ from the table, and which way the camera looks at the form for its picture: from the middle of a face, an edge or a corner of its box, written as `[x, y, z]` with each -1, 0 or 1. The torus is a circle whose preview makes it a round tube:

```json
"torus": {
  "view": [0, 0, 1],
  "settings": { "radius": 10, "thickness": 5, "depth": 5, "profile": "tube" }
}
```

The console command `/set_preview`, in the development version only, writes a preview from the selected form as it is: click the face, edge or corner of its box to take the picture from. It rewrites the previews file in the source folder, which is then committed like any other change.

The rest of the code for this page: grids in [core/src/document/mod.rs](../core/src/document/mod.rs), overlaps in [core/src/document/overlap.rs](../core/src/document/overlap.rs), the console's commands in [app/src/menus/console.rs](../app/src/menus/console.rs), the controls in [app/src/menus/controls.rs](../app/src/menus/controls.rs), the graphics menu in [app/src/menus/graphics.rs](../app/src/menus/graphics.rs), the camera in [app/src/viewport/fly.rs](../app/src/viewport/fly.rs), saves in [app/src/editor/saves.rs](../app/src/editor/saves.rs), and the ground in [render/src/shaders/scene/ground.wgsl](../render/src/shaders/scene/ground.wgsl).
