# The editor

The editor holds a document: a list of forms, each with its settings, its place and its colour. Bricks are never kept. They are built from the document whenever it changes, and built again when a save is opened.

The mouse and keys are listed in [usage.md](usage.md).

## The panel

The panel on the left has, from the top:

- **Add**: a button for each kind of form. A new form appears beside the ones already there and is selected.
- **Undo, Redo, Rulers, Fit view.** Rulers draws the selected form's size along x, y and z beside it. Fit view puts the camera back where it takes in every form.
- **The forms**, one row each. Click a row to select the form; Remove takes it away.
- **The selected form's settings**, then its place and its colour.
- **Save**: a name, Save and Open, and the saves already there.
- **To Brickadia**: Copy to clipboard and Save as World (see [export.md](export.md)).

Hold the pointer over a setting to read what it does.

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

## Moving and resizing in the view

The selected form shows dots.

- **The yellow dot**, in the middle of the form, moves it. Drag it to slide the form along the ground. Hold Shift as the drag starts to move the form up and down instead.
- **The white dots**, one on each side, resize it. Dragging a side's dot moves that side by whole microbricks. The opposite side stays where it is, so a floor laid against a wall stays against it. A circle's rim dot changes its radius about its centre.

A whole drag is one step of undo.

Which dots a form has is also declared by the form, beside its table.

## Colour

The colour button sets the colour of every brick of the form. An opacity below 100% makes the bricks glass in the game. **Pick from a form** takes the colour of the next form you click and gives it to the selected one.

## Saves

A save holds the forms and nothing else, as readable JSON:

```json
{"brickwright": 1, "forms": [
  {"id": 0, "form": "cube", "at": [0, 0, 0], "colour": "#d6d0c4ff",
   "settings": {"width": 17, "depth": 17, "height": 17, "wall": 0}}]}
```

Saves are kept in `%LOCALAPPDATA%\brickwright\saves`, or in the folder the environment variable `BRICKWRIGHT_SAVES` names. Saving under a name that exists replaces that save.

A save is checked as it is opened. Only the keys shown above are accepted, each value must be of its setting's kind and within its range, and the file may be at most 8 MB. A save that fails any check is refused with the reason, and the document is left as it was.

## How it is put together

Everything that changes the document is a command, defined in [app/src/editor.rs](../app/src/editor.rs). The panel, the mouse in the view and the MCP tools all make commands and hand them to the same function. Settling a form, notes and undo are therefore written once.

The window and hidden mode draw the same frame, in [app/src/shell.rs](../app/src/shell.rs). A screenshot taken with no window shows exactly what the window would.

After a change, only what changed is rebuilt ([app/src/stage.rs](../app/src/stage.rs)). A form whose settings or colour changed is built again. A form that only moved has its place changed on the card and builds nothing.
