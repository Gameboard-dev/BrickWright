# app: the editor

`brickwright-app` is the program: the window and its panel, the view, saves, export to Brickadia, the MCP server and hidden mode. The same crate is two things. Its `main.rs` is the desktop program, `brickwright`. Its library is what the web page is built from, compiled to WebAssembly, with the parts a web page can't have (the MCP server, opening files, the clipboard) left out behind `cfg`.

It draws through [render/](../render/README.md) and builds forms as bricks through [core/](../core/README.md). It owns everything the user sees and touches, and nothing about how a form becomes bricks or how a brick is drawn.

## The code

Each folder of `src/` holds one part of the editor; each file's first comment says what it does.

| Folder or file | What it holds |
|---|---|
| `main.rs` | The desktop program: reads the launch arguments, then runs the window, hidden mode, or an export. |
| `lib.rs` | What both builds share, and the web page's entry. |
| `args.rs` | The launch arguments, each described in [docs/usage.md](../docs/usage.md), which `--help` prints. |
| `language.rs` | The languages the program has, the one chosen at the foot of the panel, and where its words and help pages are. |
| `text.rs` | The program's words, read from the chosen language's file in `languages/`, and from English where it has none. |
| `places.rs` | Where the program keeps its own files, on each system, and the browser's storage on the web page. |
| `task.rs` | Long work done off the window's thread, with a bar. Desktop only. |
| `editor/` | The document of forms and the one way it changes, its saves, the materials, the bricks shown beside the forms, and the forms as the renderer has them. |
| `run/` | How the program runs: in a window or hidden, the frame both draw, and resting in the background and the pace of frames. |
| `viewport/` | The view: the mouse and keys in it, the camera, turning a form, and what is drawn over the scene. |
| `panel/` | The panel, its notices, and the pictures of the forms in its Add list. |
| `menus/` | The windows over the view: the Controls and Graphics menus, the console and the help. |
| `tools/` | The tools the panel turns on: the cut and the rulers. |
| `export/` | The game's own files: prefabs and worlds, the clipboard, opening them, and on the web page handing them to the browser. |
| `mcp/` | The MCP server, its HTTP and its secret ([docs/mcp.md](../docs/mcp.md)). Desktop only. |
| `ui/` | The pieces the interface is made of, and the little Markdown its words use. |

Beside `src/`:

| Folder or file | What it holds |
|---|---|
| `languages/` | Every word the program shows, a file for each language: `en.json` is English, which every other is checked against. |
| `help/` | The help window's pages, in Markdown, each listed in `menus/help.rs`. |
| `assets/` | The program's icon, the mouse-and-wheel pointer that Box Cut shows (at two sizes), and where each form's picture in the panel is taken from (`previews.json`). |
| `mcp/tools.json` | The MCP server's tools, as JSON schemas. |
| `web/` | The web page's small shell: its HTML, style, icon, its loading screen, and the script that starts it ([docs/building.md](../docs/building.md#the-web-page)). |
| `build.rs` | Puts the program's icon inside the Windows program file ([docs/building.md](../docs/building.md#releases)). |

## Building and testing

[CONTRIBUTING.md](../CONTRIBUTING.md#building-and-testing) has the commands and [docs/building.md](../docs/building.md) what to install. The crate's own tests run with:

```sh
cargo test -p brickwright-app --release --features dev
```

The `dev` feature adds what only development needs: test scenes, frame timing and pictures of what the window shows on request ([docs/usage.md](../docs/usage.md)). The tests open no window.

## Where to read more

- [docs/editor.md](../docs/editor.md): how the editor works and is used.

- [docs/usage.md](../docs/usage.md): every launch argument and environment variable, and hidden mode.

- [docs/export.md](../docs/export.md): getting a build into the game.

- [docs/mcp.md](../docs/mcp.md): driving the editor from an AI model.

- [AGENTS.md](../AGENTS.md): the standards the code is held to.
