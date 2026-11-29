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

## The graphics card is given faces, grouped by tile and direction

Each face that can be seen becomes one 16-byte record: where its brick's box is, how large it is, which four corners make the face, and its colour. [render/src/tiles.rs](../render/src/tiles.rs) packs it:

```rust
tile.groups[face.side as usize].push([
    at[0] | at[1] << 6 | at[2] << 12 | corners << 18,
    x | y << 16,
    z,
    u32::from_le_bytes(brick.colour),
]);
```

The shader in [render/src/shaders/brick.wgsl](../render/src/shaders/brick.wgsl) draws each record as four points, and each point reads its own corner out of the record.

The records are grouped twice, and each grouping lets a frame skip work:

- **By tile.** A tile is a cube 64 microbricks on a side. A tile outside the view isn't drawn at all, and when the build changes, only the changed tiles are sent again.

- **By direction within a tile.** The faces that look towards low x are stored together, then those towards high x, and so on, with the sloped faces last. A camera above a landscape can see no undersides, so those groups are skipped whole.

Tiles stay on the card until their bricks change, so a frame of a still scene sends nothing.

## A frame

A frame is up to three passes, all in [render/src/renderer.rs](../render/src/renderer.rs), and more only where a material in view needs them (see [Materials](#materials)):

1. **The shadow map**: The scene's depth as the sun sees it, drawn only when the scene changes and Shadows is on in the Graphics menu.

2. **The picture**: Each face lit by a warm sun, a weak blue light from the other side and a little light from everywhere, and darkened where the shadow map says something stands between it and the sun. A dark line round every face shows where one brick ends and the next begins. The line fades out on faces too small to hold it, so that a distant lawn doesn't turn dark.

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

## Materials

Each brick carries its material and the material's intensity to the card: the material rides above the face's size in the record, and the intensity in the colour's alpha byte. The shader gives each material a function of its own in [render/src/shaders/materials.wgsl](../render/src/shaders/materials.wgsl), and the bricks' fragment shader only picks the function by the face's material. A face has one material, so every pixel of it takes the same branch, and plastic pays only for the choice. What every material needs that reads a texture or compares neighbouring pixels, the shadow map and the line round a face, is worked out before the choice. Read inside the branches, they made a frame three times as long on Windows' software renderer, though no pixel took another branch. That renderer also paid for a branch no pixel took: a case for metal made every frame a third longer, so the bricks' pass draws metal as plastic, and the reflections' pass draws over every metal pixel (see below).

What a material needs beyond its own colours is written once, in the table `LOOKS` in [core/src/brick.rs](../core/src/brick.rs): whether it is lit, whether it mirrors what is round it, and so on. The renderer asks that table and never names a material. Each tile notes the materials of its faces when it is made, and each set notes those of its tiles. So a frame knows which passes it needs without looking at a brick, and a scene with none of those materials skips even that look. Glass and Translucent Plastic are drawn as plastic for now.

### Glow

A glowing brick gives its own light, as a neon tube does. Its faces show their own colour at their own brightness whatever light falls on them: the sun, the sky and shadows leave them as they are, and so does the dark line round each face. A glowing form reads as one flat bright shape. This is how the game draws it at every slider setting, 0 included: screenshots of a white sphere in the game show a flat pale grey at 0 and flat white at 5.

The slider sets the light the face gives, as a share of its colour: 0.5 at 0, doubling every one and a half steps, so 5 at 5 and 50 at 10. White then shows as 206 of 255 at 0, as in the game. The tone curve that brings light into what a screen shows is applied to the brightest of the three channels, and the colour is scaled by it, so a colour keeps its hue as it brightens. Applied to each channel apart, as for lit faces, it turned a bright blue cyan.

The game also spreads a glowing brick's light round it as a soft halo, and casts its light on the bricks near it. Both are left out of the editor's view on purpose, as [scope.md](scope.md) explains.

### Metallic

Metal in the game is Unreal Engine's: a material whose metallic input is 1 has no colour of its own under its reflection, and its colour tints what it reflects ([Unreal's page on physically based materials](https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine)). So a metal face shows what it mirrors, tinted by its colour, plus the sun's highlight on it. A white metal brick is silver: its reflectance is held to silver's, 0.97, 0.96 and 0.92 of red, green and blue, from the table on that page, so it comes out a little warm. A reflectance of 1 made it a perfect mirror the colour of the sky.

The slider is Reflectivity, and in the game it runs the other way from its name: 0 is a mirror and 10 does not reflect at all. The editor takes it as Unreal's roughness, from 0 at 0 to 1 at 10. At 10 a metal brick mirrors no picture. It shows only the blurred light of the sky and the ground round it, and a wide, dim highlight where the sun is, as rough metal does.

