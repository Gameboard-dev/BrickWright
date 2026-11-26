# The editor

The editor holds a document: grids, and the forms on them. Each form has its settings, its place on its grid and its colour. Bricks are never kept. They are built from the document whenever it changes, and built again when a save is opened.

The mouse and keys are listed in [usage.md](usage.md).

## The panel

The panel on the left has, from the top:

- **Controls**: opens the menu of keys and mouse controls, where each key can be changed (see [usage.md](usage.md)).
- **Add**: a button for each kind of form. With a form selected, a small prompt asks which grid the new form goes on. **Same Grid**, the usual answer, puts it on the selected form's grid, beside the forms already there. **New Grid** gives it a grid of its own. The prompt can be dragged, and its X or Escape closes it and adds nothing. With no form selected there is nothing to choose, and the form is added on a new grid. The new form is selected.
- **Undo, Redo, Rulers, Fit view.** Rulers draws a ruler along each of the selected form's three directions, with a tick for every microbrick and the distance written at regular ticks. Fit view puts the camera back where it takes in every form.
- **The grids**, each with its forms beneath it, one row each. Click a row to select the form; Remove takes it away.
- **The selected form's settings**, then its place on its grid, its colour and its quarter turns.
- **The selected form's grid**: whether it is level or turned, where it stands, and the buttons Own grid and Level the grid.
- **Save**: a name, Save and Open, and the saves already there.
- **To Brickadia**: Copy to clipboard and Save as World (see [export.md](export.md)).

Hold the pointer over any control to read what it does.

### Settings come from a table

The panel has no code for any one form. Each form declares its settings once, as a table, in its own file. This is the cube's, from [core/src/form/cube.rs](../core/src/form/cube.rs):

```rust
form! {
    /// A box. Solid, or hollow with walls on all six sides.
    Cube, "cube" {
        /// Its size along x, in microbricks.
        width: SIZE => 17,
```

Each row gives a setting's key, its kind and range, and its usual value. The panel draws a row of controls from each row of the table. Saves, the MCP tools and the launch arguments read the same table, so a new setting appears in all of them at once. Its label and help are in [app/languages/en.json](../app/languages/en.json) under the same key.

### When a setting cannot be built

Some combinations of settings cannot be built. A cube 4 by 3 microbricks cannot have walls 2 thick: there would be no room inside. The editor then builds the nearest thing it can, sets the control to what it built, and shows a note under the settings. The note says what the issue was, what was built, and what to set to get what was asked for:

> Wall thickness 2 leaves no room inside this cube, so it was built solid and Wall thickness was set to 0. Set Wall thickness to 1 or less, or make the cube larger.

The note goes when the setting is changed to something that can be built.

## Grids

Every form is on a grid. The rule that decides everything else is the game's own:

- **A grid is free.** It can stand at any place and at any angle, and it carries its forms with it.
- **A form keeps to its grid.** On its grid a form stands on whole microbricks and turns only by quarter turns, so its bricks stay in line with every other brick of that grid.

These are two different kinds of turning, and the editor keeps them apart. To turn something by 30 degrees, turn its grid. To stand a form on its side within a build, give it a quarter turn.

A small example. A cube and a circle are on one grid. Dragging a ring of the gyroscope by 23.7 degrees turns the grid, so both forms lean together and still fit each other exactly. Pressing Z turns only the selected form, by a quarter turn about the grid's upright axis, and the other form stays as it was.

A grid that is not turned is **level**. A level grid is the world's own grid: it stands on whole microbricks, and its bricks go to the game as ordinary bricks. A **turned** grid goes to the game as a frozen grid of its own (see [export.md](export.md)). Grids may overlap each other. Forms on one grid should not overlap; joining and cutting forms on a grid comes with a later milestone, and until then the editor does not stop two forms on one grid from overlapping.

The panel's buttons for grids:

- **Add**, then **Same Grid** or **New Grid** in the prompt, adds a form to the selected form's grid or on a grid of its own.
- **Own grid** moves the selected form onto a new grid of its own, exactly where it stands, so that it can be moved and turned apart from the forms it shared a grid with.
- **Level the grid** takes away the grid's turn. The grid moves to the nearest whole microbrick.

The grid's code is in [core/src/document.rs](../core/src/document.rs).

## Moving, turning and resizing in the view

The arrows and the gyroscope are drawn only while their key is held, so the view stays clear the rest of the time. The keys named here are the usual ones; the Controls menu changes them.

- **Drag a form** by its bricks to slide it on its grid, along the ground, by whole microbricks. Hold Shift as the drag starts to move it up and down instead. Dragging a form also selects it.
- **Hold M** to show three arrows on the selected form's grid: red for x, green for y and blue for z. Drag an arrow to move the grid along that axis, with every form on it. A level grid moves by whole microbricks. A turned grid moves by any distance.
- **Hold R** to show the gyroscope: three rings in the same colours. Drag a ring to turn the grid about that axis by any angle, with every form on it. The grid turns about the middle of what is on it.
- **Press X, Y or Z** to turn the selected form a quarter turn on its grid, about the grid's x, y or z. The form turns about the middle of its box. The panel's Quarter turn buttons do the same.
- **The white dots**, one on each side of the selected form, resize it. Dragging a side's dot moves that side by whole microbricks. The opposite side stays where it is, so a floor laid against a wall stays against it. A circle's rim dot changes its radius about its centre.

