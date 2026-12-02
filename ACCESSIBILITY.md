# Accessibility

Brickwright should be usable by anyone who builds for Brickadia, whatever computer they have and however they use it. That includes people who use a keyboard more than a mouse, people who use a screen reader or magnification, people with low vision or colour blindness, and people whose computer has no graphics card. It also includes people who want to change Brickwright's code.

This page says what Brickwright does today, where it falls short, what is expected of a change, and how to tell us about a barrier. It describes what has been checked, and says plainly where something has not been.

## Priorities

These are the outcomes Brickwright works toward, most important first:

1. **Every task can be done from the keyboard.** Moving the camera, undoing, copying and the other actions in the view already have keys, and each key can be changed in the Controls menu. Selecting and dragging forms in the view still needs a mouse (see [Known limitations](#known-limitations)).

2. **The panel can be read by a screen reader.** The panel is drawn with egui, which can describe its buttons, sliders and lists to Windows Narrator, VoiceOver and Orca through AccessKit. That connection is not yet turned on.

3. **It runs on the computer you have.** Brickwright draws on the processor where there is no graphics card that can draw, on Windows and on Linux, and the web page runs in a browser with no installation.

4. **Words are plain, and nothing is shown by colour alone.** The words the program shows are kept in one file for each language, so that they can be checked, corrected and translated; the list at the foot of the panel chooses the language.

Brickwright makes no claim of conformance with the Web Content Accessibility Guidelines (WCAG) or any other standard; it has not been evaluated against one. Where the guidelines apply to a desktop editor, such as keyboard access, contrast and text size, they are the goal.

## Contributor expectations

A change that alters what a user sees or does keeps Brickwright at least as accessible as it was. In particular:

- **Every new action has a key,** added as a row of the controls table in [app/src/menus/controls.rs](app/src/menus/controls.rs), so that it can be changed in the Controls menu and the help pages name the key as it is set.

- **Every new control has a short name and a ⓘ to its help page,** with its name in [app/languages/en.json](app/languages/en.json), never written in the code, and what it does on the page in [app/help/](app/help/). Players read short names and skip long text, so the panel and the menus show no descriptions and nothing on hover.

- **Nothing is told apart by colour alone.** Pair a colour with a shape, a position or a word.

- **Words stay readable:** no smaller than the panel's small text, and light on the panel's dark background.

- **Nothing flashes fast or brightly.** Something that moves, such as a hologram's bands, moves smoothly and slowly, stops while the window is not in use, and will stop when motion is paused (see [Known limitations](#known-limitations)). Nothing may flash more than three times a second, the limit the Web Content Accessibility Guidelines set for flashing that can cause seizures ([WCAG 2.2, 2.3.1](https://www.w3.org/TR/WCAG22/#three-flashes-or-below-threshold)). The one thing that flashes is a section of the help opened from a heading: it is lit once, over half a second, by a grey that changes the brightness of the help's black by about 3%, under the 10% that the guidelines count as a flash at all. Tests check both.

- **The help pages and docs say how to do the new task,** including the keys.

A pull request that changes what is shown includes a picture from before and one from after, and says how the change was used from the keyboard. No automated accessibility check runs in the workflows yet.

## Reporting accessibility issues

If something in Brickwright stops you from doing a task, or makes it much harder, please tell us. You don't need to say anything about yourself or any disability.

Open an issue on GitHub and choose **Accessibility problem**, or open any issue and give it the label `accessibility`. These help, but aren't required:

- What you were trying to do, such as "move a form" or "change its colour".

- What happened, and what you expected.

- Your system (Windows, macOS or Linux) and its version, or your browser for the web page.

- Any assistive technology you use, such as a screen reader, magnifier, or switch or voice control.

- A screenshot or recording, if that is easy for you.

If you can't use GitHub's issues, or the problem is not one to share publicly, report it privately from the repository's Security tab, with **Report a vulnerability**, and say that it is about accessibility.

### Severity

The maintainer decides the severity when reading the report; you don't need to.

- **Blocking:** a task can't be done at all, such as a control that can't be reached without a mouse.

- **Serious:** a task can be done only with great effort or help from someone else, such as words too faint to read without magnifying the whole screen.

- **Moderate:** a task takes noticeably longer or is confusing, such as a control with no name.

- **Minor:** a small annoyance that doesn't stop the task.

### How we respond

Brickwright is kept by one person, so these are the commitments that can be kept:

- A report is acknowledged within seven days.

- Blocking and serious problems are fixed before other work, and a workaround is posted on the issue where one exists.

- The issue is kept up to date as the work goes on, and the reporter is asked to try the fix before the issue is closed, if they want to.

## Ownership and maintenance

The maintainer, [Gameboard-dev](https://github.com/Gameboard-dev), is responsible for Brickwright's accessibility: for this page, for reading reports, and for checking that changes keep the expectations above. This page is read again before each release and updated where Brickwright has changed. If the project gains more maintainers, one of them is named here as responsible.

## Supported environments

Brickwright is built for these systems. "Built for" means a release is made for it; the notes say what has been tried.

| Environment | What is supported | Notes |
|---|---|---|
| Windows 10 and 11, 64-bit | Drawing on the graphics card (Vulkan, or DirectX 12), or on the processor where there is no card that can draw | Used and tested on Windows 11. |
| macOS 11 and later, Apple silicon and Intel | Drawing on the graphics card with Metal | Its tests run on GitHub's macOS machines; it has not yet been tried by a person on a Mac. macOS has no way to draw on the processor, so a Mac must support Metal, as every Mac that runs macOS 11 does. |
| Linux, 64-bit | Drawing on the graphics card (Vulkan, or OpenGL), or on the processor with Mesa's software renderer | Tested on Ubuntu in WSL, on the processor and on the graphics card. |
| Web page, at [gameboard-dev.github.io/BrickWright](https://gameboard-dev.github.io/BrickWright/) | Current Chrome and Edge, and other browsers with WebGPU | The web page saves worlds and prefabs through the browser's own save dialog or downloads, but opens no files and can't put a prefab on the clipboard. A browser without WebGPU shows a message saying so. |

Drawing on the processor is slower, and edges are jagged to keep it quick, but everything works. The Graphics menu turns off what costs most there.

**Input:** keyboard and mouse. A trackpad works as a mouse. Brickwright can also be driven in words, through an AI model such as Claude, which adds and changes forms when asked ([docs/mcp.md](docs/mcp.md)); for someone who finds the mouse hard, this is another way to build.

**Assistive technology:** none has been tested yet. Screen readers can't read the panel (see below).

## Known limitations

- **A screen reader can't read the panel.** Its buttons, sliders and lists are not described to Narrator, VoiceOver or Orca, because egui's AccessKit connection is turned off; [Making the panel readable](#making-the-panel-readable) says what turning it on would take. The help pages are Markdown files in [app/help/](app/help/) and can be read on GitHub with a screen reader. The view of the build is a 3D picture with no description.

- **Selecting and dragging forms needs a mouse.** Forms are picked, moved and resized by clicking and dragging in the view. The panel's sliders and fields change a form's settings, and the MCP server above can build in words, but there is no way yet to select or move a form from the keyboard alone.

- **Moving between the panel's controls with Tab has not been checked.**

- **The size of the words can't be changed** from a menu. egui answers to Ctrl and + or −, which may enlarge the panel; this has not been checked. The system's own magnifier works.

- **The colours of the panel have not been measured for contrast.** The words are light grey on a dark background.

- **Some things in the view may be told apart by colour.** This has not been checked yet for the handles that move and turn forms.

- **English only, so far.** The editor can show any language it has, and every word it shows can be translated ([CONTRIBUTING.md](CONTRIBUTING.md#translations)), but no translation exists yet. What the build jobs print, the docs, the launch arguments and the console's commands stay in English, as CONTRIBUTING.md says.

- **A hologram's moving bands may not be safe for people with photosensitive epilepsy.** A form made of the Hologram material shows light and dark bands that move along it continuously while it is in view. They have not been checked against the guidance on flashing and patterns that can cause seizures, so they may be a risk. There is no setting yet to pause them. Until there is, the bands stand still while you use another window, and the risk can be avoided by not choosing Hologram, or by changing a hologram form to another material while you work on it. A setting to pause all motion, following the system's own preference to reduce motion where there is one, is planned.

## Making the panel readable

This part is for contributors. It records what it would take to let screen readers read the panel, so that the work can be picked up later, on a branch of its own, and judged before it is merged.

**What it is.** egui, which draws the panel, can describe every button, slider, list and text field it draws to [AccessKit](https://accesskit.dev/), a library that passes such descriptions to each system's own accessibility interface: UI Automation on Windows, which Narrator and NVDA read; NSAccessibility on macOS, which VoiceOver reads; and AT-SPI on Linux, which Orca reads. Brickwright builds egui's window layer, `egui-winit`, with its default features off, and AccessKit is not among them, so nothing is passed on.

**What turning it on takes:**

1. The `accesskit` feature of `egui-winit` in [app/Cargo.toml](app/Cargo.toml), for the desktop builds only. A web page is read by the browser's own accessibility, and egui's web support is separate.

2. Starting AccessKit for the window before the window is first shown, with `egui_winit::State::init_accesskit` in [app/src/run/window.rs](app/src/run/window.rs). The window is already kept hidden until its first frame is drawn, so the order is right.

3. Passing AccessKit's events through the window's event loop: a new kind of `Wake` event, whose action requests, such as "press this button" from a screen reader, go to egui with `on_accesskit_action_request`.

4. Checking that every control the panel draws by hand has a name a screen reader can say, and giving the 3D view a short description, such as how many forms there are and which is selected.

5. Testing with Narrator or NVDA on Windows, VoiceOver on macOS and Orca on Linux: every control reached, named and usable.

**What it costs**, measured on Windows with steps 1 to 3 done:

| | Without | With |
|---|---|---|
| The Windows program (release build) | 23.8 MB | 24.3 MB, 2% larger |
| Crates built, counting every system | 408 | 489 |

Most of the extra crates are for Linux. There AccessKit reaches Orca through D-Bus, with the `zbus` library, which brings a runtime for asynchronous code and about ten crates of procedural macros. Brickwright's rules ask for the maintainer's agreement before procedural macros are added, so Linux is the decision to make. AccessKit could be turned on for Windows and macOS first, where it uses each system's own interface and adds little, and for Linux once `zbus` is accepted.

## Feedback and improvements

To suggest an improvement to this page, or to how Brickwright handles accessibility, open an issue with the label `accessibility`, or a pull request that changes this page. A barrier that stops you now is best reported as above, so that it is tracked and fixed first.
