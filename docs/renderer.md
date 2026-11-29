# How the renderer draws

The renderer's job is to draw every brick of a build many times a second. A large landscape has over a million bricks, and most of what those bricks are made of can never be seen: a brick buried in a hill shows nothing, and a brick on a flat lawn shows only its top. The renderer is fast because it never sends the hidden parts to the graphics card.

One renderer serves the desktop window, the web page and hidden mode. It is written against [wgpu](https://docs.rs/wgpu), which draws through Vulkan on Windows and Linux, through DirectX 12 on a Windows computer where Vulkan is missing, through Metal on macOS, and through WebGPU in a browser. It uses only what all of them offer.

## A brick is a box and a corner mask

Every brick is a box of microbricks. Its shape is described by which of the box's eight corners it keeps. A cube keeps all eight. A ramp keeps six: it lacks the two corners along one top edge, and the solid is what remains when those two are cut away.

The eight corners are numbered 0 to 7. Bit 0 of the number says whether the corner is on the low or the high x side, bit 1 the same for y, and bit 2 for z. A shape is then one byte, with one bit per corner it keeps. [core/src/shape.rs](../core/src/shape.rs) lists the kinds:

```rust
const CANONICAL: [(Kind, Mask); 9] = [
    (Kind::Cube, 0xff),
    (Kind::Ramp, 0x77),
    (Kind::Tet, 0x17),
```

Each kind is listed once, and the file works out its other poses by turning the corners. There are 125 shapes in all. Each kind is pictured, with the rule for its solid, in [pipeline.md](pipeline.md#the-nine-brick-shapes).

This description has a useful consequence. Every flat face of every shape is a triangle or a four-sided face whose points are corners of the box. So a face can be stored as four corner numbers, and the renderer needs no separate mesh for each shape.

## Hidden sides are found once, on the processor

A side of a brick is hidden when solid neighbours cover the whole of that side. [core/src/faces.rs](../core/src/faces.rs) finds this for every brick when a build changes, and gives each brick seven bits: one for each side of its box, and one for its sloped faces, which always count as seen.

The method works on rectangles. For each of the six directions, a brick's side is a rectangle in the plane it lies in, and so is the whole side of any neighbour that faces it in that plane. A brick's side is hidden if the neighbours' rectangles cover all of its rectangle between them. For example, a cube standing on a floor has its underside hidden, because the floor's top is a rectangle in the same plane that covers the cube's underside. Nothing is counted cell by cell, so a brick thousands of microbricks across costs no more than a small one. An earlier version marked every covered cell, and a sphere 4,000 across, whose inner bricks are over a thousand microbricks wide, took 16 seconds; it now takes 0.3.

To find the neighbours quickly, the rectangles of each plane are kept in square buckets as wide as that plane's rectangles are on average. A side looks only in the buckets it touches, and a side with nothing against it is known at its first empty bucket. Whether a few rectangles cover another is decided by cutting: if one of them covers it, they do, and if not, it is cut in two along an edge of one that crosses it and both halves must be covered.

The six directions share no data, so they run on six threads. On the measured landscape of 1.58 million bricks this takes about 0.1 seconds.

## The card is given faces, grouped by tile and direction

Each face that can be seen becomes one 16-byte record: where the brick's box is, how large it is, which four corners make the face, and the colour. [render/src/tiles.rs](../render/src/tiles.rs) packs it:

```rust
tile.groups[face.side as usize].push([
    at[0] | at[1] << 6 | at[2] << 12 | corners << 18,
    x | y << 16,
    z,
    u32::from_le_bytes(brick.colour),
]);
```

The shader in [render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl) draws each record as a strip of four points, and each point reads its own corner out of the record.

The records are grouped twice, and each grouping lets a frame skip work:

- **By tile.** A tile is a cube 64 microbricks on a side. A tile outside the view is not drawn at all. When a build changes, only its own tiles need to be sent again.
- **By direction within a tile.** The faces that look towards low x are stored together, then those that look towards high x, and so on for y and z, with the sloped faces last. A camera above a landscape cannot see any underside, so those groups are skipped whole.

Tiles stay on the card until their bricks change. A frame of a still scene uploads nothing.

## A frame

A frame is up to three passes, all made by the same code in [render/src/renderer.rs](../render/src/renderer.rs):

1. The shadow map: the scene's depth as the sun sees it. It is drawn only when the scene changes and the Graphics menu's Shadows is on.
2. The picture: each face lit by a warm sun, a weak blue light from the other side and a little light from everywhere, and darkened where the shadow map says something stands between it and the sun. A dark line is drawn round every face, which shows where one brick ends and the next begins. The line fades out on faces too small to hold it, so a distant lawn does not turn dark.
3. The stretch, only where the Graphics menu's View size is smaller than Full: the picture, drawn smaller, is stretched over the whole view ([render/src/shaders/upscale.wgsl](../render/src/shaders/upscale.wgsl)).

The picture is drawn with as many samples a pixel as the Graphics menu's Smoothing says, and they are averaged, which smooths the edges of bricks. With one sample a pixel there is nothing to average, and the picture is drawn straight into its target.

The View size makes the picture 2, 3 or 4 times smaller each way than the view, so it has a quarter, a ninth or a sixteenth of the pixels to draw. The stretch then fills each square of the view's pixels from one pixel of the picture, as it is. Since the picture is a whole number of times smaller, every square is the same size, and nothing is blurred. A filtered read, which blends neighbouring pixels, cost Windows' software renderer about 120 ms a frame at 1600 by 900, where the plain read costs under 2.

Depth is stored reversed, with 1 at the camera and 0 far away. A depth buffer of floating-point numbers is then precise at every distance, so a landscape thousands of microbricks across needs no near and far limits to be tuned.

## Measured

On an RTX 4060 Ti at 1600 by 900, in hidden mode, each frame waited for until the card finished it:

| Scene | Bricks | Faces kept | Median frame | Slowest frame |
|---|---|---|---|---|
| Generated landscape | 1,600,000 | 3,335,360 | 1.5 ms | 1.9 ms |
| The old editor's landscape, 1000 by 800 | 597,947 | 1,977,516 | 1.3 ms | 1.7 ms |
| The same with grass everywhere | 1,580,781 | 4,137,210 | 2.3 ms | 3.3 ms |

The old editor drew its 1.57 million brick landscape in about 7 ms with Vulkan mesh shaders and about 19 ms with OpenGL.

## Not drawn yet

Every material is drawn alike. Glass, glow and metal look like plastic in the view, though each is written to the game as itself (see [export.md](export.md)).

## Opening the card

The renderer draws through [wgpu](https://wgpu.rs/), which speaks each system's own graphics interface. The card is opened the usual way first ([render/src/gpu.rs](../render/src/gpu.rs)): [Vulkan](https://docs.vulkan.org/spec/latest/index.html) on Windows and Linux, [Metal](https://developer.apple.com/documentation/metal) on macOS, WebGPU in a browser. Where that finds no card, Windows is tried again with [DirectX 12](https://learn.microsoft.com/en-us/windows/win32/direct3d12/directx-12-programming-guide), and then with its own software renderer, [WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp), which draws on the processor. On Linux, a computer with no card that has Mesa's Vulkan drivers installed draws with lavapipe, Mesa's Vulkan driver built on its [llvmpipe](https://docs.mesa3d.org/drivers/llvmpipe.html) software rasterizer: it is a Vulkan device like any other, so nothing is tried for it but Vulkan. `Gpu::fallbacks` says what was given up on the way, and the editor shows it as a warning. Only Vulkan and DirectX 12 are built on Windows: DirectX 12 adds about 0.9 MB to the program, and is never tried where Vulkan works, since a window opened through it took longer.

The Graphics menu's Smoothing offers only the sample counts that the device can draw into the picture's format and the depth's (`Gpu::samples`). What decides is the set of features the device was opened with. WebGPU promises every card 1 and 4 samples a pixel, and a device is held to that promise unless it is opened with the feature [`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html#associatedconstant.TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES), which lets it use what its own card can do with each format. So the device is opened with that feature wherever the card has it, and `Gpu::samples` reads the device's features to know which counts it may draw. Before the menu read the device's features, Windows' software renderer once offered 8 samples, which it can draw but the device had not been opened for, and the program stopped at the first frame. The test `every_sample_count_offered_can_be_drawn` draws with every count offered, on the card and on Windows' software renderer. What is best is 8 samples on a graphics card of its own, 4 on graphics built into the processor (or in each case the most under that the card can draw), and 1 drawing on the processor ([render/src/graphics.rs](../render/src/graphics.rs), `Allowed::best`).

## Drawing on the processor

A computer with no graphics card that can draw draws on the processor: with WARP on Windows, and with lavapipe on Linux. macOS has no such renderer. Every pixel drawn there costs the processor time, so what is best there is chosen to keep each frame short:

- **One sample a pixel.** One cube on WARP took 50 ms a frame at 1600 by 900 with four samples, and takes 11 with one. The edges of bricks are then jagged, and the warning says so.
- **The view at full size.** Drawing the picture half as large each way saves only about 6 ms more, which is too little for how much coarser it looks. The View size still offers 1/2, 1/3 and 1/4, for a slower processor.
- **No shadows on DirectX 12.** WARP is a DirectX 12 device, and shadows there do not come out right yet: the ground comes out shadowed where nothing casts a shadow. So shadows are not offered on DirectX 12 at all.

The panel, which egui draws, was slower on WARP than the scene. Two choices make it quick, and a third is how egui expects to be drawn. None costs a graphics card anything:

- **The panel draws through a plain view of the frame.** The scene's colours are worked out in linear light, so the scene draws through an sRGB view of the frame, which turns them into sRGB as they are stored. egui gives the panel's colours in sRGB already, so the panel draws through a plain view of the same frame, which stores them as they are. Through the sRGB view, egui's shader would turn each of the panel's pixels into linear light first, with a power function, only for the view to turn it back, and blending would mix its colours in linear light, which egui's colours are not chosen for. On WARP this made no measurable difference to the time; it is the setup egui is written for. The two views are `Views` in [app/src/shell.rs](../app/src/shell.rs).
- **egui reads its textures with `textureLoad`.** With egui's `predictable_texture_filtering`, its shader reads the four texels it needs and blends them itself, where the card's sampler would. Sampling took WARP 80 ns a pixel, which was 40 ms a frame for the panel.
- **The panel's triangles are sent only when they changed.** Each buffer sent to the card costs WARP about 100 ns a byte, which was 17 ms a frame for the panel. So the triangles are compared with those sent last, and sent again only if they differ. The panel's "ms a frame" figure changes only twice a second, so that while the camera moves the panel stays the same from frame to frame.

Measured on WARP at 1600 by 900, a frame with the panel and one cube took 71 ms with the view at half size before these changes, and takes 15 ms at full size now. On an RTX 4060 Ti the same frame takes 0.7 ms. The scene alone on WARP takes 7 to 11 ms a frame at full size and 4 to 6 ms at half size, for a cube, a sphere 160 across and a ring of radius 200. The test `software_frames_are_quick` measures this and fails above 40 ms a frame, to catch a change that makes software drawing slow again. It is run by hand (see [building.md](building.md)).

## The ground

The ground is the level plane at height 0. It is not made of bricks or triangles. One triangle covers the screen, and each pixel works out where its line of sight meets the plane ([render/src/shaders/ground.wgsl](../render/src/shaders/ground.wgsl)). The ground is lit and shadowed as bricks are, and it writes its depth, so bricks stand on it and sink into it correctly. It fades into the sky far away, which keeps the horizon soft. Seen from beneath, it is drawn about two thirds seen through, so that what stands on it shows from below. A grid can be drawn on it, with every tenth line heavier; its lines fade out where they would be closer than two pixels.

What the bricks' shader and the ground's share (the frame's globals, the shadow map, the lights and the tone curve) is in [render/src/shaders/common.wgsl](../render/src/shaders/common.wgsl), which is put before each of them when the shaders are made.

On the 1.58 million brick landscape a frame takes 1.76 ms with the ground, against 1.54 ms without.

## Marks: ruler lines and dots

A mark is a line between two points of the scene that is a set number of pixels wide however far away it is. The rulers' lines and ticks are marks, and so are the dots on a form, each a line of no length shaded as a ball ([render/src/shaders/marks.wgsl](../render/src/shaders/marks.wgsl)).

Marks are drawn after the bricks, in the same pass. For every pixel of a mark the card compares the mark's depth with the depth of the brick already drawn there, which is the comparison that hides one brick behind another. So what is behind a brick is found a pixel at a time and costs nothing per brick. An earlier version cast a ray from the eye at every brick for each microbrick of a ruler, which grew with the size of the scene.

A mark is brought half a microbrick towards the eye before the comparison, because a ruler lies along a face of its form and must not be hidden by that face. A dot is placed off its face by its own radius, so that the whole ball shows.

The rulers' numbers are text, which the panel's painter draws. Each number is tested with one ray, and there are a few dozen at most.

## The glow

A set can be made to glow white (`Renderer::set_glow`), which is how `/debug grids` lights up the forms of a grid. The glow is white light added to each face after it is lit: a little where the face is seen square on, and more where it is seen edge on, so the form is rimmed with light. Nothing is taken away, so the form's own colours still show under it. The amount travels with each tile's matrix to the card, and is 0 for every set that does not glow ([render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl)).

## The slice

A set can be shown as it is being cut (`Renderer::set_slice`), which is how the editor's Box Cut tool shows its planes and the part a click would cut out. Up to three planes, one across each axis, and a box are given in the set's own frame. Each face carries its point in that frame to the fragment stage, which colours the pixels within a pixel and a half of a plane: red across x, green across y and blue across z. A face that lies in a plane does not change along that axis, so its pixels are not coloured, and the faces across the plane show where it is. So the line lies on the visible surface and wraps round the form, behind whatever hides it, with no geometry of its own. The pixels inside the box are darkened to about a third of their light. The places a plane could be put across one axis are drawn the same way as rows: the side's low end, its size and how many equal parts it is shared into are given, and each pixel finds the nearest share, rounded to a whole microbrick as the editor rounds it, and is black within a pixel and a bit of it, with a pale band either side so that a row is told from a brick's grey edge. The planes and the box travel with each tile's matrix to the card, as the glow does ([render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl)).

## Layers

Two surfaces that lie in one plane come out at depths that differ in the last digit, differently at each pixel, so first one shows and then the other: they flicker. A form whose parts stand on grids of their own can have such surfaces where the parts meet, as the three triangles of a triangle pyramid's floor do. So each set has a layer (`Renderer::set_layer`), and the editor gives each part of a form its own. A layer brings its tiles nearer the eye by three hundred-thousandths of their distance for each layer, which is far more than the last digit and far too little to be seen: 0.003 of a microbrick at a distance of 100. Depth here is the near plane's distance over the point's, so the depth is scaled and not added to ([render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl)). The layer travels to the card beside the glow.

