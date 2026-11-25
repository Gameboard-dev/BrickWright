# Building, testing and running

## The desktop program

```sh
cargo build --release
```

The program is `target/release/brickwright` (`brickwright.exe` on Windows). It needs a graphics card with a Vulkan driver.

Run without arguments, it opens the editor on one cube. `brickwright --help` prints every launch argument and environment variable; the text is [usage.md](usage.md).

## Tests

```sh
cargo test --workspace --release
```

The renderer's tests in [render/tests/picture.rs](../render/tests/picture.rs) draw pictures with no window and check their pixels, so they need a graphics card.

## Hidden mode

Hidden mode opens no window. It exists for pictures and measurements, and automated runs use only it.

A picture of the scene, written as a PNG:

```sh
brickwright --hidden --screenshot picture.png
```

The time a frame takes, measured over 200 frames while the camera turns once round the scene:

```sh
brickwright --hidden --bench 200
```

Each frame is waited for until the card has finished it, so the time printed is the processor's work to issue the frame plus the card's work to draw it. The screen's refresh rate plays no part.

`--smoke` is a self-test of the window itself. It opens the window without showing it, draws 60 frames through the same path a visible window uses, prints the frame time and closes.

## Raw brick files

`--scene <file>` shows a raw brick file in place of a form or the generated landscape. A raw brick file is a plain list of bricks, for carrying a scene from one program to another when measuring. It is not a save format. [core/src/raw.rs](../core/src/raw.rs) describes the layout and reads it. A file is refused, with the reason in words, if its length or any brick in it is wrong.

## The web page

The same program runs as a web page in a browser with WebGPU (current Chrome and Edge). It needs two tools, installed once:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129
```

The version of `wasm-bindgen-cli` must match the `wasm-bindgen` version pinned in [app/Cargo.toml](../app/Cargo.toml) exactly, or the tool refuses the build.

Build the page into `app/web/pkg`:

```sh
cargo build --release -p brickwright-app --lib --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir app/web/pkg target/wasm32-unknown-unknown/release/brickwright_app.wasm
```

A browser will not load the page's script from a file on disk, so the folder [app/web/](../app/web/) has to be served by a web server, even one that only your own computer can reach. Any static file server will do. Then open its address in the browser.

The page is the editor with its panel. It has no saves and no export: a web page can write no files and put none on the clipboard. A browser without WebGPU gets a message saying so.
