# Using Brickwright

```sh
brickwright [arguments]
```

Run with no arguments, Brickwright opens its window on one cube. `brickwright --help` prints this page.

All sizes and places are in microbricks.

## Launch arguments

| Argument | What it does |
|---|---|
| `--scene <what>` | What to start with. See the table below. Without it, the editor starts on a cube 17 microbricks each way. |
| `--size <w>x<h>` | The size of the window, or of hidden pictures, in pixels. Default 1600x900. |
| `--view <turn>,<tilt>,<distance>` | Where the camera starts: degrees round the scene, degrees above the ground, and the distance, where 1 just fits the scene in. Default 35,30,1. |
| `--copy` | Puts the scene on the clipboard as a prefab, to paste in Brickadia with Ctrl+V. In the window, Ctrl+C does the same for what is selected. |
| `--save-world <name>` | Saves the scene as a Brickadia world of that name. The editor's ground is the game's ground. The panel's Save as World button does the same. |
| `--replace` | With `--save-world`: writes over a world of that name. |
| `--claude` | Starts the MCP server, so that an AI model such as Claude can drive the editor: add and change forms, look at pictures of it, and close it. It listens on this computer only, at `http://127.0.0.1:<port>/mcp`, and every request must carry the secret the editor keeps in the system's store for secrets (see [mcp.md](mcp.md)). Without `--claude` there is no server. |
| `--no-secret` | With `--claude`: starts the MCP server open, with no secret, for a computer only you use. The log warns about it each time. See [mcp.md](mcp.md) for what that lets in. |
| `--mcp-headers` | Prints the header an AI model's client sends to the MCP server, `{"Authorization": "Bearer <secret>"}`, and stops: for Claude Code's `headersHelper`. Makes the secret the first time. |
| `--port <n>` | The port `--claude` listens on. Default 7878. 0 takes any free port, and the port taken is printed. |
| `--hidden` | Opens no window. Needs `--screenshot`, `--copy`, `--save-world` or `--claude` (or `--bench` in a build for development). |
| `--screenshot <file>` | With `--hidden`: draws one frame and writes it as a PNG. |
| `--panel` | With `--screenshot`: shows the panel over the scene, as the window does. Without it the picture is the scene alone. |
| `--help`, `-h` | Prints this page. |

## Scenes

A cube, a circle, a torus, an arch, a spline, a Bézier path, a pyramid, a cone, a sphere or a revolve is a form to edit. A form is written as its name, then its settings in the order of its form's table (see [editor.md](editor.md)): numbers joined by `x`, and a word such as `pointed` or `tube` set off by colons. A form named alone, or with settings left off the end, starts as the panel's Add list starts it, which for some forms differs from the table. A path to a raw brick file shows its bricks beside the forms, for measuring and testing.