How much light a face reflects is worked out as Unreal works it out: the sun's highlight by the microfacet model of Brian Karis, ["Real Shading in Unreal Engine 4"](https://blog.selfshadow.com/publications/s2013-shading-course/karis/s2013_pbs_epic_notes_v2.pdf), and the light from all round by his fit of its "split sum" for phones ([Physically Based Shading on Mobile](https://www.unrealengine.com/en-US/blog/physically-based-shading-on-mobile)). Both are functions in [materials.wgsl](../render/src/shaders/materials.wgsl), `specular` and `reflectance`, with `fresnel` beside them, and glass can share them.

What a face mirrors comes from two places:

- **What is on the screen**, by screen-space reflections, as the game draws them ([render/src/ssr.rs](../render/src/ssr.rs), [render/src/shaders/ssr.wgsl](../render/src/shaders/ssr.wgsl)). The picture of everything else is already drawn, with its depth. So each pixel of a metal face follows its mirror ray across the picture in steps, and where the ray first passes just behind what the picture shows, it has hit that. The steps follow the method of Morgan McGuire and Michael Mara, ["Efficient GPU Screen-Space Ray Tracing"](https://jcgt.org/published/0003/04/04/) (2014): evenly along the ray's line on the screen, cut where the line leaves the picture, with the distance worked out from one over the distance at each step. A ray takes at most 48 steps on a card and 16 on the processor, and stops at its first hit.

- **What is off the screen**, where a ray leaves the picture or meets nothing: `environment` in materials.wgsl, worked out with no texture. It is a sky pale at the horizon and deep blue overhead, and ground below the horizon that darkens downwards. The view's own sky is one colour, and a mirror of one colour showed every face turned up alike, like a clear glass ball. The game's metal sphere shows each face a different brightness.

The reflections cost a frame only when a metal brick is in view, in two passes after the picture, which draw only the metal faces. Every other face is moved behind the eye at its corners, so it reaches no pixel:

1. The rays are followed at half the picture's size each way, a quarter of its pixels, and none for a face at 10.

2. The picture is copied into the window, and the metal faces are drawn over it at full size. Each pixel blends the four traced pixels nearest it with four plain reads. A filtered read of a texture costs Windows' software renderer ten times as much: a metal sphere filling the view took 160 ms a frame there with one, and 29 ms without.

Neither pass has a depth buffer of its own: each pixel compares its own depth with the picture's, read as a texture. OpenGL can't read a texture that is the depth buffer of the same pass, even one only read (wgpu's `READ_ONLY_DEPTH_STENCIL`), so the comparison is done by hand everywhere. The picture's depth is made readable only once a metal brick has been in view. What is seen through and the marks, such as the rulers, are then drawn after these passes, in a pass of their own, so that the reflections never cover them.

### Hologram

A hologram in the game is light in the shape of the form, seen through: whitish, its far side showing through its near side, with level bands of light of different widths moving up and down it, and its brick edges faint. The slider is Opaqueness: 0 is the faintest and 10 the most opaque.

The bands are worked out in the shader from the height of each point in the world and the time, with no texture (`bands` in [materials.wgsl](../render/src/shaders/materials.wgsl)). Three sets of stripes, of different spacing and speed, some moving up and one down, cross into stripes of every width. The stripes are level in the world, so they run unbroken round the form from face to face and brick to brick, as rings round a sphere, however the form is turned. That is the plain reading of "waves going up and down the brick". A stripe's edge is smoothed over the height one pixel spans there.

A hologram is drawn after everything solid, blended over it by how opaque it is, by the bricks' shader's `see_through_fragment`. That is the one way into the picture for every material seen through; glass is to take it too. Both sides of each face are drawn, so that the far side shows. It writes no depth, so what is behind it is still drawn and shows through, and it casts no shadow. Its faces are not sorted from far to near yet, which a hologram's whitish light hides well; the sorting is glass's work.

Behind a hologram, the sides of solid bricks are not hidden: [core/src/faces.rs](../core/src/faces.rs) lets a brick of a material that is always seen through hide only the sides of bricks of its own material. So one hologram form shows its surface and not the walls between its bricks.

The stripes move, so a frame is drawn now and then while a hologram is in view: 30 times a second on a graphics card, smooth enough for stripes that drift a few microbricks a second and half the work of a 60 Hz screen, and 15 times a second on the processor. With no hologram in view the editor draws a frame only when something changes, as before. Each set of stripes passes a point a whole number of times a minute, so the time can start again from 0 each minute with no jump (`MOVES_EVERY` in [render/src/renderer.rs](../render/src/renderer.rs)). A picture drawn with no window is drawn at time 0, so that it is the same each time; `--time` in the development version draws it at another.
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
