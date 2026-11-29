# To Brickadia

There are two ways to get a build into the game, and both write the same bricks. Copy puts the build on the clipboard as a prefab, to paste into a world you have open in Brickadia. Save as World writes a whole world file, which the game lists with your other worlds.

## Copy a prefab

- Select the forms to copy. Where whole grids are worked on, the selected grids are copied whole.

- Press {key:copy} in the view.

- In Brickadia, press Ctrl+V to paste the prefab.

The game takes a prefab from the clipboard as a file, so the editor writes the prefab to a file in its own folder and gives the clipboard that file. The clipboard is reached on Windows only. On Linux and macOS the file is written all the same, and the editor says where it is, so that it can be copied into the game by hand.

## Save as World

- Type the world's name in the box under To Brickadia.

- Tick **Replace** if the save may write over a world of the same name.

- Press **Save as World**.

On Windows the world goes in Brickadia's own worlds folder. If the game keeps its worlds somewhere else, set the environment variable BRICKWRIGHT_WORLDS to that folder before starting the editor. Linux and macOS have no such folder that the editor knows, so there Save as World needs BRICKWRIGHT_WORLDS.

A world is never written over unasked: without Replace, a save to a name that is taken is refused. A save that fails leaves nothing behind, because the world is written under another name and moved into place only when it is whole.

Saving a large build can take a while. A bar at the top right of the view shows how far it is, and the editor goes on drawing meanwhile.

## On the web page

The web page saves the same files through the browser. Chrome and Edge ask where to save each, and ask again before writing over a file; other browsers download it.

- **Save as World:** Type the world's name, press **Save as World**, and save the file in the game's worlds folder.

- **Save Prefab:** Press **Save Prefab**. A web page can't put a file on the clipboard, so copy the saved file in your file manager and press Ctrl+V in Brickadia.

The page opens no files: open a saved build again in the desktop program.

## The ground

The editor's ground is the game's ground. A form that stands on the ground here stands on it in the game, and a form lifted off it is as far off it there. Only if something is below the ground is the whole build raised, until nothing is.

## Turned grids

A level grid's bricks go to the game as ordinary bricks of the world. A turned grid goes to the game as a grid of its own, frozen at its place and angle, so the forms on it fit each other there exactly as they do here.

## Opening a build again

The prefab and the world both hold the editor's own record of the forms, which the game passes by. So one file is the build for the game and the save for the editor.

- **To open one:** Drop the .brz or .brdb file on this window, or copy it in Explorer and press {key:paste} in the view.

Its forms are added to what is there, where they stood, and are selected.

A prefab or world made in the game has no such record, so its bricks are read instead. They stand beside the forms and go out with them, but they cannot be edited. Kinds of brick the editor has no shape for are left out, and a window lists them with how many of each.
