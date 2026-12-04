# Instructions for AI agents

This file is for an AI agent that works on Brickwright's code, such as Claude Code, Codex, Cursor or GitHub Copilot; most read a file named `AGENTS.md` by themselves, and Claude Code reads it through [CLAUDE.md](CLAUDE.md). It holds the project's standards for performance, maintainability, security and writing, and how to check a change before calling it done. [CONTRIBUTING.md](CONTRIBUTING.md) says the same rules for people, and both apply to an agent's work.

## 1. The project

Brickwright is an editor that turns shapes into bricks for the game Brickadia, and exports them as prefabs (BRZ) and worlds (BRDB) that the game loads. It is Rust throughout, drawn with wgpu, with its panel in egui, and it also runs as a web page compiled to WebAssembly.

| Folder                            | What it holds                                                                                                            |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| [core/](core/README.md)           | The forms, how a form is built as bricks, and the bricks' faces. No graphics.                                            |
| [render/](render/README.md)       | The renderer: wgpu, its shaders (`render/src/shaders/*.wgsl`) and its picture tests.                                     |
| [app/](app/README.md)             | The program: the window, the panel, export, the MCP server, the launch arguments, and the words and help pages it shows. |
| [xtask/](xtask/README.md)         | The build and release jobs, run as `cargo xtask <job>`: the web page, the packages, the notices and the checksums.       |
| [packaging/](packaging/README.md) | The templates the packages are made from.                                                                                |
| `docs/`                           | How the program works and is used, for readers new to the code.                                                          |

Each folder's README maps its code, file by file or folder by folder. Read it, and the doc for the area, before changing anything there: [docs/renderer.md](docs/renderer.md) for drawing, [docs/pipeline.md](docs/pipeline.md) for how forms become bricks, [docs/usage.md](docs/usage.md) for the launch arguments, and [docs/scope.md](docs/scope.md) for what is left out on purpose and why.

## 2. Working on a change

* **Fix the thing asked, at the smallest scope.** Don't widen a fix into infrastructure work, and don't chase defects nobody has seen and nobody would notice. Note those instead.

* **Fix real bugs you find,** test them, and say what you fixed. A regression test counts only once it has been seen to fail with the bug put back.

* **Know what a check could show before running it.** Prefer the smallest direct check that could change the decision. Treat the maintainer's own observation as evidence.

* **Work from the sources, not from memory.** The references to rely on are the code itself and the papers and documentation a technique comes from. Before building on a published technique, ask the maintainer for the full text of its paper, naming the paper, rather than working from what you remember of it. If the text can't be had, carry on with what you have, and say which parts rest on memory.

* **Agree what "right" looks like before building anything visual,** from a reference picture or the maintainer's description. Take one subject at a time, and show a rough result early.

* **The maintainer judges pictures.** Give the full paths of the pictures and let them decide; your reading of a picture is not evidence that it looks right. You may state measured facts about it.

* **Check each complaint against the final pictures.** For each complaint, look at a picture made from the final code and say plainly whether it is answered.

* **Make complaints into tests** wherever they can be measured: copies identical, every opening enclosed, nothing past the outline.

* **Measure reference screenshots with code,** with a small program kept outside the repository, not by reading them by eye.

* **Stop after two rounds that don't converge.** Rethink the method with the maintainer rather than piling on special cases.

* **Never merge work whose pictures look wrong.** Check a doubtful idea with a cheap probe, or ask, before building it.

## 3. Building and checking

