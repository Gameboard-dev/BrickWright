# Getting a build into Brickadia

There are two ways to take a build from Brickwright into the game, and both give the game the same bricks:

- **Copy** puts the build on the clipboard as a prefab. You paste it into a world you have open in Brickadia, and place it as you place any prefab.

- **Save as World** writes a whole world file, which the game then lists with your other worlds.

This page says how to do each on Windows, macOS and Linux, and on the web page, what Brickwright does for you on the way, and, for contributors, how the bricks are written.

## Copy a prefab

1. Select the forms to copy. Where the panel's Select says Grids, select the grids instead; each is copied whole.

2. Press Ctrl+C.

3. In Brickadia, press Ctrl+V.

The game takes a prefab from the clipboard as a file, the way it takes a file copied in File Explorer. So Brickwright writes the prefab to a file in its own folder, and puts that file on the clipboard ([app/src/export/clipboard.rs](../app/src/export/clipboard.rs)). The file is replaced at each copy, so copies don't pile up. Where the file is depends on the system:

| System | The prefab file |
|---|---|
| Windows | `%LOCALAPPDATA%\brickwright\clipboard\brickwright-build.brz` |
| macOS | `~/Library/Application Support/brickwright/clipboard/brickwright-build.brz` |
| Linux | `~/.local/share/brickwright/clipboard/brickwright-build.brz`, or under `$XDG_DATA_HOME` if that is set |

Brickwright reaches the clipboard on Windows only. On macOS and Linux, Ctrl+C writes the file all the same, and a notice says where it is, so that you can take the file into the game by hand.

Without the window, `--copy` does the same for a scene:

```sh
brickwright --hidden --scene circle:30x5x6 --copy
```

## Save as World

1. Type the world's name in the box under To Brickadia, in the panel.

2. Tick Overwrite if the save may write over a world of the same name.

3. Press Save as World.

The world then appears in the game's list of worlds. Without the window, `--save-world` does the same, and `--replace` stands for the tick:

```sh
brickwright --hidden --scene cube:40x30x12 --save-world "My hall"
```

### Where worlds are saved

On Windows, worlds go in Brickadia's own worlds folder, `%LOCALAPPDATA%\Brickadia\Saved\Worlds`, so the game finds them with nothing to set up. Brickwright knows that folder on Windows only. On macOS and Linux, and on Windows if the game keeps its worlds somewhere else, set the environment variable `BRICKWRIGHT_WORLDS` to the folder before starting Brickwright. Without it, Save as World is refused with a message saying so ([app/src/export/save.rs](../app/src/export/save.rs)).

On Windows, in PowerShell, to set it for good (it applies to programs started afterwards):

```powershell
[Environment]::SetEnvironmentVariable("BRICKWRIGHT_WORLDS", "D:\Brickadia\Saved\Worlds", "User")
```

On macOS and Linux, for one run:

```sh
BRICKWRIGHT_WORLDS="$HOME/Brickadia worlds" brickwright
```

[usage.md](usage.md#environment-variables) says how to keep it set on macOS and Linux.

### What Brickwright does for you

- **The editor's ground is the game's ground.** A form that stands on the ground in the editor stands on it in the game, and a form lifted off it is as far off it there. Only if something is below the ground is the whole build raised, until nothing is.

- **A world is never written over unasked.** If a world of that name exists, the save is refused, unless Overwrite is ticked.

- **A failed save leaves nothing behind.** The world is written under another name first, and moved into place only when it is whole.

Saving a large build can take a while. A bar at the top right of the view shows how far it has got, and the editor goes on drawing meanwhile.

## On the web page

The web page writes the same prefab and the same world, and hands each file to the browser to save ([app/src/export/web.rs](../app/src/export/web.rs)). In Chrome and Edge the browser's save dialog asks where the file goes, and asks again before writing over a file; in other browsers the file is downloaded as any file is. The page never chooses a folder or reads one.

- **Save as World:** Type the world's name under To Brickadia and press Save as World. Save the file in the game's worlds folder ([Where worlds are saved](#where-worlds-are-saved)), or move it there, and the game lists it.

- **Save Prefab:** Press Save Prefab. A web page can put no file on the clipboard, and the game takes a prefab from the clipboard only as a file, so copy the saved `brickwright-build.brz` in File Explorer, or your system's file manager, and press Ctrl+V in Brickadia. Ctrl+C on the page copies forms within the page only.

The page opens no files, so a build saved from it is opened again in the desktop program ([Opening a build again](#opening-a-build-again)).

## Opening a build again

The prefab and the world both hold, beside the bricks, Brickwright's own record of the forms, which the game passes over. So one file is both the build for the game and the save for the editor. To open one, drop the `.brz` or `.brdb` file on Brickwright's window, or, on Windows, copy the file in File Explorer and press Ctrl+V in the view. [editor.md](editor.md#saves) says more, including what happens to a prefab made in the game.

## How the bricks are written

This part is for contributors. Both ways are written with the [`brdb`](https://docs.rs/brdb) crate, in [app/src/export/](../app/src/export/).

**Places and sizes.** The game places a brick by its centre, in cells of half a microbrick, and sizes it by half its extent. The editor's bricks are in cells too (see [editor.md](editor.md#places-in-half-microbricks)), and every side is whole microbricks, an even number of cells. So a brick that runs from `min` to `min + ext` cells along an axis is centred at `min + ext / 2`, a whole cell, and its half-extent is `ext / 2` cells. One pair of helpers does this each way, `centre` and `from_centre` in [app/src/export/mod.rs](../app/src/export/mod.rs), for writing and for opening. The game's ground is at 0, so a brick whose cells start at height 0 rests on it.

**Shapes.** Each of Brickwright's brick shapes is one of the game's micro wedge bricks, turned one of the game's 24 ways. One table in [core/src/brick/shape.rs](../core/src/brick/shape.rs) holds both, so the table that draws a shape in the editor also says how to write it to the game. The scene `--scene shapes`, in the development version, shows every shape in every pose, 125 bricks, each 2 by 3 by 4 microbricks so that a brick turned or sized wrongly in the game stands out against the editor.

**Materials.** Each brick is written in its form's material, by the game's own name for it. Every material but plastic has an intensity from 0 to 10, from the form's slider for that material. Plastic is written with the game's usual intensity of 5.

**Turned grids.** A grid that isn't turned is the world's own, and its bricks are written as ordinary bricks of the world. A turned grid doesn't line up with the world's grid, so it is written as a grid of the game's own: frozen, where the editor's grid stands, and turned as it is. Every form on it goes on that one grid, so forms that fit together in the editor fit together in the game. The game allows a grid any place and any angle, so nothing is rounded. A form can also have parts on grids of their own, as the faces of a pyramid on a triangle do, and each such part is written as a turned grid too.

**Fewer grids.** Many grids cost the game more than few, so grids that are alike are joined before anything is written (`Build::merged` in [app/src/editor/mod.rs](../app/src/editor/mod.rs)). Two grids are alike when they are turned the same way and one's origin is a whole number of cells from the other's along their own axes: a brick of one is then a brick of the other, and nothing moves. `/gridcount` in the console says how many grids a build goes to the game as.

**Very large builds.** The game refuses more than 1,000,000 bricks in one chunk of one grid, a chunk being a cube 1,024 microbricks on a side. Where a chunk would hold more, the bricks over the limit go on extra grids, frozen exactly where the main grid is, so nothing moves in the game.
