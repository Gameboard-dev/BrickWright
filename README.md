# Brickwright

Brickwright is an editor that turns shapes into [Brickadia](https://brickadia.com) bricks. You add shapes, such as an arch, a sphere or a winding path, and set their sizes. Brickwright works out every brick of each one, exactly to its outline, from the game's own bricks. You then paste the result into the game as a prefab, or save it as a world.

<img src="docs/images/editor.png" width="700" alt="The editor: the panel down the left side, with the Add list, the grids and a torus's settings, and the torus in the view with its blue dots">

All sizes are in microbricks, the smallest step of Brickadia's grid.

## What it builds

Brickwright calls each shape a form. It has nine: a cube, a circle, an arch, a spline (a band along a smooth curve), a Bézier path (a band along a curve you shape with handles), a pyramid, a cone, a sphere and a revolve (an outline turned round an upright axis, such as a vase). The Add list also offers a torus, which is a circle whose band is a round tube. A circle stretched into an oval is called an ellipse, and a sphere longer one way than another an ellipsoid.

<img src="docs/images/arch-face.png" width="170" alt="A round arch seen face on, laid as ramps and rectangles"> <img src="docs/images/torus.png" width="170" alt="A torus of sloped bricks"> <img src="docs/images/vase.png" width="170" alt="A vase turned round an upright axis, with a belly, a neck and a lip"> <img src="docs/images/dome.png" width="170" alt="A dome of flat facets">

An arch, a torus, a revolve and a sphere cut to a dome.

Round the forms is the editor: undo, rulers, and tools to select several forms at once, cut a part out of a form and flip it. Claude, an AI model, can also drive the editor for you ([docs/mcp.md](docs/mcp.md)). The same editor runs as a web page, without the ways into the game.

## Getting it

Each release has a package for each system on the repository's [Releases page](https://github.com/Gameboard-dev/BrickWright/releases), with a file `SHA256SUMS` that lists the checksum of each package.

### On the web

The editor can be tried in a browser, with nothing to install, at [gameboard-dev.github.io/BrickWright](https://gameboard-dev.github.io/BrickWright/). It needs a browser with WebGPU, such as current Chrome or Edge. The web page saves your build as a world or a prefab through the browser, to take into the game by hand, though it can't put a prefab on the clipboard or open a file again ([docs/export.md](docs/export.md#on-the-web-page)). Your Graphics choices and keys are kept from one visit to the next. Each release also has the page as one file, `Brickwright-<version>-web.html`, which opens from disk with a double-click.

### Windows

Download `Brickwright-<version>-windows-x86_64.zip`, for Windows 10 and later. Right-click it, choose **Extract All**, and open `brickwright.exe` in the folder it makes. The program isn't signed with a Windows code-signing certificate, so the first time Windows may stop it with "Windows protected your PC". Choose **More info**, then **Run anyway** ([Microsoft's page on SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)). On Windows 11 with Smart App Control turned on, an unsigned program is blocked with no **Run anyway**, and Smart App Control has no exception for one program ([Microsoft's questions and answers](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions)).

### macOS

Download `Brickwright-<version>-macos-universal.dmg`, for macOS 11 and later on Apple silicon and Intel Macs. Open it, and drag Brickwright into Applications. The app isn't signed by Apple, so the first time macOS refuses to open it. Allow it as Apple's page [Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac) describes.

### Linux

On Debian, Ubuntu and Mint, download `brickwright_<version>_amd64.deb` and install it, which also adds Brickwright to the applications menu:

```sh
cd ~/Downloads
sudo apt install ./brickwright_*_amd64.deb
```

On other distributions, download `Brickwright-<version>-linux-x86_64.tar.gz`, unpack it, and run `brickwright` in the folder it makes:

```sh
cd ~/Downloads
tar -xzf Brickwright-*-linux-x86_64.tar.gz
cd Brickwright-*-linux-x86_64
./brickwright
```

Brickwright draws with Vulkan, and with OpenGL where the card has no Vulkan driver. Most desktops have both already; on Debian and Ubuntu, Vulkan is the package `mesa-vulkan-drivers`.

### Building it yourself

With [Rust](https://www.rust-lang.org/tools/install) and a C compiler installed, `cargo build --release` in the source folder builds the program as `target/release/brickwright`. [docs/building.md](docs/building.md) gives the steps for each system.

## A first build

1. Open Brickwright. It starts with one cube.

2. Type `circle` in the search box of the Add list, at the top of the panel, and click the circle's picture. A circle appears beside the cube, selected.

3. Drag the circle to move it, and drag the blue dots on its sides to resize it.

4. Press Ctrl+C. That copies the selected forms.

5. In Brickadia, press Ctrl+V to paste them as a prefab.

Ctrl+C reaches the clipboard on Windows only. On macOS and Linux it saves the prefab as a file, and a notice in the editor says where; [docs/export.md](docs/export.md) says how to take that file into the game.

## Documentation

- [docs/editor.md](docs/editor.md): The editor, for building. The panel, moving, turning and resizing, the tools, and opening a build again.

- [docs/usage.md](docs/usage.md): Every launch argument, environment variable, mouse action and key. `brickwright --help` prints the same page.

- [docs/export.md](docs/export.md): Getting a build into Brickadia, and what the game receives.

- [docs/mcp.md](docs/mcp.md): Setting up Claude to drive the editor.

- [docs/building.md](docs/building.md): Building, testing, and making the web page.

- [docs/pipeline.md](docs/pipeline.md): How a form becomes bricks, for the curious and for contributors.

- [docs/renderer.md](docs/renderer.md): How millions of bricks are drawn quickly, for the same readers.

- [docs/scope.md](docs/scope.md): What Brickwright deliberately leaves out, such as the game's advanced lighting and paid code signing, and why.

- [PLANNED.md](PLANNED.md): What is planned after 1.0.0, such as glass that bends what is behind it, ray tracing and new forms.

Inside the editor, the small circled i beside a control opens the help window at the page about that control.

## The source

| Folder | What it holds |
|---|---|
| [core/](core/) | The forms, the one path from a form to its bricks, and the bricks' shapes. It opens no window and no file. |
| [render/](render/) | The renderer, which draws brick sets through wgpu. |
| [app/](app/) | The program: the editor, its panel and view, saves, export to the game, the MCP server and the web page. The words it shows are in [app/languages/](app/languages/), and its help pages in [app/help/](app/help/). |
| [xtask/](xtask/) | The build and release jobs, such as making the web page into one file and packing each release, run as `cargo xtask <job>`. |
| [packaging/](packaging/) | The files the release packages for Linux and macOS are made with. |
| [docs/](docs/) | The documentation above. |

## Contributing and licence

[CONTRIBUTING.md](CONTRIBUTING.md) says how to report a bug and which rules a change keeps. Security problems are reported privately, as [SECURITY.md](SECURITY.md) says. Brickwright is under the MIT licence, in [LICENSE](LICENSE).
