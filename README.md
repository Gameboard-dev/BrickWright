# Brickwright

Brickwright is an editor that turns shapes into [Brickadia](https://brickadia.com) bricks. This is its rewrite, built in stages. So far it has the foundation: a renderer that draws millions of bricks, a window with a camera, a hidden mode for pictures and measurements, and the same program as a web page.

Sizes and distances are in microbricks, the smallest step of Brickadia's grid.

## Try it

Build the program with a current Rust toolchain:

```sh
cargo build --release
```

Open the window on a generated landscape of 1.6 million bricks:

```sh
target/release/brickwright
```

Drag with the left button to turn the camera, drag with the right button to slide the scene, and roll the wheel to move nearer. The keys W, A, S, D, Q and E fly. The window's title shows the number of bricks and the frame time.

Every launch argument is listed by `brickwright --help`. The text it prints is [app/src/usage.txt](app/src/usage.txt).

## What is where

| Folder | What it holds |
|---|---|
| [core/](core/) | Bricks, their shapes, and which of their sides can be seen. It opens no window and no file. |
| [render/](render/) | The renderer: brick sets in, frames out, through wgpu. |
| [app/](app/) | The program: the window, the camera, hidden mode and the web page. |
| [docs/](docs/) | How it works, by topic. |

## Read more

- [docs/building.md](docs/building.md): building, testing, hidden mode and the web page.
- [docs/renderer.md](docs/renderer.md): how the renderer draws so many bricks quickly.
