# Using Brickwright

```sh
brickwright [arguments]
```

Run with no arguments, Brickwright opens its window on one cube. `brickwright --help` prints this page.

All sizes and places are in microbricks.

## Launch arguments

| Argument | What it does |
|---|---|
| `--scene <what>` | What to start with. See the table below. Default `cube`. |
| `--bricks <n>` | About how many bricks the `synthetic` scene has. Default 1600000. |
| `--size <w>x<h>` | The size of the window, or of hidden pictures, in pixels. Default 1600x900. |
| `--view <turn>,<tilt>,<distance>` | Where the camera starts: degrees round the scene, degrees above the ground, and the distance, where 1 just fits the scene in. Default 35,30,1. |
| `--copy` | Puts the scene on the clipboard as a prefab, to paste in Brickadia with Ctrl+V. The panel's Copy button does the same. |
| `--save-world <name>` | Saves the scene as a Brickadia world of that name, its lowest brick on the game's ground. The panel's Save as World button does the same. |
| `--replace` | With `--save-world`: writes over a world of that name. |
| `--claude` | Starts the MCP server, so that an AI model such as Claude can drive the editor: add and change forms, look at pictures of it, and close it. It listens on this computer only, at `http://127.0.0.1:<port>/mcp`. |
| `--port <n>` | The port `--claude` listens on. Default 7878. 0 takes any free port, and the port taken is printed. |
| `--hidden` | Opens no window. Needs `--screenshot`, `--bench`, `--copy`, `--save-world` or `--claude`. |
| `--screenshot <file>` | With `--hidden`: draws one frame and writes it as a PNG. |
| `--panel` | With `--screenshot`: shows the panel over the scene, as the window does. Without it the picture is the scene alone. |
| `--show <what>` | With `--screenshot`: draws what the window shows only on request over the selected form. Any of `rulers`, `arrows` (as with M held) and `rings` (as with R held), with commas between. |
| `--bench <frames>` | With `--hidden`: draws that many frames while turning the camera once round the scene, and prints how long a frame takes. |
| `--no-vsync` | Draws as fast as the card can, not at the screen's rate. For measuring frame times in the window. |
| `--spin` | Turns the camera steadily, so that frames are drawn without input. For measuring frame times. |
| `--smoke` | A self-test of the window: opens it without showing it, draws 60 frames while turning the camera, prints the frame time and closes. |
| `--help` | Prints this page. |

## Scenes

A cube or a circle is a form to edit. The other three are bricks shown beside the forms, for measuring and testing.

| `--scene` | What it is |
|---|---|
| `cube` | A cube 17 microbricks each way. |
| `cube:17x4x9` | A cube of that size along x, y and z. |
| `cube:17x4x9:2` | The same, hollow, with walls 2 thick. |
| `circle` | A ring of radius 24, lying flat. |
| `circle:24x4x4` | A ring of that radius, thickness and depth. |
| `circle:24x4x4:x` | The same standing upright, facing x (or `y`). |
| `synthetic` | A generated landscape. |
| `shapes` | Every brick shape in every pose, to compare with the game. |
| `<path>` | A raw brick file (`.bwraw`). |

## Environment variables

| Variable | What it sets |
|---|---|
| `BRICKWRIGHT_WORLDS` | The folder worlds are saved in. Without it, worlds go in `%LOCALAPPDATA%\Brickadia\Saved\Worlds`. |
| `BRICKWRIGHT_SAVES` | The folder the panel's saves are kept in. Without it, `%LOCALAPPDATA%\brickwright\saves`. |

## In the view

| Mouse or key | What it does |
|---|---|
| Click a form | Selects it. A click on nothing selects nothing. |
| Drag a form | Moves it along the ground, and selects it. With Shift held as the drag starts, it moves up and down. |
| Hold M | Shows three arrows at the selected form: red for x, green for y, blue for z. Drag an arrow to move the form along that axis alone. |
| Hold R | Shows the gyroscope at the selected form: three rings in the same colours. Drag a ring to turn the form about that axis, five degrees at a time. |
| Drag a white dot | Moves that side of the selected form. The opposite side stays where it is. |
| Left drag on nothing | Turns the camera. |
| Right drag | Slides the scene. |
| Wheel | Moves nearer or farther. |
| W A S D, Q E | Fly: forward, left, back, right, down, up. |
| Ctrl+Z, Ctrl+Y | Undo and redo. |
| Delete | Removes the selected form. |