| `--scene` | What it is |
|---|---|
| `cube` | A cube 7 microbricks each way, as the Add list starts one. |
| `cube:17x4x9` | A cube of that size along x, y and z. |
| `circle` | A ring of radius 17, 5 thick and 4 deep, lying flat. |
| `circle:24x4x4` | A ring of that radius, thickness and depth. |
| `circle:24x4x4x14x0` | The same stretched 14 further along x, and 0 along y: an oval. |
| `circle:24x12x12x0x0:tube` | A torus: the last word is the cross-section of the band, `none`, `tube` (a round tube) or `bands` (stepped bands). |
| `torus` | A torus of radius 10 whose tube is 5 across. |
| `torus:24x8x8x14x0` | A torus of that radius, thickness and depth, stretched 14 further along x. |
| `arch` | A round arch 40 wide and 30 high: a half circle on legs 10 long. |
| `arch:pointed:40x40x0x4x6` | An arch of that kind, span, rise, length of legs, thickness and depth. The kinds are `curved` and `pointed`. |
| `arch:curved:40x20x10x4x6:1` | A half circle on legs 10 long, filled (`1`) or open (`0`). |
| `arch:curved:40x30x0x4x6x0x80` | A curved arch with full shoulders: the last number is its fullness, from 0 (a parabola) through 50 (the round arch) to 100 (upright sides under a flatter head). The 0 before it is for not filled. |
| `arch:curved:40x30x0x10x12x0x50:bands` | The same arch with a thicker band in stepped bands: the last word is the cross-section, `none`, `tube` or `bands`. |
| `spline` | A band 8 thick and 1 deep, as a footpath is, along a curve drawn towards six control points, round two bends. |
| `spline:4x4x1x1:none:3x-20x0x50x0x20x90x20x0x50` | Thickness, depth, closed (`1`) or open, filled or not, the cross-section (`none`, `tube` or `bands`), the number of points, then each point's x, y and pull (0 to 100, 50 for an even pull): here a filled loop by three points, the second pulling the curve close. |
| `bezier` | A Bézier path 8 thick, through four anchors, round two bends. |
| `bezier:6x2x0x0:none:2x-20x0x0x0x0x20x20x0x0x20x0x0` | Thickness, depth, closed or open, filled or not, the cross-section, the number of anchors, then for each anchor its x and y, where the handle the curve arrives by is from it (x, y), and where the handle it leaves by is. |
| `pyramid` | A hollow pyramid 24 by 24 at its base and 20 high. |
| `pyramid:square:25x17x12x0` | A solid pyramid of that base and height. The first setting is its kind, `square` or `triangle`. |
| `pyramid:square:24x24x16x1` | A pyramid 24 by 24 and 16 high, hollow: the last number is 1 for hollow and 0 for solid. |
| `cone` | A cone 26 across and 26 high. |
| `cone:48x48x32x1` | A cone 48 across and 32 high, hollow: the last number is 1 for hollow and 0 for solid. |
| `pyramid:triangle:48x42x30` | A hollow pyramid on a triangle with sides of 48, 30 high. The middle number is set from the first. It is hollow because the Add list starts a pyramid hollow; `x0` on the end makes it solid. |
| `sphere` | A sphere 16 across: a radius of 8. |
| `sphere:48x32x24` | A sphere of those sizes along x and y and that height. |
| `sphere:120x120x120x1x6` | A hollow sphere with a wall 6 thick: the last two numbers are 1 for hollow and the wall's thickness. |
| `sphere:64x64x64x0x4x0x65536x0x65536x0x32768` | A dome: after hollow and thickness come the cuts, each a block as six numbers: where it begins and ends along x, then y, then z, in 65536ths of the form's size. This block is the whole ball along x and y and its lower half along z, which is cut away and leaves the upper half, a dome. Every form ends with eight such blocks, and all zeros is no block. In the editor the Box Cut tool makes them. |
| `revolve` | A vase that is a wall 8 thick, with a belly, a neck and a lip. |
| `revolve:30x0x21x12x14x22x0x44` | A revolve through four control points in turn, each a distance from the axis and then a height. Here a bell. |
| `revolve:0x30x16x4x30x7x36x12` | A hat: a crown on the axis, a brim that dips to 4 high and turns up to 12 at its rim. |
| `revolve:8x2x22x32x13x48x21x60x0` | A solid vase, with a belly, a neck and a lip: the 0 after the points is for not hollow. With `1` and a number after it, a wall of that thickness. |
| `<path>` | A raw brick file (`.bwraw`). |

## For development

Some of Brickwright is there only for developing it: measuring frame times, scenes for testing the renderer, pictures of what the window shows on request, and the `/set_preview` console command, which writes the forms' starting settings and pictures into the source folder (`app/assets/previews.json`). A release build leaves all of it out, and refuses its arguments with a note saying so. It is built with the `dev` feature:

```sh
cargo run --release --features dev -- [arguments]
```

