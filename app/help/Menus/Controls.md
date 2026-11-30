# Controls

The Controls menu lists every key and mouse control of the view, with what each does. Open it with the Controls button at the top of the panel. The keys named here are the ones set now.

## Changing a key

- Click a control's key, then press the key you want in its place.

- Escape leaves it as it was.

- If another control has that key already, the two swap keys.

- **Usual keys**, at the foot of the list, puts every control back to the key it had at first.

Changed keys are kept for next time. While the menu is open the keys do nothing in the view, since the next key pressed may be a control's new key. The menu closes with its X or with Escape.

The mouse controls are listed in the menu as well, so that every control is in one place, but they cannot be changed.

## Flying the camera

The camera flies as it does in the game, 80 microbricks a second. It eases to its speed and to rest in a fraction of a second, so a tap of a key is a short glide.

### Fly forward

Flies the camera the way it looks while the key is held ({key:forward}), so looking at something and holding the key goes to it.

### Fly back

Flies the camera backwards, away from what it looks at, while the key is held ({key:back}).

### Fly left

Moves the camera to its left while the key is held ({key:left}).

### Fly right

Moves the camera to its right while the key is held ({key:right}).

### Fly up

Raises the camera while the key is held ({key:up}).

### Fly down

Lowers the camera while the key is held ({key:down}).

### Fly faster

While Shift is held with a fly key, the camera flies four times as fast.

## Moving the camera with the mouse

### Turn the camera

A right-button drag turns the camera where it stands. Dragged up or down, it stops when it looks straight up or straight down.

### Slide the camera

A middle-button drag moves the camera sideways and up and down. What was under the pointer stays under it.

### Zoom

The wheel moves the camera nearer to what the pointer is on, or farther from it. While a spline's point is chosen, or while Box Cut is putting a plane, the wheel does their work instead.

## Selecting and moving forms

### Select

A click on a form selects it, and a click on nothing selects nothing. Shift and a click adds a form to the selection, or lets a selected one go. For whole grids, a click selects the form's whole grid. A row of the Grids list in the panel selects the same way, and a click without Shift there also moves the camera to that form.

### Select all

Selects every form, on every grid ({key:select_all}). Copy then takes them all, or every grid whole where whole grids are worked on. While a box of the panel or the console is being typed in, Ctrl+A is that box's, for its words.

### Move a form

Drag a form by its bricks to slide it on its grid, along the ground, by whole microbricks. Dragging a form also selects it.

### Raise or lower a form

Hold Shift while dragging a form to move it up and down on its grid instead, by whole microbricks. Shift can be pressed or let go part-way, and a line at the bottom right of the view says which way the drag moves.

### Show the arrows

While the key is held ({key:arrows}), three arrows show: red, green and blue for x, y and z.

- **Within a grid:** They stand on the selected form, along its grid's axes. Drag one to move the selected forms along that axis by whole microbricks.

- **For whole grids:** They stand on the selected grid, along the world's axes. Drag one to move the grid, and every form on it, along that axis. A level grid moves by whole microbricks and a turned grid by any distance.

### Turn

What the turning key ({key:rings}) does depends on Work on.

- **Within a grid, tap:** Turns the selected form a quarter turn on its grid, clockwise seen from above. With Shift, anticlockwise.

- **Within a grid, hold:** Shows a box round the form, with a face for each of the six ways its top can face. Point at a face and let go, and the form is turned so that its top faces that way. This is how a circle is stood upright or an arch laid on its back.

- **For whole grids, tap:** Does nothing.

- **For whole grids, hold:** Shows the gyroscope, three rings round the selected grid, red, green and blue for x, y and z. Drag one to turn the grid, and every form on it, about that axis by any angle. The grid turns about the middle of what is on it.

### Flip

While the key is held ({key:flip}), the buttons X, Y and Z show where the pointer is: the axes of the selected forms' grids. A click on one flips every selected form along that axis, each into its mirror image about the middle of its box, so an arch flipped along Z stands on its crown. A second click flips them back, and one undo takes back each click.

Letting go of the key hides the buttons. Let go with the pointer over one and that flips along it too, unless a click already flipped during that hold. The console's /flip does the same.

## Resizing forms

### Resize a form

Drag a blue dot on the selected form to move that side of it. Each form has its own dots, and its page in the Forms folder says what they do. For example, a cube's dot moves its own side while the opposite side stays where it is, so a floor laid against a wall stays against it. A circle's side dot stretches it into an oval, and an arch's dots set its span, its rise, its depth and its legs.

With several forms selected, the drag resizes each one that has a dot for the same setting on that side, by the same number of microbricks, as if its own dot were dragged. A cube and a sphere both have a width, so they grow together; a circle has no width and stays as it is.

A whole drag is one step of undo. A dot behind the form is hidden and cannot be taken hold of through it.

### Resize a form evenly

Shift and a blue dot resize the form without stretching it, evenly about its middle. The other selected forms with a dot for the same setting on that side grow in the same proportion.

- **A cube** grows along all three axes.

- **A sphere** is first made as large every way as the dot's own size, so that it is round, and then grows.

- **A circle or an arch** grows in its own plane, and its thickness and depth stay as they are.

- **A stretched circle** becomes a circle again, of its longest side.

- **A pyramid, a cone, a torus or a revolve** grows in proportion, so it keeps its shape.

Shift is read all through the drag, so it can be pressed or let go part-way.

## Changing the build

### Undo

Takes back the last change to the forms and grids ({key:undo}). A whole drag is one step.

### Redo

Makes again the change the last undo took back ({key:redo}).

### Remove the forms

Removes every selected form (Delete). A grid left with no form goes with it.

### Copy

Copies the selected forms ({key:copy}), to paste in the editor. Where whole grids are worked on, each selected grid is copied whole.

The forms are put on the clipboard as a prefab as well, to paste in Brickadia with Ctrl+V. The prefab holds the editor's own record of the forms, so it can be opened here again as forms. While a box of the panel or the console is being typed in, Ctrl+C and Ctrl+V are that box's, for its words.

### Paste

Adds what was copied beside where it was copied from, and selects it ({key:paste}).

- Forms go on the grid they came from.

- A whole grid becomes a new grid, with everything that was on it.

If a prefab (.brz) or a world (.brdb) was copied in Explorer, that file is opened instead.

## The console

### Open or close the console

Opens a console at the top left of the view, to type commands in, and closes it again. Its key is {key:console}, at first the one under Escape. Every command begins with a slash, and Enter carries it out.

- **/flip x** flips the selected form along that axis of its grid: x, y or z.

- **/grid** hides or shows the grid on the ground, and **/grid 2** shows it with cells 2 microbricks across.

- **/help** lists every command.

The up arrow brings back the command entered before. Escape, or a click outside the console, closes it too.
