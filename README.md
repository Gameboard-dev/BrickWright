# Brickwright

Brickwright is an editor that turns shapes into [Brickadia](https://brickadia.com) bricks. You add forms, shape them in a panel or by dragging their dots, and send the result to the game as a prefab on the clipboard or as a saved world.

<img src="docs/images/editor.png" width="700" alt="The editor: the panel down the left side, with the Add list, the grids and a torus's settings, and the torus in the view with its blue dots">

This is its rewrite, built in stages. So far it has nine forms: a cube, a circle, an arch, a spline, a Bézier path, a pyramid, a cone, a sphere and a revolve. The panel also offers a torus, which is the circle started with a round band. A circle stretched into an oval is called an ellipse, and a sphere longer one way than another an ellipsoid. Around the forms is the editor: undo, saves, rulers, and tools to select several forms, cut a part out of a form and flip it. It has both ways into the game, a renderer that draws millions of bricks, and a server that lets an AI model drive it. The same program runs as a web page.

<img src="docs/images/arch-face.png" width="170" alt="A round arch seen face on, laid as ramps and rectangles"> <img src="docs/images/torus.png" width="170" alt="A torus of sloped bricks"> <img src="docs/images/vase.png" width="170" alt="A vase turned round an upright axis, with a belly, a neck and a lip"> <img src="docs/images/dome.png" width="170" alt="A dome of flat facets">

An arch, a torus, a revolve and a sphere cut to a dome. How each is built is in [docs/pipeline.md](docs/pipeline.md).

Sizes and distances are in microbricks, the smallest step of Brickadia's grid.

## Try it

Build the program with a current Rust toolchain:

```sh
cargo build --release
```

Open the editor:

```sh
target/release/brickwright
```

It starts with one cube. Add a circle from the panel, drag it to move it, and press Ctrl+C to copy it. Then paste in Brickadia with Ctrl+V.

Ctrl+C reaches the clipboard on Windows only. On Linux and macOS it writes the prefab file and says where it is, and that file can be copied into the game by hand.

Every launch argument, environment variable, mouse action and key is in [docs/usage.md](docs/usage.md), which `brickwright --help` prints.

## What is where

| Folder | What it holds |
|---|---|
| [core/](core/) | Forms, the one path from a form to its bricks, the bricks' shapes, and which of their sides can be seen. It opens no window and no file. |
| [render/](render/) | The renderer: brick sets in, frames out, through wgpu. |
| [app/](app/) | The program: the editor, its panel and view, saves, export to the game, the MCP server and the web page. Its words are in [app/languages/](app/languages/). |
| [pack/](pack/) | `brickwright-pack`, the tool that makes the web page into one file. |
| [packaging/](packaging/) | Files the release packages for Linux and macOS are made with. |
| [docs/](docs/) | How it works, by topic. |

## Read more

- [docs/usage.md](docs/usage.md): arguments, environment variables, mouse and keys.
- [docs/editor.md](docs/editor.md): the panel, moving and resizing, and saves.
- [docs/mcp.md](docs/mcp.md): letting Claude drive the editor.
- [docs/building.md](docs/building.md): building, testing, hidden mode and the web page.
- [docs/pipeline.md](docs/pipeline.md): how a form becomes bricks.
- [docs/export.md](docs/export.md): getting a build into Brickadia.
- [docs/renderer.md](docs/renderer.md): how the renderer draws so many bricks quickly.

## Contributing and licence

How to report a bug, and the rules a change keeps, are in [CONTRIBUTING.md](CONTRIBUTING.md); security problems are reported as [SECURITY.md](SECURITY.md) says. Brickwright is under the MIT licence, in [LICENSE](LICENSE).
