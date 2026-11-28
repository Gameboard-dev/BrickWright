# Brickwright

Brickwright is an editor that turns shapes into [Brickadia](https://brickadia.com) bricks. You add forms, shape them in a panel or by dragging their dots, and send the result to the game as a prefab on the clipboard or as a saved world.

This is its rewrite, built in stages. So far it has two forms (a cube and a circle), the editor around them (undo, saves, rulers), both ways into the game, a renderer that draws millions of bricks, and a server that lets an AI model drive it. The same program runs as a web page.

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

It starts with one cube. Add a circle from the panel, drag it to move it, and press Ctrl+C. Then paste in Brickadia with Ctrl+V.

Every launch argument, environment variable, mouse action and key is in [docs/usage.md](docs/usage.md), which `brickwright --help` prints.

## What is where

| Folder | What it holds |
|---|---|
| [core/](core/) | Forms, the one path from a form to its bricks, the bricks' shapes, and which of their sides can be seen. It opens no window and no file. |
| [render/](render/) | The renderer: brick sets in, frames out, through wgpu. |
| [app/](app/) | The program: the editor, its panel and view, saves, export to the game, the MCP server and the web page. Its words are in [app/languages/](app/languages/). |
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

How to report a bug or a security problem, and the rules a change keeps, are in [CONTRIBUTING.md](CONTRIBUTING.md). Brickwright is under the MIT licence, in [LICENSE](LICENSE).
