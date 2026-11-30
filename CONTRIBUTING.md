# Contributing to Brickwright

Bug reports, ideas and changes are all welcome, and so are corrections and translations of the words. This page says what a bug report needs so that the problem can be found, how to improve the docs and translate the program, how to build and test a change, the rules the code keeps, and how a change reaches a release. A change that keeps the rules can be taken in as it is.

## Reporting a bug

Open an issue on GitHub, and say:

* Which version of Brickwright you ran, on which system (Windows, macOS or Linux) and which version of it;

* Which graphics card Brickwright found (see below);

* What you did, step by step, what you expected, and what happened instead;

* For a problem with a world or a prefab, the file - if you can share it.

Brickwright names the graphics card it draws with in its log, on a line like `info: card: NVIDIA GeForce RTX 4060 Ti (Vulkan)`. The log is printed in the terminal, so start Brickwright from one to see it: `& "C:\path\to\brickwright.exe" | Out-String` in PowerShell on Windows, `/Applications/Brickwright.app/Contents/MacOS/brickwright` in Terminal on macOS, or `brickwright` on Linux. On Windows, the `| Out-String` makes PowerShell wait for the windowed program and show what it printed when it closes.

## Reporting a security problem

Don't open a public issue for a security problem, such as a file that makes Brickwright read or write where it shouldn't. Report it privately instead, from the repository's Security tab, with **Report a vulnerability**. The report stays between you and the maintainers until a fix is out. [SECURITY.md](SECURITY.md) says what counts and which versions get fixes.

## Improving the docs and the words

The words are as much a part of Brickwright as the code, and a fix to them is as welcome as a fix to a bug. They live in four places:

| What                                                                 | Where                                                       |
| -------------------------------------------------------------------- | ----------------------------------------------------------- |
| Every word the program shows: labels, tooltips, notices and messages | [app/languages/en.json](app/languages/en.json)              |
| The help window's pages, which the ⓘ buttons open                    | [app/help/](app/help/), one Markdown file a page            |
| How the program works and is used, for readers new to it             | [README.md](README.md) and [docs/](docs/)                   |
| How the code is made, for contributors and agents                    | this page, [AGENTS.md](AGENTS.md), and each folder's README |

**A discrepancy, an inconsistency or an oversight** is worth reporting even if you don't fix it. That covers a page that says the program does something it doesn't, or no longer does; two pages, or a page and a tooltip, that disagree; one thing called by two names; a step left out of a procedure; a figure that is out of date; and a setting, launch argument or message that no page explains. Open an issue saying which page, what it says, and what the program does, or fix it in a pull request. Where the program and its words disagree and you can't tell which is wrong, say so in the issue: either may need the change.

