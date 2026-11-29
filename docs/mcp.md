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
| `add_form` | Adds a form with settings, a place, quarter turns, flips, a colour and a material, and returns its id. With `grid` it joins that grid, beside the forms already there unless `at` is given; without, it gets a level grid of its own. A form put where others stand on its grid is set down on top of them. |
| `update_form` | Changes a form's settings, its place on its grid, its quarter turns, its colour or its material. `own_grid` moves it onto a grid of its own. `flip` takes true or false for each of the form's own x, y and z. |
| `update_grid` | Moves a grid to any place or turns it to any angle, with every form on it. |
| `remove_form` | Removes a form. |
| `undo`, `redo` | Step back and forward through the changes. |
| `screenshot` | A PNG of the editor, with the panel or without. |
| `quit` | Closes the editor. |

A material is given as its place in the game's list of materials, as the panel's Material list orders it: 0 is plastic, the usual one. A number past the end of the list is answered with the list. The colour's alpha holds the material's intensity, from `ff` for 0 to `00` for 10.

The tools are declared in [app/mcp/tools.json](../app/mcp/tools.json). The list the server gives a client also describes every form and setting, written in from the forms' settings tables, so a new form or setting needs no change here.

A call does everything it was asked or nothing. If one setting of several is wrong, none is changed, and the answer says which was wrong and what it should be. One call is one step of undo.

Where a setting cannot be built as asked, the nearest that can be is built and the setting is set to that. A person sees this in the view. Whoever drives the editor through the tools does not, so the answer says it: what was asked and what was built, from one template, and then why that setting of that form is held and how it is corrected. The reason is written once for each setting that can be held, beside its label and help in [app/languages/en.json](../app/languages/en.json), as its `limit`. A setting that was not named in the call counts as asked to stay as it was, so it is said too if it moved: changing only the span of a pointed arch can raise it. For example, adding a pointed arch 40 wide and 12 high answers:

```
Added form 2. The setting rise was asked or left as 12 and was built as 20, and now says 20.
A pointed arch is two arcs that meet at a point, and they cannot meet lower than half
the span. A rise lower than that is raised to half the span, rounded up. To have the
rise asked for, make the span at most twice the rise, or choose another kind.
```

The tools take no file paths and run no commands. Every argument is checked against a list of allowed keys before anything is changed.