That builds the editor with the development parts in and runs it with the arguments after `--`, from the source folder. `cargo build --release --features dev` builds it without running it, to `target/release/brickwright` (or the folder `CARGO_TARGET_DIR` names). The tests of the development parts run with `cargo test --release --features dev`. To run every test with overflow checks and debug assertions on, at release speed:

```sh
cargo test --profile checked --workspace --features dev
```

What a build for development takes as well:

| Argument | What it does |
|---|---|
| `--bricks <n>` | About how many bricks the `synthetic` scene has. Default 1600000. |
| `--show <what>` | With `--screenshot`: draws what the window shows only on request over the selected form. Any of `rulers`, `arrows` (as with the arrows key held), `rings` (as with the key called Turn in the Controls menu held), `controls` (the Controls menu), `console` (the line commands are typed on), `grid` (the grid on the ground), `grids` (as after `/debug grids`, with the middle of the picture pointed at), `slice` (the Box Cut tool, with the middle of the picture pointed at: its X plane is shown there), `slice-choose` (the same, clicked there once to keep the plane, so that the part under the pointer is shown darkened), `flip` (the X, Y and Z buttons that holding F shows, in the middle of the view) `graphics` (the Graphics menu; needs `--panel`) and `help` (the help window, at the page on grids), with commas between. The Controls menu and the console need `--panel`. |
| `--bench <frames>` | With `--hidden`: draws that many frames while turning the camera once round the scene, and prints how long a frame takes. With `--panel`, each frame draws the panel too, as the window does. |
| `--no-vsync` | Draws as fast as the card can, not at the screen's rate. For measuring frame times in the window. |
| `--spin` | Turns the camera steadily, so that frames are drawn without input. For measuring frame times. |
| `--smoke` | A self-test of the window: opens it without showing it, draws 60 frames while turning the camera, prints the frame time and closes. |
| `--software` | Draws on the processor, as a computer with no graphics card does, to check that the editor still works there and says so: with WARP on Windows and Mesa's lavapipe on Linux. Metal has no software renderer, so on macOS it stops with a message. |

| `--scene` | What it is |
|---|---|
| `synthetic` | A generated landscape. |
| `shapes` | Every brick shape in every pose, to compare with the game. |

The console command `/set_preview` is in a build for development alone (see [editor.md](editor.md)).

## Environment variables

| Variable | What it sets |
|---|---|
| `BRICKWRIGHT_MCP_TOKEN` | The MCP server's secret where the system has no store for secrets, as WSL and servers often have not: at least 32 characters with no spaces. Where there is a store, the secret kept there is used and this is not read. See [mcp.md](mcp.md). |
| `BRICKWRIGHT_WORLDS` | The folder worlds are saved in. Without it, worlds go in Brickadia's own folder, `%LOCALAPPDATA%\Brickadia\Saved\Worlds`, which is known only on Windows. On Linux and macOS, Save as World needs this variable. |
| `LOCALAPPDATA` | On Windows, where the program's own folder is made: `%LOCALAPPDATA%\brickwright`. Brickadia's worlds folder is found from it too. |
| `HOME` | On macOS, where the program's own folder is made: `~/Library/Application Support/brickwright`. On Linux, the same where `XDG_DATA_HOME` is not set: `~/.local/share/brickwright`. |
| `XDG_DATA_HOME` | On Linux, where the program's own folder is made: `$XDG_DATA_HOME/brickwright`. |

The program's own folder holds the files it keeps for itself: changed keys, the graphics settings, and the prefab file that Copy writes. The code that finds it is [app/src/places.rs](../app/src/places.rs).

## In the view

The keys below are the usual ones. Every key can be changed in the **Controls** menu, opened by the button at the top of the panel. The menu lists each control with what it does. Click a control's key, then press the key you want in its place. Escape leaves it as it was. If another control already has that key, the two swap keys, so no key ever does two things.

Changed keys are kept in `controls.json` in the program's own folder, and the Graphics menu's choices in `graphics.json` beside it. The web page keeps the usual keys.