The commands are in [CONTRIBUTING.md](CONTRIBUTING.md#building-and-testing). Before saying a change is done, run all of these and report what they print:

```sh
cargo test --workspace --release --features dev
cargo test --profile checked --workspace --features dev
cargo fmt --all
cargo clippy --workspace --all-targets --features dev
cargo clippy --workspace --all-targets
cargo clippy -p brickwright-app --lib --target wasm32-unknown-unknown --release
cargo check -p brickwright-app --lib --target wasm32-unknown-unknown --release --features dev
```

The second runs the tests with overflow checks and debug assertions on. The three runs of clippy, Rust's linter, cover the program with and without its development parts and the web page's build, each of which has code of its own behind `cfg`; together with the last line, the web page's build with the development parts, they must give no warnings at all. Fix what clippy finds. Where its advice would make the code worse, keep the code and say why with `#[expect(clippy::<lint>, reason = "...")]` on the item, never a bare `#[allow]`; `expect` warns once the lint no longer fires, so the reason can't outlive the code. The web page's build needs clang ([docs/building.md](docs/building.md#the-web-page)).

When `Cargo.lock` changed, also run `cargo audit` (see [Languages, crates and unsafe code](#languages-crates-and-unsafe-code)).

* **One cargo job at a time.** Two at once wait on each other's lock.

* **Read long files by ranges** found with a search, never whole.

## 4. Running the editor

* **Hidden only.** An agent runs the editor with `--hidden`, never in a window, with a job such as `--screenshot <file>`. To drive it through its MCP server, add `--claude --port 0`, which takes a free port and prints it. Never use the default port, 7878, which the maintainer's own editor may be using. Stop every editor you started when you are done.

  ```sh
  cargo run --release --features dev -- --hidden --scene sphere --screenshot sphere.png
  ```

* **Before any benchmark** (`--bench`), check that no other Brickwright is running (`Get-Process brickwright` on Windows, `pgrep brickwright` elsewhere). Another copy shares the graphics card and skews frame times. If one is running, never stop it: say so beside the numbers, or wait and measure again.

* **Measure in release builds,** on a graphics card and with `--software` (Windows' WARP, or Mesa's lavapipe on Linux), and give the median.

## 5. Performance

Brickwright must stay quick with a million bricks on a graphics card, and usable on a computer that draws on its processor. Know which kind of code you are in, because each has its own rules.

### Reference numbers

These are medians at 1600 by 900 in a release build, from `--bench`. A change must not make any of them worse by more than the measurement's noise without saying so and why.

| Scene                                                         | Graphics card (RTX 4060 Ti, Vulkan)                                   | Windows' software renderer (WARP) |
| ------------------------------------------------------------- | --------------------------------------------------------------------- | --------------------------------- |
| A sphere                                                      | about 0.4 ms a frame (1.0 ms with ambient occlusion and soft shadows) | about 10 to 13 ms                 |
| The generated landscape, 1.6 million bricks (200,000 on WARP) | about 2.0 ms (5.5 ms with both)                                       | about 53 to 55 ms                 |
| Building the 1.6 million brick landscape                      | about 700 ms                                                          |                                   |

[docs/renderer.md](docs/renderer.md) keeps the full tables. Update them when a change moves the numbers.

### Code that runs every frame

The window's draw, the panel's layout, and anything they call.

* **No allocation once it is steady.** Keep a buffer and `clear()` it, rather than making a new `Vec` or `String` each frame.

* **No new GPU objects.** Buffers, textures, bind groups and pipelines are made when something changes, never per frame. Data goes into existing buffers with `queue.write_buffer`, and a buffer that is too small grows to twice the size, so that growing is rare. Pipelines are made again only when a Graphics setting changes.

* **No waiting on the GPU:** no reading back, no `map_async` waited on, and no `poll` with `Wait` on the path of a frame. Each of these stalls the frame until the card has finished everything before it.

* **No file or network access.** Read files once and keep what was read.

* **Work only for what changed.** A change of glow, cut or layer must not redraw the shadow map; only bricks moving, being added or being removed do (`shadows_stale` in `render/src/scene/mod.rs`). Cache what is the same from frame to frame, such as inverse matrices and bounds, with the flag that says when it is stale.

* **Draw only when something changed.** Frames are asked for by events. Something that moves, such as a hologram's bands, asks for frames only while it is in view, and never while the window rests (`app/src/run/rest.rs`, `app/src/run/pace.rs`).

### Code that runs for every brick or face

Building forms as bricks (`core/`), merging, faces, tiles.

* **No loop over all bricks inside a loop over all bricks.** Anything worse than O(n log n) in the number of bricks shows at a million. Find neighbours with a grid, an index or a sort, never by searching.

* **Plain data in contiguous arrays.** A brick is a small `Copy` struct, and bricks live in a `Vec`. No `Box<dyn Trait>`, `Rc` or `HashMap` per brick on a hot path. Sorting and then walking an array is usually quicker than hashing.

* **No cloning of large `Vec`s** to get round the borrow checker. Pass slices.

* **Reserve when the count is known and trusted,** with `Vec::with_capacity`. A count read from a file is not trusted (see [Security](#7-security)).

### Code that runs for every pixel

The shaders in `render/src/shaders/`.

* **A branch on a uniform is not free on a software renderer.** WARP computed a shadow-map read that a uniform `if` skipped, at 120 ms a frame. A feature that can be off is compiled out with a WGSL `override` constant, set when the pipeline is made (`shadows`, `soft_shadows`, `occlusion`, `sheen` in `common.wgsl`), so that "off" costs nothing and its pictures are byte-identical to before.

* **Count texture reads.** Each sample of a shadow map, depth or picture costs every pixel. An effect that needs many, such as ambient occlusion or reflections, runs at half size and is filtered up.

* **Every full-screen pass costs every pixel,** which a graphics card hardly notices and a software renderer does. A new pass needs its cost measured on WARP, and a default of off on the software renderer if it is large.

* **Keep a layout shared by Rust and WGSL in step,** and test it. The uniforms are written at named offsets that a test reads back from the shaders (`the_uniforms_are_written_where_the_shaders_read_them`), and the material numbers are tested the same way.

### Memory on the graphics card

* **Count what a texture costs.** The window's pictures and depth at 8 samples a pixel take about 160 MB at 1600 by 900. Make a texture only while its feature is on: with shadows off, the shadow map is one texel, not 64 MiB.

* **Everything that is only for drawing can be freed and made again,** since the window frees it while it rests. A new texture or buffer must be made again on demand, like the others.

### The web page

* **No threads and no blocking.** Use `web_time::Instant`, because `std::time::Instant` panics in a browser.

### Measuring

* **Measure before and after,** in release, on a graphics card and on the software renderer, with `--bench` and the median of a run of frames. Run the before and after one after the other, and more than once when the difference is small.

* **Check that no other Brickwright is running** (see [Running the editor](#4-running-the-editor)).

* **Profile before optimising.** Find where the time goes with a profiler, or by timing parts of the work, before changing code for speed. Keep a change made for speed only if it measurably gains, and say the numbers in the commit or the report.

* **Build time and size count too.** Check what a new crate adds with `cargo tree`, and keep its features trimmed.

## 6. Maintainability

The code is read far more often than it is written, by people and agents who don't know it. Every rule here is for that reader.

### Languages, crates and unsafe code

* **Rust for everything that runs on the processor:** the program, its tests, its tools, and the web page, which is Rust compiled to WebAssembly. Another language is used only where a platform takes nothing else, and its files stay small and hold no logic that Rust could hold:

  * **WGSL** for the shaders (`render/src/shaders/`), the language WebGPU runs on the graphics card.

  * **HTML, CSS and JavaScript** for the web page's shell (`app/web/`). A browser starts WebAssembly only from JavaScript, so `loader.js` does that: it unpacks the program, moves the loading screen's bar as it does, and shows a message where WebGPU is missing, and nothing more. The editor's own code can't run until it has started, so nothing of this can be Rust.

  * **YAML** for GitHub's workflows, and the formats that packaging asks for (`packaging/`). A workflow's step is one line: it installs a toolchain or a system package, or runs a job of xtask (`cargo xtask <job>`). Anything longer is a job in `xtask/`, in Rust, never a script in the YAML.

  No TypeScript, no Python, and no scripts of other languages in the repository.

* **No unsafe code:** every crate forbids it, apart from two marked blocks: one in [app/src/main.rs](app/src/main.rs) that joins the terminal on Windows, and one in the test [render/tests/software_ground.rs](render/tests/software_ground.rs) that reads the processor time Windows has given the test, which the standard library can't.

* **One exception to both: prebuilt native libraries loaded at run time,** such as the C++ libraries of stable-diffusion.cpp for a picture generator. Such a library is never committed: it is downloaded only when the user asks, from a fixed release, and checked against a hash written in the code before it is loaded. The unsafe code that calls it stays in one module of its own, which is the only other place a crate allows unsafe code, with a `// SAFETY:` comment on each block saying why the call is sound.

* **Few dependencies, and fast compiles.** A new crate must be worth its compile time and its size in the program. Turn off its default features (`default-features = false`) and turn on only what is used, with a comment over it in `Cargo.toml` saying what it is for and why it beats writing the same by hand. Don't add a crate of procedural macros; `macro_rules!` is fine.

* **Before adding a crate,** look at who maintains it, how recently it was released, whether it has known security problems ([RustSec](https://rustsec.org/)), whether it runs code at build time (`build.rs`) or has unsafe code, and that its licence is compatible with MIT. The release lists every crate's licence in `THIRD-PARTY-NOTICES.txt`.

* **Run `cargo audit` on every new dependency,** once it is in `Cargo.lock`, and again after `cargo update`. It checks every crate in the lock file against the [RustSec advisory database](https://rustsec.org/), including the crates that come with the new one and those built for one target only, such as the web page's. Fix every advisory it prints, by a newer version or another crate, or stop and report it; never add a crate with an open advisory. A crate that bundles C code, such as SQLite or zstd, is only as safe as the C it bundles: check which version of it the crate carries, since an advisory filed against one crate may not name another that bundles the same C. Install it once with `cargo install cargo-audit --locked`.

* **A patch to a crate** goes in `[patch.crates-io]`, pinned to a commit, with a comment saying why and when it can be taken out, as `brdb`'s is in [Cargo.toml](Cargo.toml).

### One place for each thing

* **Search before writing.** Before writing a helper, search for one that does the same, and use or extend it. Two copies of a behaviour drift apart.

* **A setting is written once,** in its table, which drives everything that reads it: a form's settings in its form's file, which the panel, saves, the MCP server and the launch arguments read, and a Graphics setting in `ROWS` in [app/src/menus/graphics.rs](app/src/menus/graphics.rs). A new Graphics setting is one row, its words in `en.json`, a section of `app/help/Menus/Graphics.md`, and a test that its default is right on a card and on the software renderer.

* **Each language in its own file.** Shaders are `.wgsl` files, the words the program shows are in `en.json`, the help pages are Markdown in `app/help/`, and the MCP server's schemas are JSON files. Never code of one language in a string of another; that includes SVG, scripts, CSS and SQL. JSON is built with `serde_json`, never with `format!`. A word the user sees written straight into the code, as `ui.label("Grids")`, is out of a translation's reach, and a test fails for it (`no_word_the_user_sees_is_written_in_the_code` in [app/src/text.rs](app/src/text.rs)).

### Structure

* **Modules by what they do,** each small enough to read whole. A form's code lives in its own file. When a file grows to mix several jobs, split it, as `app/src/viewport/` was.

* **A move is its own commit.** Moving code between files and changing it are separate commits, so that the move can be checked line for line.

* **Tests go at the end of a file,** in `mod tests`, or in a crate's `tests/` folder when they need a graphics card.

* **The smallest visibility that works.** Private by default, `pub(crate)` across a crate, `pub` only for another crate. Nothing is made `pub` only so that a test can reach it; put that under `#[cfg(test)]`.

### Types and errors

* **Make wrong states impossible to write.** An `enum` for a choice, rather than a `bool` or a string. A setting that only means something with another (soft shadows without shadows) is held to what can be built in one place (`Allowed::hold` in `render/src/graphics.rs`).

* **No `unwrap()` on anything from outside the program,** or on any I/O: return an error that says what to do, with its words from `en.json`. A panic in the editor loses the user's unsaved work.

* **`expect()` only on an invariant the code itself guarantees,** with a message that states the invariant, such as `expect("made with the first frame")`.

* **No casts with `as` on numbers from outside:** `as` truncates silently. Use `try_from`, and `checked_` arithmetic where a value could overflow. The `checked` profile runs every test with overflow checks on.

### Names and comments

* **Names are the domain's words,** used the same way everywhere: microbricks, see-through, bands. When the meaning of a thing changes, rename it everywhere, comments included.

* **Comments say why,** and which alternative was turned down and for what reason, with a link to the source of any technique. Keep doc comments true when the code under them changes.

* **No dead code.** Delete it rather than commenting it out. No `#[allow(dead_code)]` or `#[allow(unused)]` without a comment saying why. No `TODO` left in a change.

* **No warnings** from the compiler or from clippy, in any of the builds that [Building and checking](#3-building-and-checking) lists.

### The rest of the project's rules

* **Fidelity first.** Never trade a form's outline for fewer bricks. Reduce bricks only when the occupied shape is identical cell for cell, which a shape digest checks.

* **Units are microbricks,** the smallest step of Brickadia's grid, never studs: in the panel, the docs, the code and replies.

* **A setting that can't be built** is built as the nearest that can, and its control is set to what was built, with no message. As a side is dragged, such settings are passed over. A choice that silently does nothing is still a bug.

* **Every launch argument and environment variable** is described in [docs/usage.md](docs/usage.md), which `--help` prints; a test fails for one that is missing.

* **No compatibility with old saves.** A change to the save format needs no code to read the old one.

* **Every system builds.** Code for one system goes behind `cfg`, and the web page's build (`--target wasm32-unknown-unknown`) must still compile with no warnings. [docs/building.md](docs/building.md) says how to check the Linux and macOS builds from Windows.

## 7. Security

Brickwright opens files that strangers make, and runs a server that other programs on the computer can reach. Each part below names what could attack it, and what keeps it out.

### Who might attack, and how

* **A file made to do harm:** a prefab, world or save that is dropped on the window, opened, or pasted from the clipboard.

* **A web page in the user's browser,** sending requests to the MCP server's port on 127.0.0.1, or getting round the address check by rebinding a domain name to 127.0.0.1.

* **Another program on the same computer,** which can reach 127.0.0.1 as easily as the user's AI client.

* **A settings file** that has been changed, for example in a synced folder.

* **The supply chain:** a crate, an action used by the workflows, or a change in a pull request.

### Reading input from outside

Files, the clipboard, saves, settings files and MCP requests.

* **Limit the size before reading,** and read through `.take(limit)`, so that a file can't fill the memory. Each reader has its limit as a named constant, such as `MOST_BYTES` and `MOST_BRICKS` in `app/src/export/open.rs`.

* **Never allocate by a count from the input.** Check the count against its limit first; `Vec::with_capacity(count)` with a count read from a file is a way to use up memory with one number.

* **Limit what decompression makes,** not only the size of the compressed file: a few kilobytes can expand to gigabytes.

* **Take only known keys, each of its kind.** An unknown key or a value of the wrong type refuses the whole input, and what was there before stays. Never use a value as a path, a command or an address.

* **Index with `.get()`.** Indexing a slice with a number from the input panics when it is out of range, and a panic closes the editor.

* **Numbers from outside go through `try_from` and checked arithmetic,** never `as`, which wraps or truncates silently.

* **Test each reader with hostile values:** quotes, `&`, `;`, `..`, over-large and negative numbers, wrong types, cut-off files, and nesting too deep.

### Writing files

* **Never build a path from a name that came from outside without checking it.** A name has no separators (`/`, `\`), no `..`, no leading or trailing dots or spaces, a limited length, and is not one of Windows' reserved device names; `app/src/export/save.rs` does this for a world's name. The final path must lie inside the folder it was meant for.

* **Write through a temporary file and rename it,** so that a crash never leaves half a file where a whole one was. `app/src/places.rs` and `app/src/export/save.rs` do.

* **Don't overwrite what wasn't asked for.** Saving over a world needs the user's word (`--replace`).

### The MCP server

`app/src/mcp/mod.rs`, and [docs/mcp.md](docs/mcp.md).

* **It listens on 127.0.0.1 only,** never on every address.

* **Every request carries the secret,** which is compared without stopping at the first difference, so that the time taken does not reveal how much of a guess was right. The secret is kept in the system's store for secrets, never in a file of ours or a log, and is never put in an error, a URL or the output of a command, apart from `--mcp-headers`, which exists to print it.

* **The `Host` header must name 127.0.0.1 or localhost,** which stops a web page that rebinds its domain to 127.0.0.1. A request with an `Origin` header from a web page is refused. The server sends no CORS headers.

* **The body is limited** (`MOST_BYTES`), and a tool call the editor has not answered within two minutes (`PATIENCE`) is answered with an error.

* **Tools take names and numbers, never paths.** A tool that saves takes a world's name and writes in the game's folder.

### Other programs and the network

* **Start programs with an argument array,** never through a shell, and never with command text built from data. Resolve each program to a full trusted path. Only `xtask/` starts programs, each found as [docs/building.md](docs/building.md#the-build-and-release-jobs-xtask) says.

* **Never take a program's path or command line from synced settings.**

* **No `eval`,** in any form, and no building SQL text from data: the world files' SQL goes through `brdb`'s own statements.

* **Answers from a local service are untrusted:** accept only an allowlist of keys with strict types, never a path, a command or an address. Stop a service only through its own authenticated endpoint, never by killing processes.

* **No network request the user hasn't asked for.** Downloads happen only on an explicit action of the user's.

### Secrets

* **Never print, log or commit a secret.** Logs carry no secrets and no tokens.

* **Don't store passwords that aren't needed.**

* **GitHub's push protection** stops a known kind of secret from being pushed. Don't work round it.

### Workflows and releases

* **Actions are pinned to a full commit,** with their version in a comment, and only GitHub's own actions are allowed; the repository's settings refuse anything else. Dependabot proposes updates.

* **Each job has the least permission it needs.** Workflows read only by default; only the job that signs the attestations has `id-token: write` and `attestations: write`.

* **`actions/checkout` keeps `persist-credentials: false`,** so that later steps don't hold the token.

* **Never put text from a pull request or issue,** such as a title or a branch name, into a `run:` script through `${{ }}`. It is run as shell code. Pass it in an environment variable instead.

* **Never use `pull_request_target`,** which runs a stranger's code with the repository's secrets.

* **Builds use the committed `Cargo.lock`** (`--locked`), so that what is built is what was reviewed.

* **Releases are built only by the release workflow,** from a `v` tag, with attestations and `SHA256SUMS`. Never upload a build made anywhere else.

### Reporting

A security problem found in the code is reported privately, as [SECURITY.md](SECURITY.md) says, never in a public issue, a commit message or a pull request before it is fixed.

## 8. Portability and logs

* **Paths are derived or detected,** such as `%LOCALAPPDATA%` or the program's own folder. Never ship a path that is one person's. A path that is missing gives a clear message saying how to set it.

* **A failure log says** what failed, where, why (the code and the message), and what to do. One event per line, with levels, and no secrets. Verbose diagnostics go behind a switch.

* **A patch to third-party code** stays as a patch that can be applied again, with a header saying what it changes and why.

## 9. Tests

* **A change comes with tests.** A bug fix comes with a test that fails without the fix; check that it does by putting the bug back.

* **Prefer a test of a property** ("every copy is identical", "nothing lies outside the outline") over one that pins a single output, because it keeps holding when the output changes for a good reason.

* **A test of speed measures processor time,** not the clock, which also counts other programs.

* **Avoid global caches** that tests running in parallel share.

* **Tests open no window.**

* **For a change to what is drawn,** give before-and-after pictures drawn with `--screenshot`, with their paths. For every picture the change is not meant to alter, show that it is byte-identical before and after, on a graphics card and with `--software`.

## 10. Docs and writing

### The docs

* **A change updates the docs it touches,** in [docs/](docs/), and the help pages in [app/help/](app/help/) if a player would notice it. After changing a doc with a script, read its end again.

* **For readers with no background:** full paragraphs that introduce each idea in plain words, with a small example, and a plain reading beside every equation.

* **Instructions that differ between systems** get a part for each of Windows, macOS and Linux, with commands that can be pasted as they stand, or links to the official pages.

* **Paths in commands work for every reader.** A path in the reader's own folders is written with the system's variable for it: `$HOME` or `~` in a shell, `$HOME` or `$env:LOCALAPPDATA` in PowerShell, `%LOCALAPPDATA%` in prose. Never write one person's path, such as `C:\Users\you\...`. A path that depends on where the reader put something, such as where Brickwright was unzipped or cloned, is a variable with a plain name, set once in its own code block from a placeholder in angle brackets, beside the step that gives its value; every later command uses the variable. [docs/mcp.md](docs/mcp.md) sets `$brickwright` this way.

* **Code in the docs:** link the real files, and include only short real snippets: never invented code, and never links to line numbers.

* **Structure:** a short README, and `docs/` by topic.

* **Lists:** every list, in Markdown and in doc comments (`///`, `//!`), has an empty line between its items, nested items too. Every list item begins with a capital letter, even when it continues a sentence that ends in a colon.

* **Maths on GitHub:** inline as ``$`x`$``; displayed in a fenced `math` block; `\mathrm`, never `\operatorname`; never plain `$...$` or `$$`. Check how it renders with `gh api -X POST markdown -f mode=gfm -F text=@file`.

### The reader's load, in each paragraph

* **The point before the evidence.** Put the conclusion first, or at the end of a short sentence, never after a run of clauses.

* **One new idea per sentence,** and every step written: don't jump from A to D.

* **One term per concept,** used again where it is reused, never rotated with synonyms.

* **No notes to self.** Each sentence makes sense to someone reading only that page. Introduce a thing before referring to it.

* **The mechanism, then its consequence:** say why each mechanism matters.

* **Procedures in full:** what goes in, what is done, what comes out, and why.

* **No arbitrary numbers or labels.** Give each its purpose.

* **Tables carry runs of figures; prose argues.**

* **To shorten, cut whole units,** not every sentence a little.

### Patterns to avoid, in each sentence

Act when several appear together. One instance of a pattern marked *weak alone* is no reason to act.

| #  | Pattern                                                                                                                                                                                                                                      | What to do                                                                   |
| -- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| 1  | Not X but Y (also split across sentences)                                                                                                                                                                                                    | State the point; keep a contrast only if both halves carry information       |
| 2  | One-line closers, dramatic fragments                                                                                                                                                                                                         | Cut a closer that repeats; merge fragments into a claim                      |
| 3  | Sayings that sound deep ("at its core")                                                                                                                                                                                                      | Replace with the specific claim                                              |
| 4  | A staged run-up ("Let's dive in", "Here's the thing")                                                                                                                                                                                        | Remove it and start on the point                                             |
| 5  | Arguing with no one ("To be clear")                                                                                                                                                                                                          | Remove the defence; state any real claim                                     |
| 6  | Forced triads                                                                                                                                                                                                                                | Check each item is distinct; merge or vary                                   |
| 7  | Repeated sentence openings                                                                                                                                                                                                                   | Merge, change the subject, or begin with the action                          |
| 8  | Dashes (em, en, `--`) as connectors                                                                                                                                                                                                          | Use a period, comma, colon or parentheses; never in code (*weak alone* once) |
| 9  | Stacked qualifiers                                                                                                                                                                                                                           | Keep only what the evidence supports (*weak alone*)                          |
| 10 | Hyphenated pairs after the noun                                                                                                                                                                                                              | "the report is high quality" (*weak alone*)                                  |
| 11 | Passive voice, missing subjects                                                                                                                                                                                                              | Make the actor clear (*weak alone*)                                          |
| 12 | Overused AI words: additionally, crucial, delve, enhance, garner, highlight (verb), intricate, key (adjective), landscape (abstract), meticulous, pivotal, robust (figurative), showcase, tapestry, testament, underscore, valuable, vibrant | Use the plain word; technical uses stay                                      |
| 13 | Inflated significance ("a pivotal moment")                                                                                                                                                                                                   | Keep the fact; end on the last concrete fact                                 |
| 14 | Vague association ("linked to")                                                                                                                                                                                                              | Name the relationship                                                        |
| 15 | Shallow -ing riders ("ensuring", "reflecting")                                                                                                                                                                                               | Keep the fact; cut the rider                                                 |
| 16 | Sales language ("breathtaking", "renowned")                                                                                                                                                                                                  | Say what the thing is                                                        |
| 17 | Borrowed authority ("experts argue")                                                                                                                                                                                                         | Name the source and what it said, or cut                                     |
| 18 | Avoiding is, are, has ("serves as", "boasts", "features")                                                                                                                                                                                    | Use is, are, has                                                             |
| 19 | Bold as decoration; lists of bold labels                                                                                                                                                                                                     | Remove it; turn the list into prose when its labels carry nothing            |
| 20 | Decorative headings (Title Case, emoji, rules everywhere)                                                                                                                                                                                    | Sentence case; name what the section holds                                   |
| 21 | Curly quotes where straight ones are used                                                                                                                                                                                                    | Match the target (*weak alone*)                                              |
| 22 | Chatbot residue ("I hope this helps")                                                                                                                                                                                                        | Remove the wrapper; keep the content                                         |
| 23 | Disclaimers about what you know, and guesses                                                                                                                                                                                                 | Say what the source doesn't show, or cut                                     |
| 24 | The heading repeated in the first sentence                                                                                                                                                                                                   | Remove the sentence                                                          |
| 25 | Writing about the document ("this section covers")                                                                                                                                                                                           | Write about the subject (*weak alone* once)                                  |
| 26 | Re-explaining what the reader knows (replies only)                                                                                                                                                                                           | Lead with the decision                                                       |

Leave a watched phrase alone inside a quotation, a title, a proper name, or a passage about the phrase itself. Keep the details that carry a writer's voice.

## 11. Git and publishing

* **Don't push, tag or publish** unless the maintainer asks. A tag starting with `v` builds and publishes a release.

* **`git add` explicit paths only.** Never commit build folders, downloads, model weights, DLLs, pictures other than the docs' own, secrets, or settings of your own.

* **Nothing private in a public repository.** Commits use a noreply author. Before every push, search the commits being pushed for names, email addresses, user paths and secrets.

* **Third-party material never goes in the repository:** other people's code, reference pictures, papers. Read it for reference only.

* **Commit messages** say what changed and why, and end with a `Co-Authored-By:` line for the model that wrote the change.

* **Line endings are LF** in every file and every checkout, as [.gitattributes](.gitattributes) sets; don't change them. Don't reformat code you aren't changing.

## 12. Before you finish: review your own diff

Read the whole diff (`git diff`) as a reviewer would, and check each of these. Say in your report which you checked and what you found.

* **Correctness.** Each changed line does what the change says. Edge cases are handled: empty input, one item, the largest allowed, zero sizes, a window minimised to nothing.

* **Repetition.** No helper, constant or block of logic that already exists elsewhere is written again. Search for it.

* **Dead code.** Nothing left unused: no old function kept "in case", no commented-out code, no debugging output.

* **Performance.** Nothing new on a per-frame, per-brick or per-pixel path that allocates, waits, or searches (see [Performance](#5-performance)). Numbers measured if it could matter.

* **Dependencies.** Each new crate is worth its cost, has its features trimmed and its comment in `Cargo.toml`, and `cargo audit` prints no advisory (see [Languages, crates and unsafe code](#languages-crates-and-unsafe-code)).

* **Input from outside.** Every new reader limits sizes and counts, takes only known keys, and is tested with hostile values (see [Security](#7-security)).

* **Panics.** No new `unwrap()` on input or I/O, no indexing with an outside number, no `as` cast on an outside number.

* **Words and docs.** New words the program shows are in `en.json`; the docs and help pages the change touches say what it now does; lists are spaced.

* **Tests.** A test for each behaviour added or bug fixed, seen to fail without the change.

* **Pictures.** Pictures not meant to change are byte-identical; pictures meant to change are given, with their paths, for the maintainer to judge.

* **Scope.** Nothing in the diff that the task didn't ask for. A real bug found on the way is fixed with its own test and named in the report, or noted.
