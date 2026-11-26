# Letting Claude drive the editor

Brickwright can be driven by an AI model through the Model Context Protocol (MCP). The model adds and changes forms, looks at pictures of the result, and closes the editor when it is done. The same tools also serve as a way to test the editor with no window.

## Starting it

With a window, on the usual port:

```sh
brickwright --claude
```

With no window, on any free port:

```sh
brickwright --claude --hidden --port 0
```

Either way the program prints where it listens:

```
mcp: http://127.0.0.1:63504/mcp
```

Give that address to the model's MCP client as an HTTP server. Automated runs use the hidden form only, and end it with the `quit` tool.

## The tools

| Tool | What it does |
|---|---|
| `get_workspace` | The grids and forms as a save holds them, which form is selected, and how many bricks they make. |
| `add_form` | Adds a form with settings, a place, quarter turns and a colour, and returns its id. With `grid` it joins that grid; without, it gets a level grid of its own. |
| `update_form` | Changes a form's settings, its place on its grid, its quarter turns or its colour. `own_grid` moves it onto a grid of its own. `flip` and `mirror` take true or false for each of the form's own x, y and z. |
| `update_grid` | Moves a grid to any place or turns it to any angle, with every form on it. |
| `remove_form` | Removes a form. |
| `undo`, `redo` | Step back and forward through the changes. |
| `screenshot` | A PNG of the editor, with the panel or without. |
| `quit` | Closes the editor. |

The tools are declared in [app/mcp/tools.json](../app/mcp/tools.json). The list the server gives a client also describes every form and setting, written in from the forms' settings tables, so a new form or setting needs no change here.

A call does everything it was asked or nothing. If one setting of several is wrong, none is changed, and the answer says which was wrong and what it should be. One call is one step of undo.

Where a setting cannot be built as asked, the nearest that can be is built and the setting is set to that. A person sees this in the view. Whoever drives the editor through the tools does not, so the answer says it, with one sentence for each such setting, all from one template. For example, adding a pointed arch 40 wide and 12 high answers:

```
Added form 2. The setting rise was asked as 12 and was built as 20. Not every size
can be built from the game's bricks with the form's other settings, so the nearest
that can be was built, and the setting now says 20.
```

The tools take no file paths and run no commands. Every argument is checked against a list of allowed keys before anything is changed.