Some keys act differently by the panel's **Work on** choice. **Within a grid** works on the forms on a grid, which keep to its whole microbricks and quarter turns. **Whole grids** works on a grid with everything on it, which can stand anywhere at any angle.

| Mouse or key | What it does |
|---|---|
| Click a form | Selects it. A click on nothing selects nothing. |
| Shift + click a form | Adds it to the selection, or lets it go if it was selected. |
| Drag a form | Moves it on its grid, along the ground, by whole microbricks, and selects it. With Shift held as the drag starts, it moves up and down. |
| Hold M | Shows three arrows: red for x, green for y, blue for z. Within a grid they stand on the selected form, along its grid's axes, and a drag of one moves the selected forms along that axis by whole microbricks. For whole grids they stand on the selected grid, along the world's axes, and a drag of one moves the grid, and every form on it, along that axis. |
| Tap R | Within a grid, turns the selected form a quarter turn on its grid, clockwise seen from above. With Shift, the other way. For whole grids, a tap does nothing. |
| Hold R | Within a grid, shows a box round the form with six faces: point at a face and let go, and the form is turned so that its top faces that way. For whole grids, shows the gyroscope on the selected grid, three rings in red, green and blue: drag one to turn the grid, and every form on it, about that axis by any angle. |
| Drag a blue dot | Moves that side of the selected form: a cube's side, a circle's stretch, an arch's span, rise or legs. |
| Shift + drag a blue dot | Resizes the form evenly about its middle, with no stretch: the side opposite moves out as far, the foot as far as the top. A circle's and an arch's thickness stay as they are. Any dot of a pyramid or a cone resizes all of it in proportion, so it keeps its shape. A sphere is first made as large every way as the dot's own size. Shift can be pressed or let go part-way through a drag. |
| Right drag | Turns the camera where it stands. Dragged far enough up or down, it goes right over. |
| Middle drag | Slides the camera sideways and up and down. What was under the pointer stays under it. |
| Wheel | Moves nearer to what the pointer is on, or farther from it. |
| W A S D, Q E | Fly: forward, left, back, right, down, up. Forward is the way the camera looks. |
| Shift, with a fly key | Flies four times as fast. |
| Hold F, then click X, Y or Z, or let go of F over one | Flips the selected forms along that axis of their grid, each about the middle of its box; done again, it flips back. The buttons show where the pointer is as soon as F goes down, and go when F is let go. Letting go over a button flips along it, unless a click already flipped during that hold. As `/flip x` in the console. The Reset Camera button puts the camera back. |
| ` (the key under Escape) | Opens the console at the top left of the view, and closes it. Commands are typed in it: `/flip x`, `/grid 2`, `/help` for the list. |
| Ctrl+Z, Ctrl+Y | Undo and redo. |
| Delete | Removes every selected form. |
| The Multi-select button, then drag or click | A drag draws a rectangle and selects every form whose middle is in it, with those already selected; the tool then goes off. While it is on, a click on a form adds it or lets it go. For whole grids, every form on each grid. Forms or grids selected together are dragged, moved by the arrows, turned by the rings and resized with Shift together. |
| The Box Cut button, then move, click and the wheel | Cuts a part out of the selected form: a click keeps a plane across X, then the part under the pointer is darkened and a click cuts it out. The wheel snaps the plane more finely or more coarsely. A right click passes over a plane or a cut and goes on to Y, then Z. Escape, or a click on another form or the ground, leaves the tool. |
| Ctrl+C | Copies the selected forms, to paste in the editor, and puts them on the clipboard as a prefab to paste in Brickadia. The clipboard is reached on Windows only: elsewhere the prefab file is written, and a notice says where. |
| Ctrl+V | Adds what was copied beside where it was copied from, and selects it. On Windows, if a prefab (`.brz`) or a world (`.brdb`) was copied in Explorer, that file is opened instead. |
