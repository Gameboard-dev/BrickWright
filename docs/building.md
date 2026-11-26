# Building, testing and running

## The desktop program

```sh
cargo build --release
```

The program is `target/release/brickwright` (`brickwright.exe` on Windows). It needs a graphics card with a Vulkan driver. `cargo run --release` builds and starts it.

The workspace has a second, small program, `brickwright-pack`. It is not part of the editor: it is the tool that makes the web page (see below), and it is only built or run when asked for by name, with `cargo run --release -p brickwright-pack`.

On Windows the program file carries its own icon, which is what File Explorer and a pinned taskbar button show. [app/build.rs](../app/build.rs) writes it into the file at build time from the two pictures in `app/assets`, the same two the window uses. This works with Microsoft's linker, which is the usual Rust toolchain on Windows.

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

The same editor runs as a web page in a browser with WebGPU (current Chrome and Edge). The page is one file, `dist/index.html`, which opens straight from disk: double-click it, or drag it into the browser. It needs no web server.

Building it needs two tools, installed once:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129
```

The version of `wasm-bindgen-cli` must match the `wasm-bindgen` version pinned in [app/Cargo.toml](../app/Cargo.toml) exactly, or the tool refuses the build.

Then:

```sh
cargo run --release -p brickwright-pack
```

A page opened from disk may not fetch other files, which is why a page made of several files needs a server. [pack/src/main.rs](../pack/src/main.rs) therefore makes the page one file. It compiles the editor to WebAssembly and writes `dist/index.html` from [app/web/index.html](../app/web/index.html), with the style, the icon, the scripts and the compiled program all inside it.

The page has no saves and no export: a web page can write no files and put none on the clipboard. A browser without WebGPU gets a message saying so.

## Other systems

The program is written to build on Windows, Linux and macOS. Each draws with its own graphics layer, chosen in [render/Cargo.toml](../render/Cargo.toml): Vulkan on Windows and Linux, Metal on macOS. The program's own files go where each system keeps such files (see [app/src/places.rs](../app/src/places.rs)).

Only the Windows build has been built and run so far. On Linux and macOS, Copy cannot put the prefab on the clipboard; it writes the prefab file and says where it is. Brickadia's worlds folder is known only on Windows, so elsewhere set `BRICKWRIGHT_WORLDS`.
