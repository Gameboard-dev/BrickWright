# render: drawing bricks

`brickwright-render` draws bricks with wgpu: brick sets go in, frames come out, in a window, in a picture with no window, or in the web page through WebGPU. It knows nothing of forms or of the editor's panel; [app/](../app/README.md) hands it bricks and a camera, and [core/](../core/README.md) makes the bricks.

A frame is drawn in passes: the shadow map from the sun, ambient occlusion where it is on, the bricks and the ground, what is seen through, the reflections in metal, then the marks over the scene. Each Graphics setting that costs time, such as shadows or soft shadows, is compiled out of the shaders when it is off, so that off costs nothing. [docs/renderer.md](../docs/renderer.md) explains every pass and setting, with measured costs on a graphics card and on the software renderers.

## The code

| File or folder | What it holds |
|---|---|
| `lib.rs` | What the crate offers the editor. |
| `gpu.rs` | The graphics card, as wgpu gives it, and which card is chosen. |
| `graphics.rs` | The Graphics settings, what a card allows, and what is best for it. |
| `renderer.rs` | The renderer: brick sets kept on the card, and the frame drawn from them. |
| `pipelines.rs` | What is made once and kept: pipelines, layouts and the shadow map. |
| `tiles.rs` | Bricks as the card is given them: faces, sorted into tiles and directions. |
| `camera.rs` | The camera and the sun. |
| `occlusion.rs`, `ssr.rs`, `post.rs` | Ambient occlusion, the reflections in metal, and copying one picture into another. |
| `through.rs` | The faces seen through, drawn in any order into pictures of their own and laid over the rest. |
| `offscreen.rs` | A picture drawn with no window, for screenshots, tests and measurements. |
| `faults.rs` | What goes wrong on the card once it is open, such as the device being lost. |
| `shaders/` | The WGSL shaders. `common.wgsl` is what the scene's shaders share, put before each; `materials.wgsl` holds each material's look. |

## Testing

The tests in `tests/` draw pictures with no window and check their pixels, so they need a graphics card or a software renderer: Windows' WARP, or Mesa's lavapipe on Linux ([docs/building.md](../docs/building.md#tests)). Each test file runs in a process of its own.

```sh
cargo test -p brickwright-render --release
```

A change to what is drawn comes with before-and-after pictures, and every picture it isn't meant to change stays the same to the byte, on a card and in software. A shader must also stay quick on the software renderers, where every pixel costs processor time; [AGENTS.md](../AGENTS.md#code-that-runs-for-every-pixel) has the rules and the reference frame times.