A whole drag is one step of undo.

Which dots a form has is also declared by the form, beside its table.

## The console: mirror, flip and other commands

Some things are done now and then and would otherwise each need a button. They are typed instead. Press `/` in the view and a line opens over the foot of the view. Type a command and press Enter. Escape closes the line. A command that cannot be carried out stays on the line, with what to type instead.

| Command | What it does |
|---|---|
| `/mirror x` | Makes the selected form its own mirror image along that axis of its grid (`x`, `y` or `z`). The low side is kept and the high side becomes its image. Typed again, it is taken back. |
| `/flip z` | Flips the selected form along that axis, about the middle of its box: an arch flipped along z stands on its crown. Typed again, it is taken back. |
| `/turn z` | Turns the selected form a quarter turn on its grid, about that axis. |
| `/undo`, `/redo` | Step back and forward through the changes. |
| `/remove` | Removes the selected form. |
| `/fit` | Puts the camera back where it takes in every form. |
| `/help` | Lists the commands. |

A small example: select an arch and type `/flip z`. The arch turns upside down in the same box, so its place and its dots stay where they were. Type `/mirror z` on an upright arch instead, and its lower half is kept and copied upward, which gives the two sides of an hourglass.

Mirroring and flipping are done to the form's exact outline, before it is laid on the grid, so a mirrored form is laid out with the same care as any other, and its bricks are its own mirror image. A form remembers its flips and mirrors along its own axes, so turning it afterwards turns the whole of it.

The commands are the rows of one table in [app/src/console.rs](../app/src/console.rs), and what each does is in [app/languages/en.json](../app/languages/en.json) under `console`.

## The camera

The camera is flown, as in the game. W, A, S and D fly it forward, left, back and right, and E and Q raise and lower it. Forward is the way the camera looks, so looking at something and holding W goes to it. It flies 80 microbricks a second, and four times that while Shift is held. It eases to its speed and to rest in a fraction of a second, so a tap of a key is a short glide and not a jump.

A right-drag turns the camera where it stands. It can be turned right over backwards. A middle-drag slides it sideways and up and down, keeping what was under the pointer under it. The wheel moves it nearer to what the pointer is on.

The camera's code is in [app/src/fly.rs](../app/src/fly.rs).

## The controls menu

The **Controls** button at the top of the panel opens a menu over the view. It lists every control: its name, what it does in small text beneath, and its key. Clicking a key and pressing another changes it. The X at the top right closes the menu, and so does Escape. While the menu is open the keys do nothing in the view, because the next key pressed may be a control's new key.

Each control is one row of a table in [app/src/controls.rs](../app/src/controls.rs). The view asks that table whether a control's key is down, so a key is named in one place. The names and help are in [app/languages/en.json](../app/languages/en.json) under `controls`.

Changed keys are written to `controls.json` in the program's own folder. That file is checked as it is read: only the controls' own names are accepted, each with a key that exists, and no key may be given to two controls. A file that fails a check is not used, the log says why, and the usual keys apply.

## Colour

The colour button sets the colour of every brick of the form. An opacity below 100% makes the bricks glass in the game. **Pick from a form** takes the colour of the next form you click and gives it to the selected one.

## Saves

A save holds the grids and their forms and nothing else, as readable JSON:

```json
{"brickwright": 1,
 "grids": [{"id": 0, "at": [0, 0, 0], "turn": [0, 0, 0, 1]}],
 "forms": [
  {"id": 0, "grid": 0, "form": "cube", "at": [0, 0, 0], "quarter": 16,
   "colour": "#d6d0c4ff",
   "settings": {"width": 17, "depth": 17, "height": 17, "wall": 0}}]}
```

A grid's `at` is where it stands in the world, in microbricks, and its `turn` is a quaternion (x, y, z, w), where 0, 0, 0, 1 is level. A form's `at` is its place on its grid. Its `quarter` is one of the game's 24 orientations, which are all the ways of turning by quarter turns; 16 is not turned.

Saves are kept in `%LOCALAPPDATA%\brickwright\saves`, or in the folder the environment variable `BRICKWRIGHT_SAVES` names. Saving under a name that exists replaces that save.

A save is checked as it is opened. Only the keys shown above are accepted, each value must be of its setting's kind and within its range, and the file may be at most 8 MB. A save that fails any check is refused with the reason, and the document is left as it was.

## How it is put together

The pieces every part of the interface is drawn with are in one file, [app/src/ui.rs](../app/src/ui.rs): a window's frame with its title and its X, bold and small text, and the two weights of a choice's buttons. The controls menu and the prompt are both made of them, so they look alike without sharing any code of their own.

Everything that changes the document is a command, defined in [app/src/editor.rs](../app/src/editor.rs). The panel, the mouse in the view and the MCP tools all make commands and hand them to the same function. Settling a form, notes and undo are therefore written once.

The window and hidden mode draw the same frame, in [app/src/shell.rs](../app/src/shell.rs). A screenshot taken with no window shows exactly what the window would.

After a change, only what changed is rebuilt ([app/src/stage.rs](../app/src/stage.rs)). A form whose settings, colour or quarter turns changed is built again. A form that only moved, or whose grid moved or turned, has its place changed on the card and builds nothing.

A key held down sends no events of its own. So while a key that flies the camera is down, the view says so, and the next frame is drawn at once without waiting for an event. Without that, the camera would move only when some other event arrived, in jumps.
