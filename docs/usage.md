# Using Brickwright

This page lists everything Brickwright can be told when it starts, and every mouse action and key in its view. `brickwright --help` prints this page in the terminal.

Run with nothing after its name, Brickwright opens its window on one cube. Words after its name, such as `--scene sphere`, are launch arguments: they choose what it starts with, or have it do one job without a window. All sizes and places are in microbricks, the smallest step of Brickadia's grid.

## Running it from a terminal

The examples on this page start with `brickwright`. Type the program's full path in its place unless the system finds it by that name.

On Windows, the commands name the program by a PowerShell variable, `$brickwright`, set once to wherever you unzipped Brickwright. Right-click `brickwright.exe` in File Explorer, choose **Copy as path**, and paste it over `"<the path you copied>"`, quotes and all:

```powershell
$brickwright = "<the path you copied>"
```

The variable lasts until that PowerShell window is closed. Each command puts `&` and the variable first, which runs the program it names. Add `| Out-String` to see what it prints: Brickwright is a windowed program, and PowerShell doesn't wait for one otherwise.

```powershell
& $brickwright --help | Out-String
```

On macOS, the program is inside the app:

```sh
/Applications/Brickwright.app/Contents/MacOS/brickwright --help
```

On Linux, the `.deb` package puts it where the system finds it by name:

```sh
brickwright --help
```

## Launch arguments

### What to start with

- `--scene <what>`: The form or file to start with, as the Scenes section below writes it. Without it, the editor starts on a cube 17 microbricks each way.

- `--view <turn>,<tilt>,<distance>`: Where the camera starts. The turn is in degrees round the scene, the tilt in degrees above the ground, and a distance of 1 just fits the scene in. The default is `35,30,1`.

- `--size <width>x<height>`: The window's size in pixels, or the picture's in hidden mode. The default is `1600x900`.

### The window

