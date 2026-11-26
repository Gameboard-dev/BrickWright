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
| `get_workspace` | The grids and forms as a save holds them, which form is selected, how many bricks they make, and any notes. |
| `add_form` | Adds a form with settings, a place, quarter turns and a colour, and returns its id. With `grid` it joins that grid; without, it gets a level grid of its own. |
| `update_form` | Changes a form's settings, its place on its grid, its quarter turns or its colour. `own_grid` moves it onto a grid of its own. `flip` and `mirror` take true or false for each of the form's own x, y and z. |
| `update_grid` | Moves a grid to any place or turns it to any angle, with every form on it. |
| `remove_form` | Removes a form. |
| `undo`, `redo` | Step back and forward through the changes. |
| `screenshot` | A PNG of the editor, with the panel or without. |
| `quit` | Closes the editor. |

The tools are declared in [app/mcp/tools.json](../app/mcp/tools.json). The list the server gives a client also describes every form and setting, written in from the forms' settings tables, so a new form or setting needs no change here.

A call does everything it was asked or nothing. If one setting of several is wrong, none is changed, and the answer says which was wrong and what it should be. One call is one step of undo.

Where a setting cannot be built as asked, the answer carries the same note the panel shows. For example, adding a cube 4 by 3 with walls 2 thick answers:

```
Added form 2. Note: Wall thickness 2 leaves no room inside this cube, so it was
built solid and Wall thickness was set to 0. Set Wall thickness to 1 or less, or
make the cube larger.
```

In hidden mode nobody moves the camera, so each screenshot is fitted to take in every form.

## Who may call it

The server listens on 127.0.0.1 only, so other computers cannot reach it. A web page open in a browser on the same computer could still try to post to it. A request is therefore refused unless:

- it names this computer as its host (`127.0.0.1` or `localhost`);
- it carries no web origin, or a local one;
- its body is `application/json`, which a page cannot send to another origin without asking first;
- its body is at most 1 MB.

The tools take no file paths and run no commands. Every argument is checked against a list of allowed keys before anything is changed.
