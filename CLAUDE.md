# Instructions for AI agents

This file is for an AI agent, such as Claude Code, that works on Brickwright's code. Claude Code reads it at the start of every session in this repository. It holds what an agent most often gets wrong here; [CONTRIBUTING.md](CONTRIBUTING.md) holds the full rules, which apply to an agent's work as to anyone's. Read that first.

## The project

Brickwright is an editor that turns shapes into bricks for the game Brickadia, and exports them as prefabs and worlds the game loads. It is Rust throughout, drawn with wgpu, with its panel in egui.

| Folder | What it holds |
|---|---|
| `core/` | The forms, how a form is built as bricks, and the bricks' faces. No graphics. |
| `render/` | The renderer: wgpu, its shaders (`render/src/shaders/*.wgsl`) and its picture tests. |
| `app/` | The program: the window, the panel, export, the MCP server, the launch arguments. |
| `app/languages/en.json` | Every word the program shows. |
| `app/help/` | The help window's pages, in Markdown. |
| `pack/` | Builds the web page. |
| `docs/` | How the program works and is used, for readers new to the code. |

Read the doc for the area before changing it: [docs/renderer.md](docs/renderer.md) for drawing, [docs/pipeline.md](docs/pipeline.md) for how forms become bricks, [docs/usage.md](docs/usage.md) for the launch arguments.

## Building and checking

The commands are in [CONTRIBUTING.md](CONTRIBUTING.md#building-and-testing). Before saying a change is done, run all of these and report what they print:

```sh
cargo test --workspace --release --features dev
cargo fmt --all
cargo check -p brickwright-app --lib --target wasm32-unknown-unknown --release
```

The last is the web page's build, which has code of its own behind `cfg`; it must give no warnings. Run one cargo command at a time: two at once wait on each other's lock.

## Running the editor

An agent runs the editor hidden, never in a window: `--hidden`, with a job such as `--screenshot <file>`. To drive it through its MCP server, add `--claude --port 0`, which takes a free port and prints it. Never use the default port, 7878, which the maintainer's own editor may be using, and stop every editor you started when you are done.

```sh
cargo run --release --features dev -- --hidden --scene sphere --screenshot sphere.png
```

Before timing anything (`--bench`), check that no other Brickwright is running. Another copy shares the graphics card and skews the times. Never stop one you did not start; say beside the numbers that it was running.

## Rules agents break most

- **One place for each thing.** Before writing a helper, search for one that does the same. A setting is one row of its table: a form's in its form's file, a Graphics setting in `ROWS` in [app/src/graphics.rs](app/src/graphics.rs).

- **Each language in its own file.** Words the program shows go in `en.json`, never in a Rust string. Shaders are `.wgsl` files. No code of one language in a string of another.

- **No new crate** without saying why it is worth its build time and size, and never one of procedural macros.

- **Sizes are in microbricks,** never studs, in code, docs and replies.

- **Tests:** a bug fix comes with a test that fails without the fix; check that it does by putting the bug back. Prefer a test of a property over one that pins an output. A test of speed measures processor time.

- **Docs:** a change updates the docs and help pages it touches, in the style CONTRIBUTING.md describes. Every list, in Markdown and in doc comments, has an empty line between its items; a test checks.

- **Every launch argument and environment variable** is described in [docs/usage.md](docs/usage.md); a test fails for one that is missing.

- **Input from outside** (files, the clipboard, saves, settings, MCP requests) is checked before it is used: its size is limited, only known keys are taken, and nothing in it becomes a path, a command or an address. No program is started through a shell, and no network request is made that the user didn't ask for.

- **Don't change line endings or reformat code you aren't changing.**

## Changes to what is drawn

A person judges whether a picture looks right; an agent's description of a picture is not evidence. For a change meant to alter the picture, give before-and-after pictures drawn with `--screenshot`, and their paths. For any picture the change is not meant to alter, show that it is byte-identical before and after, on a graphics card and with `--software` (Windows' software renderer, or Mesa's lavapipe on Linux).

## What an agent doesn't do

- Push, tag, or publish anything, unless the maintainer asks. A tag starting with `v` builds and publishes a release.

- Commit files that are built, downloaded or private: build folders, pictures other than the docs' own, secrets, settings of your own.

- Add something [docs/scope.md](docs/scope.md) leaves out on purpose without first saying why its reason no longer holds.