**Better wording and better explanations** are welcome too: a sentence that can be read two ways, an idea used before it is introduced, an explanation that skips a step, or a page that would be clearer with an example. The words follow one standard, in [AGENTS.md](AGENTS.md#10-docs-and-writing): plain words for readers with no background, one idea a sentence, one term for each thing, and the point before the evidence. The units are microbricks, never studs.

The words in `en.json` and the help pages are built into the program, so a change to them is checked like code. Run the tests (see [Building and testing](#building-and-testing)): they check, among other things, that every list is spaced, that every page a ⓘ opens and every heading it points to exists, and that every key a sentence names, written `{key:rings}`, is a control. A heading of a help page may be what a ⓘ opens, so a change to a heading's words is a change to the code that points to it; the tests name any that no longer match.

## Translations

The editor speaks every language it has: the list at the foot of its panel chooses one, and the choice is kept for the next time. A translation is all of the words a user sees, in two kinds of file, and one row of code that names them ([app/src/language.rs](app/src/language.rs)):

1. **The program's words.** Copy [app/languages/en.json](app/languages/en.json) to `app/languages/<code>.json`, where `<code>` is the language's code as [BCP 47](https://www.rfc-editor.org/info/bcp47) writes it, such as `fr` or `pt-BR`. Translate every value. The keys stay as they are, since the code finds each sentence by its key, and so does everything in braces: a `{name}` is filled in by the program, and `{key:rings}` is drawn as the key of a control. The marks `**words**` (strong) and `*words*` (slanted) stay round the words they mark.

2. **The help pages.** Copy the pages of [app/help/](app/help/) you translate to `app/help/<code>/`, with the same file names and folders, since the program and the ⓘ buttons find a page by its path. A translated page keeps English's headings in the same number, level and order, translated: a ⓘ names a heading as English writes it, and the help finds the translated one in the same place. A page not yet translated is shown in English, so a translation can begin with a few. Pictures are shared, and a page links them as English's does, from [docs/images/](docs/images/).

3. **The row.** In [app/src/menus/help.rs](app/src/menus/help.rs), list the translated pages beside English's, as `pages![in "<code>": "Start here", ...]`. In [app/src/language.rs](app/src/language.rs), add the language to `LANGUAGES`: its code, its name in itself (such as "Français"), its words file, and that list of pages.

Then run the tests ([Building and testing](#building-and-testing)). They hold the translation to English and name every difference: a key missing or one English doesn't have, a sentence that doesn't keep English's braces, a page that isn't one of English's or whose headings don't line up with English's, and a page file that no list names. A word the language lacks is shown in English, but the tests ask for every one, so that the panel never mixes two languages.

The editor draws its words with egui's own fonts, which have the Latin, Greek and Cyrillic alphabets. A language written in another script, such as Chinese, Japanese, Arabic or Hindi, needs a font of its own built in, which adds to the program's size, and egui doesn't yet lay out text written right to left. Open an issue before translating into such a language, so that the font can be chosen first. A translation is reviewed by someone who reads the language where one can be found.

Some English stays out of a translation on purpose: text that only people building or changing Brickwright read, or that is typed as it is written. Most projects keep such text in English, Rust's own tools among them. It is:

* What the build and release jobs print ([xtask/words.json](xtask/words.json)), read only by someone building Brickwright from its source;

* The docs in [docs/](docs/), the READMEs and this page, written for people building and changing the program;

* The launch arguments and what `--help` prints ([docs/usage.md](docs/usage.md)), and the console's commands, which are typed as they are written;

* The MCP server's tools ([app/mcp/tools.json](app/mcp/tools.json)), which an AI model reads, not a person.

## Building and testing

You build Brickwright on your own computer to try your change and run the tests before you send it. That build is yours alone: releases are never built on anyone's computer (see [How a change reaches a release](#how-a-change-reaches-a-release)).

Building needs Rust and a C compiler. [docs/building.md](docs/building.md) says how to install both on Windows, macOS and Linux, and how to get the source. Then, in the source folder, the `BrickWright` folder that `git clone` makes:

```sh
cargo build --release
cargo test --workspace --release --features dev
cargo test --profile checked --workspace --features dev
cargo fmt
cargo clippy --workspace --all-targets --features dev
```

The first line builds the program. The second runs every test, including those of the parts built only for development (the `dev` feature, see [docs/usage.md](docs/usage.md)). The third runs the tests again with overflow checks and debug assertions on, so that a number too large for its type fails a test where it would otherwise wrap round unseen. The fourth formats the code as [rustfmt.toml](rustfmt.toml) says. The last runs clippy, Rust's linter, which must find nothing: fix what it finds, or, where its advice would make the code worse, say why on the item with `#[expect(clippy::<lint>, reason = "...")]`.

The renderer's tests draw pictures, so they need a graphics card or a software renderer. Windows has one built in; on Linux it is Mesa's lavapipe, from the package `mesa-vulkan-drivers` on Debian and Ubuntu.

## How the code is written

These rules keep the program small, quick to build, and safe to give files from strangers. A change that breaks one will be asked to change.

* **Rust for everything that runs on the processor.** The program, its tests and its tools are Rust, and the web page is Rust compiled to WebAssembly. Other languages are used only where a platform takes nothing else: WGSL for the shaders that run on the graphics card, a small HTML, CSS and JavaScript shell that starts the web page, YAML for GitHub's workflows, and the files packaging asks for. Each step of a workflow is one line; the work of building and packing is done by `cargo xtask <job>`, a Rust program in [xtask/](xtask/) ([docs/building.md](docs/building.md#the-build-and-release-jobs-xtask)). There is no unsafe code: every crate forbids it, apart from one small, marked block in [app/src/main.rs](app/src/main.rs) that joins the terminal the program was started from on Windows, and one in a test that reads how much processor time it took on Windows.

* **Few dependencies.** A new crate must be worth its compile time and its size in the program. Turn off its default features and turn on only what is used. A proven crate is better than writing the same thing by hand, but don't add a crate of procedural macros.

* **Every new dependency is audited.** After adding or updating a crate, run `cargo audit` (install it once with `cargo install cargo-audit --locked`). It checks every crate in `Cargo.lock`, those that come with the new one too, against the [RustSec advisory database](https://rustsec.org/) of known security problems. A change that adds a crate with an open advisory will be asked to change. A crate that bundles C code, such as SQLite, carries its own copy of that code, so check that the copy is a version with no known problems.

* **Each language in its own file.** Shaders are `.wgsl` files, the words the program shows are in [app/languages/en.json](app/languages/en.json), the help window's pages are Markdown files in [app/help/](app/help/), and the MCP server's schemas are JSON files. Code of one language never goes in a string of another.

* **One place for each thing.** A behaviour has one shared helper. A form's setting is written once, in its form's table, which the panel, saves, the MCP server and the launch arguments all read.

* **The outline comes first.** A form's bricks are never traded for a less accurate outline. Fewer bricks are fine only when they fill exactly the same cells, which a shape digest checks.

* **Sizes are in microbricks,** the smallest step of Brickadia's grid, in the panel, the docs and the code.

* **A setting that can't be built** is built as the nearest that can, and its control shows what was built.

* **Every launch argument and environment variable** is described in [docs/usage.md](docs/usage.md), which `brickwright --help` prints. A test fails for one that is missing.

* **Saves of older versions are not read.** A change to the save format needs no code to read the old one.

### Input from outside

Files dropped on the window, prefabs on the clipboard, saves, settings files and requests to the MCP server all come from outside the program, and any of them may have been made to do harm. So each is checked before it is used: its size is limited, only known keys are taken, each value must be of its type, and nothing in it is used as a path, a command or an address. Tests feed such input hostile values, such as quotes, `;`, `&` and over-large numbers. The program starts no other program through a shell, and it makes no network request the user hasn't asked for.

### Tests

A change comes with tests. A test that checks a property, such as "every copy is identical" or "nothing lies outside the outline", is better than one that pins a single output, because it keeps holding when the output changes for a good reason. A bug fix comes with a test that fails when the bug is put back. A test of how long something takes measures processor time, since the clock also counts time spent on other programs. Tests open no window.

### Docs

A change updates the docs it touches, in [docs/](docs/), and the help pages in [app/help/](app/help/) if it changes what a player sees. The docs are written for readers who don't know the code. Introduce each idea in plain words before using it, give a small example, and link the real files. Instructions that differ between systems get a part for each of Windows, macOS and Linux, with commands that can be pasted as they stand: a path in the reader's own folders is written with the system's variable for it, such as `$HOME`, and a path that depends on where the reader put something, such as where Brickwright was unzipped, is a named variable set once from a placeholder, which later commands use. Every list has an empty line between its items, nested items too, so that all lists are spaced alike on GitHub and in the help window. The same goes for lists in the code's doc comments (`///` and `//!`), which are Markdown too; a test checks every one. Maths is written inline as ``$`x`$`` and displayed in a fenced `math` block, which is how GitHub shows it.

### Pictures in the docs and the help

The pictures in [docs/images/](docs/images/) are drawn by the editor itself, hidden, so that they show exactly what it draws. The forms and the editor are drawn over the ground's grid, one microbrick a cell. `--show grid` is in a build for development only, so the picture is drawn through `cargo run` with the `dev` feature, in the source folder:

```sh
cargo run --release --features dev -- --hidden --scene sphere:32x32x32 --view 35,30,0.8 --size 640x400 --show grid --screenshot docs/images/sphere.png
```

The help window shows some of the same pictures, so each picture is kept once, in `docs/images/`. A help page shows one with a Markdown picture line of its own, with the path relative to the page's folder, as GitHub reads it:

```markdown
![A cone built as a stack of round layers](../../../docs/images/cone.png)
```

That picture must also be listed in the `PICTURES` table in [app/src/menus/help.rs](app/src/menus/help.rs), which builds it into the program. A test fails for a picture a page shows that the table lacks, and for one in the table that no page shows.

Every picture added or changed is then compressed with [oxipng](https://github.com/oxipng/oxipng), which makes a PNG smaller without changing a pixel, so that the repository and the program stay small. It is a tool for your own computer and not part of the program:

```sh
cargo install oxipng --locked
oxipng -o max --strip safe docs/images/*.png
```

## Pull requests

A change made with an AI agent, such as Claude Code, is welcome on the same terms as any other. [AGENTS.md](AGENTS.md) is written for the agent: it says how to run the editor and check a change, and which of these rules agents most often miss.

Keep a pull request to one change, and say what it changes and how you tested it. For a change to what is drawn, add a picture from before and one from after. The checks run by themselves on Windows, Linux and macOS, and a pull request is merged only once they pass. The first pull request of someone new waits for a maintainer to approve the run, as GitHub does for every public repository.

Some things are left out on purpose, such as the game's advanced lighting and paid code signing. [docs/scope.md](docs/scope.md) lists them with the reasons. A change that adds one should say why the reason no longer holds.

## How a change reaches a release

Every release is built by GitHub, from the code in this repository, by the release workflow in [.github/workflows/release.yml](.github/workflows/release.yml). Nobody's own build is ever published, the maintainers' included, so that anyone can check that a download was made from the published code and nothing else. A change goes this way:

1. **You make the change** in your fork of the repository, then build it and run the tests on your computer, as [Building and testing](#building-and-testing) says.

2. **You open a pull request.** The checks in [.github/workflows/check.yml](.github/workflows/check.yml) build and test it on GitHub's Windows, Linux and macOS machines, and a maintainer reviews it.

3. **Once it is merged,** it is in the next release. A release starts when a maintainer pushes a version tag, such as `v0.5.0`. The release workflow then builds every package and the web page from the tagged code, lists their checksums in `SHA256SUMS`, and signs a build provenance attestation for each file, a record of which workflow built it from which commit.

4. **Anyone can check a download** with the GitHub CLI, which confirms that the file was built by that workflow from this repository ([GitHub's page on it](https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds)):

   ```sh
   gh attestation verify Brickwright-0.5.0-windows-x86_64.zip --repo Gameboard-dev/BrickWright
   ```

## Licence

Brickwright is under the MIT licence, in [LICENSE](LICENSE). By sending a change, you agree that it is under the same licence.
