# Instructions for AI agents

This file is for an AI agent, such as Claude Code, that works on Brickwright's code; Claude Code reads it at the start of every session in this repository. It holds the project's standards for performance, maintainability, security and writing, and how to check a change before calling it done. [CONTRIBUTING.md](CONTRIBUTING.md) says the same rules for people, and both apply to an agent's work.

## 1. The project

Brickwright is an editor that turns shapes into bricks for the game Brickadia, and exports them as prefabs (BRZ) and worlds (BRDB) that the game loads. It is Rust throughout, drawn with wgpu, with its panel in egui, and it also runs as a web page compiled to WebAssembly.

| Folder | What it holds |
|---|---|
| `core/` | The forms, how a form is built as bricks, and the bricks' faces. No graphics. |
| `render/` | The renderer: wgpu, its shaders (`render/src/shaders/*.wgsl`) and its picture tests. |
| `app/` | The program: the window, the panel, export, the MCP server, the launch arguments. |
| `app/languages/en.json` | Every word the program shows. |
| `app/help/` | The help window's pages, in Markdown. |
| `pack/` | Builds the web page. |
| `docs/` | How the program works and is used, for readers new to the code. |

Read the doc for the area before changing it: [docs/renderer.md](docs/renderer.md) for drawing, [docs/pipeline.md](docs/pipeline.md) for how forms become bricks, [docs/usage.md](docs/usage.md) for the launch arguments, and [docs/scope.md](docs/scope.md) for what is left out on purpose and why.

## 2. Working on a change

- **Fix the thing asked, at the smallest scope.** Don't widen a fix into infrastructure work, and don't chase defects nobody has seen and nobody would notice. Note those instead.

- **Fix real bugs you find,** test them, and say what you fixed. A regression test counts only once it has been seen to fail with the bug put back.

- **Know what a check could show before running it.** Prefer the smallest direct check that could change the decision. Treat the maintainer's own observation as evidence.

- **Agree what "right" looks like before building anything visual,** from a reference picture or the maintainer's description. Take one subject at a time, and show a rough result early.

- **The maintainer judges pictures.** Give the full paths of the pictures and let them decide; your reading of a picture is not evidence that it looks right. You may state measured facts about it.

- **Check each complaint against the final pictures.** For each complaint, look at a picture made from the final code and say plainly whether it is answered.

- **Make complaints into tests** wherever they can be measured: copies identical, every opening enclosed, nothing past the outline.

- **Measure reference screenshots with code,** with a small program kept outside the repository, not by reading them by eye.

- **Stop after two rounds that don't converge.** Rethink the method with the maintainer rather than piling on special cases.

- **Never merge work whose pictures look wrong.** Check a doubtful idea with a cheap probe, or ask, before building it.

## 3. Building and checking

