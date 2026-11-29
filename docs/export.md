# Getting a build into Brickadia

There are two ways, and both write the same bricks. Copy puts the build on the clipboard as a prefab, to paste into a world you have open. Save as World writes a whole world file, which the game lists with your other worlds.

Both are written with the [`brdb`](https://docs.rs/brdb) crate, in [app/src/export/](../app/src/export/). Neither exists in the web page: a page can put no file on the clipboard and write no world.

## Copy

```sh
brickwright --hidden --scene circle:30x5x6 --copy
```

In the window, Ctrl+C does the same for the selected forms, or for the selected grids where whole grids are worked on. Then paste in Brickadia with Ctrl+V.

The game takes a prefab from the clipboard as a file, the way a file copied in Explorer is pasted. So the prefab is written to one fixed file, `clipboard/brickwright-build.brz` in the program's own folder, and the clipboard is given that file ([app/src/export/clipboard.rs](../app/src/export/clipboard.rs)). On Windows that file is `%LOCALAPPDATA%\brickwright\clipboard\brickwright-build.brz`; the folder on other systems is in [usage.md](usage.md). The file is replaced at each copy. The clipboard is reached on Windows only. On Linux and macOS, Copy writes the file all the same and says where it is, so that it can be copied into the game by hand.

## Save as World

```sh
brickwright --hidden --scene cube:40x30x12 --save-world "My hall"
```

On Windows the world goes in Brickadia's own worlds folder, `%LOCALAPPDATA%\Brickadia\Saved\Worlds`. If the game keeps its worlds somewhere else, set the environment variable `BRICKWRIGHT_WORLDS` to that folder. That folder is known only on Windows, so on Linux and macOS Save as World needs `BRICKWRIGHT_WORLDS`, and without it the save is refused with a message saying so ([app/src/export/save.rs](../app/src/export/save.rs)).

Three things are done for you:

- **The editor's ground is the game's ground.** A form that stands on the ground in the editor stands on it in the game, and a form lifted off it is as far off it there. Only if something is below the ground is the whole build raised, until nothing is.
- **A world is never written over unasked.** If a world of that name exists, the save refuses and says so. Add `--replace` to write over it.
- **A failed save leaves nothing behind.** The world is written under another name and moved into place only when it is whole.

## How a brick is written

The game places a brick by its centre, in units of half a microbrick, and sizes it by half its extent. A brick whose cells run from `min` to `min + ext` is therefore centred at `2 min + ext` units, and its half-extent is `ext`. The game's ground is at 0, so a brick whose cells start at height 0 rests on it.

Each kind of shape is one of the game's micro wedge bricks, turned one of the game's 24 ways. The table of shapes in [core/src/shape.rs](../core/src/shape.rs) holds both: the same table draws a shape in the editor and says how to write it to the game. For example, a ramp lying along x is the game's micro wedge, which is made along its own z, turned so that its z points along x.

Each brick is written in its form's material, by the game's own name for it. Every material but plastic has an intensity from 0 to 10, which is the form's slider for that material: Transparency, Glow, Reflectivity or Opaqueness. Plastic is written with the game's usual intensity of 5.

## Turned grids

Every form in the editor is on a grid (see [editor.md](editor.md)). A grid that is not turned is the world's own, and its bricks are written as ordinary bricks of the world.

A turned grid no longer lies along the world's grid, so its bricks cannot be written there. It is written as a grid of the game's: frozen, at the place the editor's grid stands, and turned as it is. Every form on it is written on that one grid, each brick where it stands on it, so forms that fit each other in the editor fit each other in the game. The game allows a grid any place and any angle, so nothing is rounded.

A form can have parts on grids of their own: a pyramid on a triangle has a grid for each face, and one for each side's triangle of its floor. Each such part is written as a turned grid too.

Many grids cost the game more than few, so grids that are alike are made one before anything is written ([app/src/editor.rs](../app/src/editor.rs), `Build::merged`). Two grids are alike if they are turned the same and their lattices lie on each other, which means the origin of one is a whole number of microbricks from the origin of the other along the grid's own axes. A brick of one is then a brick of the other, that many microbricks along, and nothing moves. For example, two pyramids on triangles standing 28 microbricks apart along x are twelve grids in the editor. The two faces whose bases lie along x are alike, and so are the two floor triangles under them, so ten grids are written. The other sides lie across x, where 28 microbricks along x is no whole number on their own grids, and stay apart. Each grid is looked up by its turn and by where its lattice lies, both held to a thousandth, so the work grows with the number of grids and no faster.

## Very large builds

The game refuses more than 1,000,000 bricks in one chunk of one grid. A chunk is a cube 1,024 microbricks on a side. Where a chunk would hold more, the bricks over the limit are put on extra grids, frozen exactly where the main grid is. Nothing moves in the game.

## The shapes scene

`--scene shapes` is every brick shape in every pose, 125 bricks, one row and one colour for each kind. Each brick is 2 by 3 by 4 microbricks, a different length along each axis. A brick that the game turned the wrong way, or sized along the wrong axis, would not look like the editor's. It is the scene to compare between the editor and the game.
