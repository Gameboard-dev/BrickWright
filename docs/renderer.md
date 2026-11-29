# How the renderer draws

The renderer draws every brick of a build many times a second, and this page explains how it stays fast with over a million bricks. It is for the curious and for contributors; using the editor needs none of it. The code is in [render/](../render/).

The idea behind it: most of what a large build's bricks are made of can never be seen. A brick buried in a hill shows nothing, and a brick in a flat lawn shows only its top. So the renderer works out once which sides of each brick can be seen, sends only those to the graphics card, and sends them again only when the build changes.

One renderer serves the desktop window, the web page and hidden mode. It is written against [wgpu](https://wgpu.rs/), a Rust library that speaks each system's own graphics interface, and uses only what all of them offer.

## A brick's faces are corners of its box

Each brick is a box with one of nine shapes ([pipeline.md](pipeline.md#the-bricks) pictures them). [core/src/shape.rs](../core/src/shape.rs) describes a shape by which of its box's eight corners it keeps, one bit for each corner. A cube keeps all eight, and a ramp keeps six: it lacks the two corners along one top edge.

Every flat face of every shape then has its points on corners of the box. So a face can be stored as four corner numbers, and the renderer needs no separate mesh for each shape.

## Hidden sides are found once

A side of a brick is hidden when solid neighbours cover all of it. [core/src/faces.rs](../core/src/faces.rs) finds this for every brick when the build changes, and gives each brick seven bits: one for each side of its box, and one for its sloped faces, which always count as seen.

It works on rectangles, not cells. A brick's side is a rectangle in the plane it lies in, and so is each neighbour's side that faces it there. The side is hidden if the neighbours' rectangles cover all of it between them. For example, a cube standing on a floor has its underside hidden, because the floor's top covers it. Since nothing is counted cell by cell, a brick thousands of microbricks across costs no more than a small one. An earlier version marked every covered cell, and took 16 seconds for a sphere 4,000 across; this takes 0.3.

To find a side's neighbours quickly, each plane's rectangles are kept in square buckets, so a side looks only in the buckets it touches. The six directions share no data, so they run on six threads. On a landscape of 1.58 million bricks this takes about 0.1 seconds.

A side of glass is worked out further, so that a form of glass is drawn as one shell (see [Glass and translucent plastic](#glass-and-translucent-plastic)). What touches it may cover only part of it, and may be triangles: the triangular side of a ramp or a tetrahedron is half of its box's side, cut along a diagonal. The part of the glass side that nothing touches is then found by cutting the side's rectangle along every edge of what touches it, until each piece is wholly covered, wholly open, or cut in half along its own diagonal. For example, a square side with a ramp's triangle against half of it keeps the other half, a triangle. Each part that is left is drawn as a face of a box one microbrick deep, so the card is given it in the same 16-byte record as any face, and the shader draws it as any face. A scene with no glass skips all of this, and takes as long as before. The generated landscape (`--scene synthetic`) is the hardest case, 1.6 million bricks in columns one microbrick wide: its sides take about 0.7 seconds to find, and with its turf made glass, finding the parts adds about 0.3.

## The graphics card is given faces, grouped by tile and direction

Each face that can be seen becomes one 16-byte record: where its brick's box is, how large it is, which four corners make the face, its material and its colour. [render/src/tiles.rs](../render/src/tiles.rs) packs it:

```rust
self.groups[side as usize + glass as usize * GROUPS].push([
    at[0] | at[1] << 6 | at[2] << 12 | corners << 18,
    x | y << 16,
    z | (brick.material as u32) << 16,
    u32::from_le_bytes(brick.colour),
]);
```

The material is the brick's place in the game's list of materials, such as 1 for Glass. The colour's last byte, its alpha, holds the material's intensity, the 0 to 10 of its slider in the panel: 255 is 0 and 0 is 10. The shader reads both once for each face, in `intensity_of`.

The shader in [render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl) draws each record as four points, and each point reads its own corner out of the record.

The records are grouped twice, and each grouping lets a frame skip work:

- **By tile.** A tile is a cube 64 microbricks on a side. A tile outside the view isn't drawn at all, and when the build changes, only the changed tiles are sent again.

- **By direction within a tile.** The faces that look towards low x are stored together, then those towards high x, and so on, with the sloped faces last. A camera above a landscape can see no undersides, so those groups are skipped whole.

A tile's faces of glass and translucent plastic come after its solid ones, in groups of their own by the same directions, because they are drawn after every solid face (see [Glass and translucent plastic](#glass-and-translucent-plastic)).

Tiles stay on the card until their bricks change, so a frame of a still scene sends nothing.

## A frame

A frame is up to three passes, all in [render/src/renderer.rs](../render/src/renderer.rs):

1. **The shadow map**: The scene's depth as the sun sees it, drawn only when the scene changes and Shadows is on in the Graphics menu.

2. **The picture**: Each face lit by a warm sun, a weak blue light from the other side and a little light from everywhere, and darkened where the shadow map says something stands between it and the sun. A dark line round every face shows where one brick ends and the next begins. The line fades out on faces too small to hold it, so that a distant lawn doesn't turn dark. The solid faces are drawn first, then the ground, then the faces of glass and translucent plastic over them.

3. **The stretch**, only when the Graphics menu's View size is smaller than Full: the smaller picture is stretched over the view ([render/src/shaders/upscale.wgsl](../render/src/shaders/upscale.wgsl)). The picture is a whole number of times smaller each way, so each pixel of it fills an equal square of the view, with no blur.

The Graphics menu's Smoothing sets how many samples each pixel is drawn with. They are averaged, which smooths the edges of bricks.

Depth is stored reversed, with 1 at the camera and 0 far away. In floating-point numbers that is precise at every distance, so a landscape thousands of microbricks across needs no near and far limits tuned.

## Measured

On an RTX 4060 Ti at 1600 by 900, in hidden mode, with each frame waited for until the card finished it:

| Scene | Bricks | Faces kept | Median frame | Slowest frame |
|---|---|---|---|---|
| Generated landscape | 1,600,000 | 3,335,360 | 1.5 ms | 1.9 ms |
| The old editor's landscape, 1000 by 800 | 597,947 | 1,977,516 | 1.3 ms | 1.7 ms |
| The same with grass everywhere | 1,580,781 | 4,137,210 | 2.3 ms | 3.3 ms |

The old editor drew its 1.57 million brick landscape in about 7 ms with Vulkan mesh shaders, and about 19 ms with OpenGL.

## Glass and translucent plastic

A brick of Glass or Translucent Plastic is seen through by its Transparency, the 0 to 10 of its slider. It is drawn the way Brickadia draws it, since the game is made with Unreal Engine and uses its usual translucency. Unreal's project setting Translucent Sort Policy is by default the distance from the camera to the middle of each object's bounds ([Rendering Settings](https://dev.epicgames.com/documentation/en-us/unreal-engine/rendering-settings-in-the-unreal-engine-project-settings)), and objects of equal priority are drawn from back to front by it ([Using Transparency](https://dev.epicgames.com/documentation/unreal-engine/using-transparency-in-unreal-engine-materials)). Every solid face is drawn first, and writes its depth. The faces seen through are drawn after them, each laid over what is already in the picture by its opacity:

```math
\mathrm{picture} = \mathrm{opacity} \times \mathrm{face} + (1 - \mathrm{opacity}) \times \mathrm{picture}
```

In words: a face half opaque leaves half of what was behind it. Those faces are tested against the solid faces' depth, so a wall in front of a pane hides it, but they write no depth of their own, so a pane hides nothing behind it.

Laying one face over another gives the right picture only from the back forwards. Unreal sorts whole objects by the distance from the camera to the middle of each, and does not sort the triangles within one. Here the object is a tile, the 64 microbrick cube the faces are grouped by. Sorting the few tiles that hold glass is a sort of a few numbers each frame, and sends the card nothing new; sorting bricks would mean sending faces again at every move of the camera. For example, of two panes 100 microbricks apart, the nearer one's tint is the stronger, from whichever side they are seen.

Within a tile, the faces turned away from the camera are drawn before the faces turned towards it. The eye looking through one glass box meets its far wall behind its near wall, so a box, a sphere or any other convex form comes out right from every side. Without this, a glass box would show its far wall in front of its near one from half the ways it is seen. Bricks in one tile that stand in front of one another, and a form hollow towards the eye, can come out wrong where their faces overlap, as two panes crossing do. The game can show such faults too. The code is `Renderer::draw_glass` in [render/src/renderer.rs](../render/src/renderer.rs).

How opaque a face is follows from its Transparency. Translucent Plastic at 10, its clearest, is still 0.12 opaque, so that a clear pane can be seen. Glass lets through 1.1 times the light Translucent Plastic does at the same Transparency, because the game's Glass is a little clearer, so Glass at 10 is 0.03 opaque. At 0 both let nothing through, and a brick of either at 0 is drawn as a solid brick: it looks as plastic does, hides its neighbours' sides and casts a shadow. The line round each face of glass is drawn more opaque than the rest of the face, so that the panes of a clear form can be told apart.

The two materials also look different, as they do in the game. Each has its own function in [render/src/shaders/materials.wgsl](../render/src/shaders/materials.wgsl), and both are worked out for each pixel, with no texture and no extra pass:

- Glass is clear and glossy. Where a face mirrors the sun into the eye it shows the sun's highlight, white in its middle, by the Blinn-Phong model ([Blinn-Phong reflection model](https://en.wikipedia.org/wiki/Blinn%E2%80%93Phong_reflection_model)). Seen edge on it reflects more and lets less through, as real glass does: towards the outline of a form it is darker and less clear. How much more follows Schlick's approximation of the Fresnel equations ([Schlick, 1994](https://doi.org/10.1111/1467-8659.1330233)):

  ```math
  R(\theta) = R_0 + (1 - R_0)(1 - \cos\theta)^5
  ```

  In words: a surface seen square on, where $`\theta`$ is 0, reflects $`R_0`$, which is 0.04 for glass, and seen ever more edge on it reflects ever more, all the light at a grazing angle. Seen square on, Glass is as opaque as its Transparency says; only what it reflects beyond $`R_0`$ is added, as a dim reflection of the sky.

- Translucent Plastic is milky and matt. Light is scattered inside it, so it lays a pale haze of its own colour over what is behind it, and shows no highlight. The haze is the face's only: the line round each face stays the dark line every brick has.

Glass at any Transparency above 0 casts no shadow. The shadow map holds one depth for each of its texels, so a shadow is all or nothing: a pane that lets most of the light through would cast as dark a shadow as a wall.

A form of glass is drawn as one shell, as the game draws it: from outside you see its near surface and, through it, the inside of its far surface, and no panes between the bricks it is built of. Where two bricks of one glass touch, of the same material and the same colour and Transparency, neither side between them is drawn ([core/src/faces.rs](../core/src/faces.rs)). Where they touch over part of a side, only the rest of that side is drawn, as described in [Hidden sides are found once](#hidden-sides-are-found-once). Without this a sphere of glass 40 across drew 3,086 faces of glass, most of them inside it, and each laid another layer of tint over what was behind, so the sphere looked nearly solid. Now it draws 512, all on its surface.

Two kinds of glass that touch both keep their sides, so a red pane against a blue one shows two panes, one of each. A glass side against a solid brick is not drawn, but a solid brick's side against glass is, since it is seen through the glass.

The remainder of a side is drawn exactly where it is made of rectangles and of halves of rectangles on the lattice of microbricks. Where two triangles of different sizes or slopes overlap, what is left can have corners between the lattice's points, and there that piece of the side is drawn as it is: a small pane inside the form. Of the forms tried, the sphere, an ellipsoid, the round tube arch and the torus have none; a cone 40 across has 84 such sides, and the panes left inside it are 0.6% of the area of its sides.

Every card can blend this way, so there is nothing to fall back to: Vulkan, DirectX 12, Metal, OpenGL, WebGPU and the software renderers draw glass alike.

A scene with no glass costs what it did. Glass costs for every pixel it covers, once for each face of glass in front of that pixel, since none hides another. That matters most on the processor. Median frames at 1600 by 900, on an RTX 4060 Ti and on WARP, in hidden mode:

| Scene | Card | WARP |
|---|---|---|
| Generated landscape, 1,600,000 bricks | 1.9 to 2.0 ms | |
| The same, its top layer Glass | 5.2 ms | |
| Generated landscape, 200,000 bricks | | 63 to 72 ms |
| The same, its top layer Glass | | 167 to 174 ms |
| Sphere 40 across, plastic | 0.43 to 0.47 ms | 9 to 10 ms |
| The same, Glass (`--scene glass:sphere`) | 0.45 ms | 127 to 128 ms |
| Three panes before three cubes (`--scene glass:panes`) | 0.44 to 0.46 ms | 10 to 12 ms |

Drawing a form of glass as one shell made the glass sphere faster on the card: 0.75 ms a frame when every side between its bricks was drawn, 0.45 ms now. On WARP it made no difference, 128 to 132 ms then and 127 to 128 now. There the time follows the picture's size, not the number of faces: at 800 by 450 the sphere takes 33 ms with either. A glass face that only returns one colour costs as much, so the time is not in the shader either; what WARP spends it on is not yet known. The landscape's turf is glass of 64 shades of green, and neighbours rarely share one, so it keeps nearly all its faces (2,990,604 of 3,005,163) and its frames are as before.

Glow, Metallic and Hologram bricks are drawn as plastic in the view for now, though each is written to the game as itself (see [export.md](export.md)).

## Opening the graphics card

[render/src/gpu.rs](../render/src/gpu.rs) opens the card through each system's usual interface: [Vulkan](https://docs.vulkan.org/spec/latest/index.html) on Windows and Linux, [Metal](https://developer.apple.com/documentation/metal) on macOS, and WebGPU in a browser. Where that finds no card, Windows is tried again with [DirectX 12](https://learn.microsoft.com/en-us/windows/win32/direct3d12/directx-12-programming-guide), and then with [WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp), Windows' own renderer that draws on the processor. On Linux, where Vulkan finds no card but only lavapipe, Mesa's Vulkan driver that draws on the processor (built on [llvmpipe](https://docs.mesa3d.org/drivers/llvmpipe.html)), OpenGL is tried for a card next. That helps a card with no Vulkan driver: older AMD and Intel graphics, older Nvidia cards on the open-source nouveau driver, and many virtual machines. Only then does lavapipe draw. `Gpu::fallbacks` says what was given up on the way, and the editor shows that as a warning.

OpenGL can't see one picture both as sRGB and as plain bytes, which the panel and the form thumbnails use to save work. There, the panel draws through the sRGB view, and each thumbnail is drawn into a picture of its own and copied across (`Gpu::views_both_ways`).

Only Vulkan and DirectX 12 are built into the Windows program, and only Vulkan and OpenGL into the Linux one. DirectX 12 adds about 0.9 MB, and isn't tried where Vulkan works, since a window opened through it took longer. OpenGL also adds about 0.9 MB: wgpu's OpenGL code and two crates, `glow` and `khronos-egl`. The OpenGL driver itself is the system's own, loaded as the card is opened, so the system's updates keep it patched.

The Graphics menu's Smoothing offers only the sample counts the card can draw (`Gpu::samples`). WebGPU promises every card 1 and 4 samples, and holds a device to that unless it is opened with [`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html#associatedconstant.TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES), which lets it use what its own card can do. So the device is opened with that feature wherever the card has it, and `Gpu::samples` reads the features the device was opened with. Before it did, Windows' software renderer once offered 8 samples that the device hadn't been opened for, and the program stopped at its first frame. The test `every_sample_count_offered_can_be_drawn` now draws with every count offered, on the card and on WARP. What is best ([render/src/graphics.rs](../render/src/graphics.rs), `Allowed::best`) is 8 samples on a graphics card of its own, 4 on graphics built into the processor, or in each case the most under that which the card can draw, and 1 on the processor.

## Drawing on the processor

On WARP or lavapipe every pixel costs the processor time, so what is best there keeps each frame short:

- **One sample a pixel.** One cube on WARP took 50 ms a frame at 1600 by 900 with four samples, and 11 ms with one. The edges of bricks are then jagged, and the warning says so.

- **The view at full size.** Drawing it half as large each way saves only about 6 ms more, too little for how much coarser it looks. View size still offers smaller sizes, for a slower processor.

- **No shadows on DirectX 12.** WARP is a DirectX 12 device, where shadows don't come out right yet: the ground comes out shadowed where nothing casts a shadow. So Shadows isn't offered on DirectX 12.

The panel, which the egui library draws, was once slower on WARP than the scene. Three choices make it quick, and none costs a graphics card anything:

- **The panel draws through a plain view of the frame.** The scene's colours are worked out in linear light and turned into sRGB as they are stored. egui's colours are sRGB already, so the panel is stored as it is, which is the setup egui is written for. The two views are `Views` in [app/src/shell.rs](../app/src/shell.rs).

- **egui reads its textures itself.** With egui's `predictable_texture_filtering`, its shader reads and blends the four texels it needs with `textureLoad`, where the card's sampler took WARP 40 ms a frame for the panel.

- **The panel's triangles are sent only when they change.** Each byte sent to the card cost WARP about 100 ns, 17 ms a frame for the panel, so the triangles are compared with those sent last. The panel's frame time is updated only twice a second, so that the panel stays the same while the camera moves.

On WARP at 1600 by 900, a frame with the panel and one cube took 71 ms at half size before these changes, and takes 15 ms at full size now; on an RTX 4060 Ti it takes 0.7 ms. The scene alone on WARP takes 7 to 11 ms a frame at full size. The test `software_frames_are_quick` fails above 40 ms a frame, to catch a change that makes software drawing slow again; it is run by hand (see [building.md](building.md#tests)).

## The ground

The ground is the level plane at height 0, and it is made of neither bricks nor triangles. One triangle covers the screen, and each pixel works out where its line of sight meets the plane ([render/src/shaders/ground.wgsl](../render/src/shaders/ground.wgsl)), so the ground has no edge and costs the same however far it reaches. It is lit and shadowed as bricks are, and writes its depth, so bricks stand on it and sink into it correctly. Far away it fades into the sky. Seen from beneath, it is drawn about two thirds see-through, so that what stands on it shows from below. The grid on it fades out where its lines would be closer than two pixels.

What the bricks' shader and the ground's share (the frame's settings, the shadow map, the lights and the tone curve) is in [render/src/shaders/common.wgsl](../render/src/shaders/common.wgsl), which is put before each of them. On the 1.58 million brick landscape a frame takes 1.76 ms with the ground and 1.54 ms without.

## Marks: rulers and dots

A mark is a line between two points of the scene that is a set number of pixels wide however far away it is. The rulers' lines and ticks are marks, and so are the dots on a form, each a line of no length shaded as a ball ([render/src/shaders/marks.wgsl](../render/src/shaders/marks.wgsl)).

Marks are drawn after the bricks, and the card compares each pixel's depth with the brick already drawn there, as it does to hide one brick behind another. So finding what is hidden costs nothing per brick. A mark is brought half a microbrick towards the eye first, because a ruler lies along its form's face and must not be hidden by it. The rulers' numbers are text drawn with the panel, each tested with one ray.

## Glow, slices and layers

Three more effects travel with each tile's position to the card, in [render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl):

- **The glow** (`Renderer::set_glow`) adds white light to a set's faces, more where a face is seen edge on, so the form is rimmed with light and its own colours still show. `/debug grids` uses it.

- **The slice** (`Renderer::set_slice`) draws the Box Cut tool's planes and the part a click would cut. Each pixel near a plane is coloured red, green or blue for its axis, so the line wraps round the visible surface with no geometry of its own, and the pixels inside the part to be cut are darkened. The places a plane could snap to are drawn as rows of black lines the same way.

- **Layers** (`Renderer::set_layer`) keep two surfaces in one plane from flickering. Such surfaces come out at depths that differ in the last digit, differently at each pixel, as where the three floor triangles of a pyramid on a triangle meet. Each part of a form gets its own layer, which brings it nearer the eye by three hundred-thousandths of its distance: far more than the last digit, and far too little to see, 0.003 of a microbrick at a distance of 100.