The commands are in [CONTRIBUTING.md](CONTRIBUTING.md#building-and-testing). Before saying a change is done, run all of these and report what they print:

```sh
cargo test --workspace --release --features dev
cargo test --profile checked --workspace --features dev
cargo fmt --all
cargo check -p brickwright-app --lib --target wasm32-unknown-unknown --release
cargo check -p brickwright-app --lib --target wasm32-unknown-unknown --release --features dev
```

The second runs the tests with overflow checks and debug assertions on. The last two are the web page's build, which has code of its own behind `cfg`; they must give no warnings.

- **One cargo job at a time.** Two at once wait on each other's lock.

- **Read long files by ranges** found with a search, never whole.

## 4. Running the editor

- **Hidden only.** An agent runs the editor with `--hidden`, never in a window, with a job such as `--screenshot <file>`. To drive it through its MCP server, add `--claude --port 0`, which takes a free port and prints it. Never use the default port, 7878, which the maintainer's own editor may be using. Stop every editor you started when you are done.

  ```sh
  cargo run --release --features dev -- --hidden --scene sphere --screenshot sphere.png
  ```

- **Before any benchmark** (`--bench`), check that no other Brickwright is running (`Get-Process brickwright` on Windows, `pgrep brickwright` elsewhere). Another copy shares the graphics card and skews frame times. If one is running, never stop it: say so beside the numbers, or wait and measure again.

- **Measure in release builds,** on a graphics card and with `--software` (Windows' WARP, or Mesa's lavapipe on Linux), and give the median.

## 5. Performance

- **Choose the data layout and the algorithm before writing.**

- **Prefer plain data,** contiguous arrays and tables, over trait objects in hot paths.

- **Be event-driven, cache, and do less.** Draw only when something changed; build only what changed.

- **Measure before and after,** and keep a change made for speed only if it measurably gains. Say the numbers.

- **Comments say why** this choice was made over the alternative, with a link to the source wherever a technique would otherwise be ambiguous.

## 6. Maintainability

- **Rust only,** for the program, its tests, its tools and its web page. No other language in the repository, and no unsafe code: every crate forbids it, apart from one marked block in [app/src/main.rs](app/src/main.rs).

- **Few dependencies, and fast compiles.** A new crate must be worth its compile time and its size in the program: turn off its default features (`default-features = false`) and turn on only what is used. Don't hand-write what a proven crate does well. Don't add a crate of procedural macros; `macro_rules!` is fine.

- **Consolidate; never repeat.** One shared helper per behaviour: before writing one, search for one that does the same. The code is organised into modules by what they do, a form's code lives in its own file, and modules stay small.

- **A setting is written once,** in its table, which drives everything that reads it: a form's settings in its form's file, which the panel, saves, the MCP server and the launch arguments read, and a Graphics setting in `ROWS` in [app/src/graphics.rs](app/src/graphics.rs).

- **Each language in its own file.** Shaders are `.wgsl` files, the words the program shows are in `en.json`, the help pages are Markdown in `app/help/`, and the MCP server's schemas are JSON files. Never code of one language in a string of another; that includes SVG, scripts, CSS and SQL.

- **Fidelity first.** Never trade a form's outline for fewer bricks. Reduce bricks only when the occupied shape is identical cell for cell, which a shape digest checks.

- **Units are microbricks,** the smallest step of Brickadia's grid, never studs: in the panel, the docs, the code and replies.

- **A setting that can't be built** is built as the nearest that can, and its control is set to what was built, with no message. As a side is dragged, such settings are passed over. A choice that silently does nothing is still a bug.

- **Every launch argument and environment variable** is described in [docs/usage.md](docs/usage.md), which `--help` prints; a test fails for one that is missing.

- **No compatibility with old saves.** A change to the save format needs no code to read the old one.

## 7. Security

- **Input from outside is checked before it is used:** dropped files, prefabs on the clipboard, saves, settings files and MCP or HTTP requests. Its size is limited, only an allowlist of known keys is taken, each value must be of its type, and nothing in it is used as a path, a command or an address.

- **Answers from a local service are untrusted:** accept only an allowlist of keys with strict types, never a path, a command or an address. Stop a service only through its own authenticated endpoint, never by killing processes.

- **Start programs with an argument array,** never through a shell, and never with command text built from data. Resolve each program to a full trusted path. Never take a program's path or command line from synced settings.

- **No `eval`,** in any form.

- **No network request the user hasn't asked for.** Downloads happen only on an explicit action of the user's.

- **Test with hostile values:** quotes, `&`, `;`, over-large numbers and wrong types.

- **Don't store passwords that aren't needed.** Never print, log or commit a secret, such as the MCP server's.

## 8. Portability and logs

- **Paths are derived or detected,** such as `%LOCALAPPDATA%` or the program's own folder. Never ship a path that is one person's. A path that is missing gives a clear message saying how to set it.

- **A failure log says** what failed, where, why (the code and the message), and what to do. One event per line, with levels, and no secrets. Verbose diagnostics go behind a switch.

- **A patch to third-party code** stays as a patch that can be applied again, with a header saying what it changes and why.

## 9. Tests

- **A change comes with tests.** A bug fix comes with a test that fails without the fix; check that it does by putting the bug back.

- **Prefer a test of a property** ("every copy is identical", "nothing lies outside the outline") over one that pins a single output, because it keeps holding when the output changes for a good reason.

- **A test of speed measures processor time,** not the clock, which also counts other programs.

- **Avoid global caches** that tests running in parallel share.

- **Tests open no window.**

- **For a change to what is drawn,** give before-and-after pictures drawn with `--screenshot`, with their paths. For every picture the change is not meant to alter, show that it is byte-identical before and after, on a graphics card and with `--software`.

## 10. Docs and writing

### The docs

- **A change updates the docs it touches,** in [docs/](docs/), and the help pages in [app/help/](app/help/) if a player would notice it. After changing a doc with a script, read its end again.

- **For readers with no background:** full paragraphs that introduce each idea in plain words, with a small example, and a plain reading beside every equation.

- **Instructions that differ between systems** get a part for each of Windows, macOS and Linux, with commands that can be pasted as they stand, or links to the official pages.

- **Code in the docs:** link the real files, and include only short real snippets: never invented code, and never links to line numbers.

- **Structure:** a short README, and `docs/` by topic.

- **Lists:** every list, in Markdown and in doc comments (`///`, `//!`), has an empty line between its items, nested items too; a test checks.

- **Maths on GitHub:** inline as ``$`x`$``; displayed in a fenced `math` block; `\mathrm`, never `\operatorname`; never plain `$...$` or `$$`. Check how it renders with `gh api -X POST markdown -f mode=gfm -F text=@file`.

### The reader's load, in each paragraph

- **The point before the evidence.** Put the conclusion first, or at the end of a short sentence, never after a run of clauses.

- **One new idea per sentence,** and every step written: don't jump from A to D.

- **One term per concept,** used again where it is reused, never rotated with synonyms.

- **No notes to self.** Each sentence makes sense to someone reading only that page. Introduce a thing before referring to it.

- **The mechanism, then its consequence:** say why each mechanism matters.

- **Procedures in full:** what goes in, what is done, what comes out, and why.

- **No arbitrary numbers or labels.** Give each its purpose.

- **Tables carry runs of figures; prose argues.**

- **To shorten, cut whole units,** not every sentence a little.

### Patterns to avoid, in each sentence

Act when several appear together. One instance of a pattern marked *weak alone* is no reason to act.

| # | Pattern | What to do |
|---|---|---|
| 1 | Not X but Y (also split across sentences) | State the point; keep a contrast only if both halves carry information |
| 2 | One-line closers, dramatic fragments | Cut a closer that repeats; merge fragments into a claim |
| 3 | Sayings that sound deep ("at its core") | Replace with the specific claim |
| 4 | A staged run-up ("Let's dive in", "Here's the thing") | Remove it and start on the point |
| 5 | Arguing with no one ("To be clear") | Remove the defence; state any real claim |
| 6 | Forced triads | Check each item is distinct; merge or vary |
| 7 | Repeated sentence openings | Merge, change the subject, or begin with the action |
| 8 | Dashes (em, en, ` -- `) as connectors | Use a period, comma, colon or parentheses; never in code (*weak alone* once) |
| 9 | Stacked qualifiers | Keep only what the evidence supports (*weak alone*) |
| 10 | Hyphenated pairs after the noun | "the report is high quality" (*weak alone*) |
| 11 | Passive voice, missing subjects | Make the actor clear (*weak alone*) |
| 12 | Overused AI words: additionally, crucial, delve, enhance, garner, highlight (verb), intricate, key (adjective), landscape (abstract), meticulous, pivotal, robust (figurative), showcase, tapestry, testament, underscore, valuable, vibrant | Use the plain word; technical uses stay |
| 13 | Inflated significance ("a pivotal moment") | Keep the fact; end on the last concrete fact |
| 14 | Vague association ("linked to") | Name the relationship |
| 15 | Shallow -ing riders ("ensuring", "reflecting") | Keep the fact; cut the rider |
| 16 | Sales language ("breathtaking", "renowned") | Say what the thing is |
| 17 | Borrowed authority ("experts argue") | Name the source and what it said, or cut |
| 18 | Avoiding is, are, has ("serves as", "boasts", "features") | Use is, are, has |
| 19 | Bold as decoration; lists of bold labels | Remove it; turn the list into prose when its labels carry nothing |
| 20 | Decorative headings (Title Case, emoji, rules everywhere) | Sentence case; name what the section holds |
| 21 | Curly quotes where straight ones are used | Match the target (*weak alone*) |
| 22 | Chatbot residue ("I hope this helps") | Remove the wrapper; keep the content |
| 23 | Disclaimers about what you know, and guesses | Say what the source doesn't show, or cut |
| 24 | The heading repeated in the first sentence | Remove the sentence |
| 25 | Writing about the document ("this section covers") | Write about the subject (*weak alone* once) |
| 26 | Re-explaining what the reader knows (replies only) | Lead with the decision |

Leave a watched phrase alone inside a quotation, a title, a proper name, or a passage about the phrase itself. Keep the details that carry a writer's voice.

## 11. Git and publishing

- **Don't push, tag or publish** unless the maintainer asks. A tag starting with `v` builds and publishes a release.

- **`git add` explicit paths only.** Never commit build folders, downloads, model weights, DLLs, pictures other than the docs' own, secrets, or settings of your own.

- **Nothing private in a public repository.** Commits use a noreply author. Before every push, search the commits being pushed for names, email addresses, user paths and secrets.

- **Third-party material never goes in the repository:** other people's code, reference pictures, papers. Read it for reference only.

- **Commit messages** say what changed and why, and end with a `Co-Authored-By:` line for the model that wrote the change.

- **Keep each file's line endings,** and don't edit files with `sed -i`, which can change them. Don't reformat code you aren't changing.