- `--no-rest`: Keeps the window from resting in the background (see [Resting in the background](#resting-in-the-background)). The console's `/rest on` and `/rest off` switch it while the editor is open.

### Sending a build to Brickadia

- `--copy`: Puts the scene on the clipboard as a prefab, to paste in Brickadia with Ctrl+V. In the window, Ctrl+C does the same for the selected forms. The clipboard is reached on Windows only; elsewhere the prefab file is written and its path printed (see [export.md](export.md)).

- `--save-world <name>`: Saves the scene as a Brickadia world of that name. The panel's Save as World button does the same.

- `--replace`: With `--save-world`, lets the save write over a world of the same name. Without it, a name that is taken is refused.

### Working with no window

- `--hidden`: Opens no window. It needs a job: `--screenshot`, `--copy`, `--save-world` or `--claude`.

- `--screenshot <file>`: With `--hidden`, draws one frame and writes it as a PNG file.

- `--panel`: With `--screenshot`, draws the panel over the scene, as the window shows it. Without it, the picture is the scene alone.

### Letting Claude drive the editor

These are explained in [mcp.md](mcp.md).

- `--claude`: Starts the MCP server, so that an AI model such as Claude can drive the editor. The server listens on this computer only, at `http://127.0.0.1:<port>/mcp`, and refuses any request without the secret that the editor keeps in the system's store for secrets. Without `--claude` there is no server.

- `--port <n>`: The port `--claude` listens on. The default is 7878. `0` takes any free port, and the port taken is printed.

- `--no-secret`: With `--claude`, starts the server with no secret, for a computer only you use. It warns about this each time.

- `--mcp-headers`: Prints the header Claude Code sends to the server, `{"Authorization":"Bearer <secret>"}`, and stops. Claude Code runs it to get the secret. It makes the secret the first time.

### Help

- `--help`, `-h`: Prints this page.

### Examples

A picture of a sphere, with no window:

```sh
brickwright --hidden --scene sphere:48x48x48 --screenshot sphere.png
```

A ring put on the clipboard, ready to paste in the game:

```sh
brickwright --hidden --scene circle:30x5x6 --copy
```

A world named My hall, written over one of that name if there is one:

```sh
brickwright --hidden --scene cube:40x30x12 --save-world "My hall" --replace
```

## Scenes

`--scene` takes a form's name, then its settings in the order of its form's table (see [editor.md](editor.md)). Numbers in a row are joined by `x`, and a word, such as `pointed` or `tube`, is set off by colons. A form named alone, or with settings left off the end, starts as the panel's Add list starts it. A wrong value is refused with a message that writes out the form's settings in order.

A cube:

- `cube`: A cube 7 microbricks each way, as the Add list starts one.

- `cube:17x4x9`: A cube 17 along x, 4 along y and 9 high.

A circle, an ellipse and a torus. A circle's settings are its radius, its band's thickness and depth, how much further it stretches along x and along y, and its cross-section: `none`, `tube` (a round tube) or `bands` (stepped bands).

- `circle`: A ring of radius 17, 5 thick and 4 deep, lying flat.

- `circle:24x4x4`: A ring of radius 24, 4 thick and 4 deep.

- `circle:24x4x4x14x0`: The same ring stretched 14 further along x, which makes an oval.

- `circle:24x12x12x0x0:tube`: A torus, a ring whose band is a round tube.

- `torus`: A torus of radius 10 whose tube is 5 across.

- `torus:24x8x8x14x0`: A torus of radius 24, 8 thick and 8 deep, stretched 14 further along x.

An arch. Its settings are its kind (`curved` or `pointed`), span, rise, length of legs, thickness, depth, filled (`1`) or open (`0`), and for a curved arch its fullness, then its cross-section.

- `arch`: A round arch 40 wide and 30 high.

- `arch:pointed:40x40x0x4x6`: A pointed arch 40 wide and 40 high, 4 thick and 6 deep.

- `arch:curved:40x20x10x4x6:1`: A half circle on legs 10 long, filled.

- `arch:curved:40x30x0x4x6x0x80`: A curved arch with full shoulders. Fullness runs from 0, a parabola, through 50, the round arch, to 100, upright sides under a flatter head.

- `arch:curved:40x30x0x10x12x0x50:bands`: A round arch whose thicker band is built in stepped bands.

A spline and a Bézier path, which are bands along a curve:

- `spline`: A band 8 thick and 1 deep, like a footpath, along a curve drawn towards six control points.

- `spline:4x4x1x1:none:3x-20x0x50x0x20x90x20x0x50`: Thickness 4, depth 4, closed (`1`), filled (`1`), no cross-section, then 3 points, each written as its x, its y and its pull (0 to 100, where 50 is an even pull). This is a filled loop, the second point pulling the curve close.

- `bezier`: A Bézier path 8 thick, through four anchors, round two bends.

- `bezier:6x2x0x0:none:2x-20x0x0x0x0x20x20x0x0x20x0x0`: Thickness 6, depth 2, open, not filled, no cross-section, then 2 anchors. Each anchor is written as its x and y, then where the handle the curve arrives by is from it (x, y), then where the handle it leaves by is (x, y).

A pyramid and a cone. The last number is 1 for hollow and 0 for solid.

- `pyramid`: A hollow pyramid 24 by 24 at its base and 20 high.

- `pyramid:square:25x17x12x0`: A solid pyramid on a base 25 by 17, 12 high. Its kind is `square` or `triangle`.

- `pyramid:square:24x24x16x1`: A hollow pyramid 24 by 24 and 16 high.

- `pyramid:triangle:48x42x30`: A hollow pyramid on a triangle with sides of 48, 30 high. The middle number is set from the first. It is hollow because the Add list starts a pyramid hollow; `x0` on the end makes it solid.

- `cone`: A cone 26 across and 26 high.

- `cone:48x48x32x1`: A hollow cone 48 across and 32 high.

A sphere. Its settings are its sizes along x and y and its height, hollow (`1`) or not, the wall's thickness, and then its cuts.

- `sphere`: A sphere 16 across.

- `sphere:48x32x24`: An ellipsoid 48 by 32 and 24 high.

- `sphere:120x120x120x1x6`: A hollow sphere with a wall 6 thick.

- `sphere:64x64x64x0x4x0x65536x0x65536x0x32768`: A dome. After hollow and thickness come the cuts, which the editor's Box Cut tool makes. Each cut is a block of six numbers: where it begins and ends along x, then y, then z, in 65536ths of the form's size. This block takes in the whole ball along x and y and its lower half along z, so the lower half is cut away and the upper half is left. Every form can have eight cuts, and a block of zeros is no cut.

A revolve, which is an outline turned round an upright axis. Its settings are four control points, each a distance from the axis and then a height, then hollow (`1`) or solid (`0`), and for a hollow one the wall's thickness.

- `revolve`: A vase, a wall 8 thick, with a belly, a neck and a lip.

- `revolve:30x0x21x12x14x22x0x44`: A bell.

- `revolve:0x30x16x4x30x7x36x12`: A hat, with its crown on the axis and a brim that dips to 4 high and turns up to 12 at its rim.

- `revolve:8x2x22x32x13x48x21x60x0`: A solid vase.

A file:

- `<path>`: A raw brick file (`.bwraw`), whose bricks are shown beside the forms, for measuring and testing (see [building.md](building.md)).

## Resting in the background

While you work in another program, such as the game, the editor rests, so that the other program has the graphics card's memory. Resting is on unless the editor was started with `--no-rest`, and the console's `/rest` says whether it is on; `/rest off` and `/rest on` switch it until the editor closes. Hidden mode never rests. The code is [app/src/run/rest.rs](../app/src/run/rest.rs).

What the editor lets go of depends on how its window is seen:

- **In use:** nothing.

- **Shown, with another window in use:** a second after its last frame, the pictures each frame is drawn into and the shadow map. In a window 1600 by 900 with 8 samples a pixel that is about 160 MB. The system keeps showing the last frame. A frame is still drawn when something happens to the window, such as the pointer passing over it, and it makes them again first. Nothing moves on its own meanwhile: a hologram's bands stand still until the window is in use again, since drawing them would make those pictures again 60 times a second.

- **Minimised:** nothing is drawn, and the same is let go at once. After a minute minimised, the bricks on the graphics card go too. The surface the window is drawn on is kept, so that the system shows the last picture as the window comes back, until the first new frame replaces it.

What a window 1600 by 900 with the panel holds on the graphics card, measured with Windows' counter `\GPU Process Memory(*)\Dedicated Usage` in hidden mode with `--rest-test` on an RTX 4060 Ti (8 samples a pixel, shadows on), and how long the first frame after each rest takes:

| Scene | In use | Another window in use | Minimised a minute | First frame after the other window | First frame after a minute minimised |
|---|---|---|---|---|---|
| A cube | 258 MB | 100 MB | 100 MB | 9 to 33 ms | 33 to 39 ms |
| A sphere 124 across (about a million microbricks, 2,413 bricks) | 258 MB | 100 MB | 100 MB | 38 ms | 36 ms |
| A landscape of a million bricks | 352 MB | 224 MB | 208 MB | 62 ms | 198 ms |

A frame in use takes 1 to 2 ms. The memory left at rest was not broken down further; it holds at least the panel's pictures and the picture hidden mode draws into. Giving the bricks back is what makes the last case slow, and they free only 16 MB, which is why they are kept for the first minute.

## Environment variables

An environment variable is a setting that the system hands to every program started from where it is set. Brickwright reads these:

- `BRICKWRIGHT_WORLDS`: The folder Save as World writes worlds to. Without it, worlds go in Brickadia's own folder, `%LOCALAPPDATA%\Brickadia\Saved\Worlds`, which Brickwright knows on Windows only. On macOS and Linux, Save as World needs this variable.

- `BRICKWRIGHT_MCP_TOKEN`: The MCP server's secret, where the system has no store for secrets, as in WSL and on servers. It must be at least 32 characters with no spaces. Where there is a store, the secret kept there is used and this variable is not read. See [mcp.md](mcp.md).

- `LOCALAPPDATA`: On Windows, the folder Brickwright's own folder is made in, `%LOCALAPPDATA%\brickwright`. Brickadia's worlds folder is found from it too. Windows sets it.

- `HOME`: On macOS, where Brickwright's own folder is made, `~/Library/Application Support/brickwright`. On Linux, the same where `XDG_DATA_HOME` is not set, `~/.local/share/brickwright`. The system sets it.

- `XDG_DATA_HOME`: On Linux, if set, where Brickwright's own folder is made, `$XDG_DATA_HOME/brickwright`.

Brickwright's own folder holds the files it keeps for itself: changed keys (`controls.json`), the Graphics menu's choices (`graphics.json`), the language chosen at the foot of the panel (`language.json`), and the prefab file that Copy writes. The web page keeps the first three in the browser's storage for its site, each under its name after `brickwright/`. The code that finds it is [app/src/places.rs](../app/src/places.rs).

To set a variable for one run, on Windows in PowerShell:

```powershell
$env:BRICKWRIGHT_WORLDS = "$HOME\Brickadia worlds"
& $brickwright
```

On macOS and Linux:

```sh
BRICKWRIGHT_WORLDS="$HOME/Brickadia worlds" brickwright
```

To keep it set on Windows, for every program started from then on ([Microsoft's page on environment variables](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_environment_variables)):

```powershell
[Environment]::SetEnvironmentVariable("BRICKWRIGHT_WORLDS", "$HOME\Brickadia worlds", "User")
```

On macOS and Linux, add an `export` line to the file your shell reads when it starts, `~/.zshrc` for zsh (macOS's usual shell) or `~/.bashrc` for bash, and start Brickwright from a terminal:

```sh
echo 'export BRICKWRIGHT_WORLDS="$HOME/Brickadia worlds"' >> ~/.zshrc
```

## Mouse and keys

These are the usual keys. Every key can be changed in the Controls menu, opened by the button at the top of the panel: click a control's key there, then press the key you want in its place. Escape leaves it as it was. If another control has that key already, the two swap keys, so no key ever does two things. Changed keys are kept in `controls.json` in Brickwright's own folder. The web page keeps them in the browser's storage for its site, under `brickwright/controls.json`, read and checked as the file is.

Some keys act differently by the panel's Work on choice. Within a grid, they act on single forms, which keep to their grid's whole microbricks and quarter turns. Whole grids, they act on a grid with everything on it, which can stand anywhere at any angle. [editor.md](editor.md) explains grids.

Selecting:

- Click a form: Selects it. A click on nothing selects nothing.

- Shift and click a form: Adds it to the selection, or takes it out if it was in.

- The Multi-select button, then drag: Selects every form whose middle is in the rectangle drawn. While the tool is on, a click on a form adds it or takes it out.

- Delete: Removes every selected form.

Moving, turning and resizing:

- Drag a form: Moves it along the ground, by whole microbricks. Hold Shift as the drag starts to move it up and down.

- Hold M: Shows three arrows, red for x, green for y and blue for z. Drag one to move along that axis.

- Tap R: Within a grid, turns the selected form a quarter turn, clockwise seen from above. With Shift, the other way.

- Hold R: Within a grid, shows a box round the form; point at a face and let go, and the form's top faces that way. For whole grids, shows three rings; drag one to turn the grid about that axis by any angle.

- Drag a blue dot: Moves that side of the selected form, which resizes it.

- Shift and drag a blue dot: Resizes the form evenly about its middle, so the opposite side moves out as far. A pyramid, a cone and a round tube keep their shape, and a sphere is first made round. Shift can be pressed or let go part-way through a drag.

- Hold F, then click X, Y or Z, or let go of F over one: Flips the selected forms along that axis of their grid.

- The Box Cut button: Cuts a part out of the selected form (see [editor.md](editor.md)).

The camera:

- Right drag: Turns the camera where it stands.

- Middle drag: Slides the camera sideways and up and down.

- Wheel: Moves nearer to what the pointer is on, or farther from it.

- W, A, S, D: Fly forward, left, back and right. Forward is the way the camera looks.

- Space, Q: Fly up and down.

- Shift with a fly key: Flies four times as fast.

- The Reset Camera button: Puts the camera back where it takes in the selected form.

Editing:

- Ctrl+A: Selects every form.

- Ctrl+Z, Ctrl+Y: Undo and redo.

- Ctrl+C: Copies the selected forms, to paste in the editor, and puts them on the clipboard as a prefab to paste in Brickadia. The clipboard is reached on Windows only; elsewhere the prefab file is written, and a notice says where.

- Ctrl+V: Adds a copy of what was copied beside where it was, and selects it. On Windows, if a prefab (`.brz`) or a world (`.brdb`) was copied in File Explorer, that file is opened instead.

- `` ` `` (the key under Escape): Opens and closes the console, where commands such as `/flip x` and `/grid 2` are typed. `/help` lists them.

## For development

Some of Brickwright exists only for developing it: measuring frame times, scenes for testing the renderer, pictures of what the window shows only on request, and the console command `/set_preview`, which writes the forms' starting settings and pictures into the source folder. A release build leaves all of it out, and refuses its arguments with a message saying so. It is built with the `dev` feature, from the source folder:

```sh
cargo run --release --features dev -- [arguments]
```

That builds Brickwright with the development parts in, and runs it with the arguments after `--`. [building.md](building.md) says more.

A build for development also takes:

- `--bricks <n>`: About how many bricks the `synthetic` scene has. The default is 1600000.

- `--show <what>`: With `--screenshot`, also draws what the window shows only on request, over the selected form. Give any of these, with commas between:

  - `rulers`: The rulers.

  - `arrows`: The arrows, as with M held.

  - `rings`: As with R held.

  - `controls`: The Controls menu (needs `--panel`).

  - `console`: The console (needs `--panel`).

  - `graphics`: The Graphics menu (needs `--panel`).

  - `help`: The help window, at the page on grids.

  - `grid`: The grid on the ground.

  - `grids`: As after `/debug grids`, with the middle of the picture pointed at.

  - `slice`: The Box Cut tool, with the middle of the picture pointed at, which shows its X plane there.

  - `slice-choose`: The same, clicked there once to keep the plane, so that the part under the pointer is darkened.

  - `flip`: The X, Y and Z buttons that holding F shows, in the middle of the view.

- `--bench <frames>`: With `--hidden`, draws that many frames while the camera turns once round the scene, and prints how long a frame takes. With `--panel`, each frame draws the panel too.

- `--rest-test`: With `--hidden`, measures resting in the background with no window. It draws the scene as the window does (with the panel if `--panel` is given), then holds each state for five seconds: in use, with another window in use, and minimised for a minute. It prints the process's number as each state begins, so that its graphics memory can be read meanwhile, and how long the first frame after each rest takes.

- `--no-vsync`: Draws frames as fast as the graphics card can, not at the screen's rate, for measuring frame times in the window. While a hologram is in view, frames are then drawn on a timer at the screen's rate.

- `--spin`: Turns the camera steadily, so that frames are drawn with no input, for measuring frame times.

- `--smoke`: A self-test of the window. It opens the window without showing it, draws 60 frames while the camera turns, prints the frame time and closes.

- `--software`: Draws on the processor, as a computer with no graphics card does, to check that the editor still works there: with WARP on Windows and Mesa's lavapipe on Linux. macOS has no software renderer for Metal, so there it stops with a message.

- `--material <number>:<intensity>[:<rrggbb>]`: Makes the scene of one material, and of one colour if one is given: the form given with `--scene`, or every brick of the `synthetic` or `shapes` scene or of a raw brick file. The material is given by its number in the game's list (0 is Plastic, 1 Glass, 2 Translucent Plastic, 3 Glow, 4 Metallic, 5 Hologram), at an intensity from 0 to 10 as its slider has it. For example, `--scene synthetic --material 4:0` is a landscape of mirror metal, to measure a material's frame time over a large scene.

- `--time <seconds>`: The time a picture drawn with `--hidden` is drawn at, which places what moves: a hologram's bands. The default is 0, so that a picture is the same each time it is drawn. The window's own time runs on from when it opened.

- `--graphics <key>=<value>,...`: Draws with these Graphics menu settings in place of what is best for the card, for pictures and frame times with a setting on or off. Each key is a row of `graphics.json`: `anti_aliasing` (Anti-Aliasing, the samples a pixel: 1, 2, 4 or 8), `resolution` (Render Resolution, a percentage from 25 to 100), `shadows` (`none`, `hard` or `soft`), and `ambient_occlusion`, `shiny_plastic` and `vsync` (Vertical Sync), each `on` or `off`. What the card cannot draw is held to what it can, as the menu holds it, and a resolution to the nearest step of 5. For example, `--graphics shadows=hard,ambient_occlusion=off,resolution=50`.

And more scenes:

- `synthetic`: A generated landscape.

- `shapes`: Every brick shape in every pose, to compare with the game.

- `glass:<which>`: Bricks seen through, to check how glass is drawn. `<which>` is one of:

  - `panes`: A red, a green and a blue cube, each behind a pane of Glass at Transparency 0, 5 and 10, with panes of Translucent Plastic at the same three over their tops.

  - `cross`: Two panes of Glass crossing, tinted red and blue, with a yellow cube in each corner they make.

  - `sphere`: A sphere of green Glass with an orange cube inside.

  - `mixed`: A plastic wall with a window of Glass, a red cube behind it, and a cube of orange Translucent Plastic in front.

  - `landscape`: The `synthetic` landscape with its top layer of Glass, to time a frame full of glass. `--bricks` sets its size.

  - `white`: A sphere of white Glass 40 across, floating 30 microbricks over the ground, to compare with a picture from the game. Seen from a little below, for example with `--view 20,-12,0.75`, the sky is behind it.

  - `frosted`: The same sphere of Translucent Plastic.

  - `cone`: A cone of blue Glass, 40 across and 40 high.

  - `torus`: A torus of blue Glass.

  - `pair`: Two blocks of Glass side by side, one red and one blue. Each keeps its side where they touch, since they are different glass.

  - `layers`: A block of Hologram behind a pane of red Glass, and beside it a block of blue Glass behind a pane of Hologram, to check that the nearer of bricks seen through shows the more.

  - `materials`: A white block of each of the six materials in a row, on a floor of Metallic, behind a pane of Glass.

  - `notch`: A cube of pale blue Glass 48 across with a quarter of it cut away from top to bottom, as Box Cut leaves it. Its faces that look towards the eye overlap one another.

  - `stack`: Four panes of Translucent Plastic at Transparency 3, red, green, blue and yellow, one behind another and each a little aside, 64 microbricks apart.

  - `stack-tight`: The same four panes 6 microbricks apart.
