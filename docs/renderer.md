# How the renderer draws

The renderer draws every brick of a build many times a second, and this page explains how it stays fast with over a million bricks. It is for the curious and for contributors; using the editor needs none of it. The code is in [render/](../render/).

The idea behind it: most of what a large build's bricks are made of can never be seen. A brick buried in a hill shows nothing, and a brick in a flat lawn shows only its top. So the renderer works out once which sides of each brick can be seen, sends only those to the graphics card, and sends them again only when the build changes.

One renderer serves the desktop window, the web page and hidden mode. It is written against [wgpu](https://wgpu.rs/), a Rust library that speaks each system's own graphics interface, and uses only what all of them offer.

## A brick's faces are corners of its box

Each brick is a box with one of nine shapes ([pipeline.md](pipeline.md#the-bricks) pictures them). [core/src/brick/shape.rs](../core/src/brick/shape.rs) describes a shape by which of its box's eight corners it keeps, one bit for each corner. A cube keeps all eight, and a ramp keeps six: it lacks the two corners along one top edge.

Every flat face of every shape then has its points on corners of the box. So a face can be stored as four corner numbers, and the renderer needs no separate mesh for each shape.

## Hidden sides are found once

A side of a brick is hidden when solid neighbours cover all of it. [core/src/brick/faces.rs](../core/src/brick/faces.rs) finds this for every brick when the build changes, and gives each brick seven bits: one for each side of its box, and one for its sloped faces, which always count as seen.

It works on rectangles, not cells. A brick's side is a rectangle in the plane it lies in, and so is each neighbour's side that faces it there. The side is hidden if the neighbours' rectangles cover all of it between them. For example, a cube standing on a floor has its underside hidden, because the floor's top covers it. Since nothing is counted cell by cell, a brick thousands of microbricks across costs no more than a small one. An earlier version marked every covered cell, and took 16 seconds for a sphere 4,000 across; this takes 0.3.

To find a side's neighbours quickly, each plane's rectangles are kept in square buckets, so a side looks only in the buckets it touches. The six directions share no data, so they run on six threads. On a landscape of 1.58 million bricks this takes about 0.1 seconds.

A side seen through, of Glass, Translucent Plastic or Hologram (here all called glass), is worked out further, so that a form of glass is drawn as one shell (see [Seen through](#seen-through-glass-translucent-plastic-and-hologram)). What touches it may cover only part of it, and may be triangles: the triangular side of a ramp or a tetrahedron is half of its box's side, cut along a diagonal. The part of the glass side that nothing touches is then found by cutting the side's rectangle along every edge of what touches it, until each piece is wholly covered, wholly open, or cut in half along its own diagonal. For example, a square side with a ramp's triangle against half of it keeps the other half, a triangle. Each part that is left is drawn as a face of a box one microbrick deep, so the card is given it in the same 16-byte record as any face, and the shader draws it as any face. A scene with no glass skips all of this, and takes as long as before. The generated landscape (`--scene synthetic`) is the hardest case, 1.6 million bricks in columns one microbrick wide: its sides take about 0.7 seconds to find, and with its turf made glass, finding the parts adds about 0.3.

## The graphics card is given faces, grouped by tile and direction

Each face that can be seen becomes one 16-byte record: where its brick's box is in its tile, how large it is, which four corners make the face, its material and its colour. Places and sizes are in cells, half a microbrick, the unit the game places bricks in (see [editor.md](editor.md#places-in-half-microbricks)). [render/src/scene/tiles.rs](../render/src/scene/tiles.rs) packs it:

```rust
self.groups[side as usize + through as usize * GROUPS].push([
    at[0] | at[1] << 7 | at[2] << 14 | (brick.material as u32) << 21,
    x | y << 16,
    z | corners << 16,
    u32::from_le_bytes(brick.colour),
]);
```

The place in the tile takes 7 bits an axis, up to 127 cells, and each size 16 bits.

The material is the brick's place in the game's list of materials, such as 1 for Glass. The colour's last byte, its alpha, holds the material's intensity, the 0 to 10 of its slider in the panel: 255 is 0 and 0 is 10. The shader reads both once for each face, in `intensity_of`.

The shader in [render/src/shaders/scene/brick.wgsl](../render/src/shaders/scene/brick.wgsl) draws each record as four points, and each point reads its own corner out of the record.

The records are grouped twice, and each grouping lets a frame skip work:

- **By tile.** A tile is a cube 128 cells on a side, which is 64 microbricks, the most that 7 bits a place allow. A tile outside the view isn't drawn at all, and when the build changes, only the changed tiles are sent again.

- **By direction within a tile.** The faces that look towards low x are stored together, then those towards high x, and so on, with the sloped faces last. A camera above a landscape can see no undersides, so those groups are skipped whole.

A tile's faces seen through, of Glass, Translucent Plastic and Hologram, come after its solid ones, in groups of their own by the same directions, because they are drawn after every solid face, in a pass of their own (see [Seen through](#seen-through-glass-translucent-plastic-and-hologram)).

Tiles stay on the card until their bricks change, so a frame of a still scene sends nothing.

## A frame

A frame is up to four steps, all in [render/src/scene/mod.rs](../render/src/scene/mod.rs), and more only where a material in view needs them (see [Materials](#materials)):

1. **The shadow map**: The scene's depth as the sun sees it, drawn only when the scene changes and Shadows is on in the Graphics menu.

2. **The ambient occlusion**, when it is on in the Graphics menu: how much of the sky each point sees, worked out at half size in three passes (see [Ambient occlusion](#ambient-occlusion)).

3. **The picture**: Each face lit by a warm sun and by the sky and the ground round the build (see [Light from round the build](#light-from-round-the-build)), and darkened where the shadow map says something stands between it and the sun. A dark line round every face shows where one brick ends and the next begins. The line fades out on faces too small to hold it, so that a distant lawn doesn't turn dark. The solid faces are drawn first, then the ground, then the faces seen through, into pictures of their own that are laid over the rest.

4. **The stretch**, only when the Graphics menu's Render Resolution is under 100%: the smaller picture is stretched over the view ([render/src/shaders/scene/copy.wgsl](../render/src/shaders/scene/copy.wgsl), which also copies the picture back after the reflections). The picture is that percentage of the view each way, rounded up, and each pixel of the view shows the pixel of the picture it falls in, with no blur: a filtered read cost Windows' software renderer about 120 ms a frame. At 50% and 25% each pixel of the picture fills an equal square of the view; at a percentage that doesn't divide 100, such as 75%, some fill one more row or column than their neighbours. At 100% there is no stretch: the picture is drawn straight into the view, and costs nothing more. A change of Render Resolution alone makes again only the stretch's two small pipelines and the pictures drawn into, not every pipeline, since its slider changes it at every step it is dragged across.

The Graphics menu's Anti-Aliasing sets how many samples each pixel is drawn with. They are averaged, which smooths the edges of bricks.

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

Each brick carries its material and the material's intensity to the card: the material rides above the face's size in the record, and the intensity in the colour's alpha byte. The shader gives each material a function of its own in [render/src/shaders/scene/materials.wgsl](../render/src/shaders/scene/materials.wgsl), and each function gives the same two things: the face's colour and how opaque it is. The bricks' fragment shaders only pick the function by the face's material. A face has one material, so every pixel of it takes the same branch, and plastic pays only for the choice. What every material needs that reads a texture or compares neighbouring pixels, the shadow map and the line round a face, is worked out once before the choice (`lighting` in [render/src/shaders/scene/brick.wgsl](../render/src/shaders/scene/brick.wgsl)). Read inside the branches, they made a frame three times as long on Windows' software renderer, though no pixel took another branch, and a second read of the shadow map for glass's highlight cost that renderer 30 ms a frame. That renderer also paid for a branch no pixel took: a case for metal made every frame a third longer, so the bricks' pass draws metal as plastic, and the reflections' pass draws over every metal pixel (see below).

What a material needs beyond its own colours is written once, in the table `LOOKS` in [core/src/brick/mod.rs](../core/src/brick/mod.rs): when bricks of it are seen through, whether it mirrors what is round it, and whether its look moves. The renderer and the hiding of sides ask that table and never name a material. Each tile notes the materials of its faces when it is made, and each set notes those of its tiles. So a frame knows which passes it needs without looking at a brick, and a scene with none of those materials skips even that look.

### Light from round the build

Every lit face takes two kinds of light: the sun's, which casts shadows, and the light of the sky and the ground round the build, which reaches the faces the sun does not. Both are in [common.wgsl](../render/src/shaders/common.wgsl). The surroundings are one function, `environment`, the same that metal mirrors where its reflection leaves the screen: a sky pale at the horizon and deep blue overhead, and ground below the horizon that darkens downwards. Plastic, glass, metal and the ground all take their light from it.

How much light the surroundings shed on a matt face depends on which way the face looks. A face looking up sees the whole sky, a face looking down sees only the ground, and a face looking sideways sees half of each. The light on a face is the sum of the light from every direction it can see, each weighted by the cosine of its angle from the face's normal. That sum is worked out once, as the method of Ravi Ramamoorthi and Pat Hanrahan does for any surroundings ([An Efficient Representation for Irradiance Environment Maps](https://graphics.stanford.edu/papers/envmap/), 2001). The surroundings are written as a sum of three simple curves of a direction's height $`t`$, from $`-1`$ straight down to $`1`$ straight up: the Legendre polynomials $`1`$, $`t`$ and $`(3t^2 - 1)/2`$. A face lets through all of the first, two thirds of the second and a quarter of the third, so the light on a face looking at height $`z`$ is

```math
E(z) = \tfrac{1}{2} I_0 + I_1 z + \tfrac{5}{8} I_2 \cdot \tfrac{3z^2 - 1}{2}
```

where $`I_0`$, $`I_1`$ and $`I_2`$ are the integrals of the surroundings against the three curves. In words: a constant, plus a part that grows the more the face looks up, plus a small part that bends the curve. Ramamoorthi and Hanrahan found these three terms within a few percent of the exact light for any surroundings, and for a face looking straight up here they are within 3%. The integrals are worked out from the colours of `environment` by the shader's compiler, as constants (`irradiance`), so the light and what a mirror shows cannot drift apart. A frame pays for a few multiplications a pixel; on Windows' software renderer frames took as long as before.

The light is less blue than the surroundings it comes from. All of their blue made a white sphere's shaded side and the ground in shadow deep blue, because the sky overhead is a deep blue for mirrors to show which way they face. The light keeps a third of it (`sky_light`), so a face looking up is lit 1.6 times as blue as red, as the old editor's blue fill light lit it. Its strength makes a face that looks sideways as bright as the old editor's light from everywhere made it. A face looking down, which sees only the ground, has about two fifths of the light of a face looking sideways; it is darker, and not black (the test `the_sky_lights_every_face_and_an_underside_is_not_black` in [render/tests/materials.rs](../render/tests/materials.rs)).

The light a rough metal face reflects, which is blurred into the average of the half of the world it faces, is the same sum with all its blue (`irradiance`), so that it matches what a smooth metal face mirrors.
### Ambient occlusion

Where two surfaces meet, each hides part of the sky from the other: the floor round the foot of a brick sees less sky than open floor, and so does the inside corner of a wall. Ambient occlusion darkens the light from round the build there, and only that light. The sun's light is shadowed by the shadow map already, and a glowing brick is lit by nothing. It is a setting in the Graphics menu, on by default on a graphics card and off on the processor.

The method is ground-truth ambient occlusion, GTAO, by Jorge Jimenez and others ([Practical Real-Time Strategies for Accurate Indirect Occlusion](https://www.activision.com/cdn/research/Practical_Real_Time_Strategies_for_Accurate_Indirect_Occlusion_NEW%20VERSION_COLOR.pdf), 2016), in [render/src/shaders/effects/occlusion.wgsl](../render/src/shaders/effects/occlusion.wgsl) and [render/src/effects/occlusion.rs](../render/src/effects/occlusion.rs). For each pixel, a few slices are cut through the point, each a plane that holds the line from the point to the eye. In each slice the depth of the picture is read in steps on either side of the point, out to 8 microbricks in the world, about a brick and a half. The highest point found on each side is the horizon on that side, and what lies between the two horizons is open sky. The light that open sky sheds on the face is worked out exactly by the paper's integral, and the slices' shares are averaged.

It is worked out before the picture, in three passes at half the scene's size each way, a quarter of its pixels:

1. The solid faces and the ground are drawn with only their depth and their normals.

2. The occlusion is worked out from those, two slices a pixel and six steps on each side. Neighbouring pixels turn their slices by a quarter of the angle between them, in squares of four.

3. Each pixel is averaged with the fifteen round it that lie on the same surface, so that every point takes eight slices.

The picture's pass then reads it (`open_at` in [common.wgsl](../render/src/shaders/common.wgsl)), blending the four texels round each pixel that lie on the same surface as the pixel, so that a brick's shade does not spill onto the floor seen past its edge. Working it out afterwards, over the finished picture, would have darkened the sun's light and glowing bricks too, or needed the two kinds of light kept in two pictures. Faces seen through are not in it and do not read it.

A level floor of many bricks shows no seams: nothing at a join between two bricks rises above the floor, so the floor is lit exactly as without occlusion (the test `a_flat_floor_of_many_bricks_and_the_ground_are_evenly_open` in [render/tests/occlusion.rs](../render/tests/occlusion.rs)). Three things made that so. The normals are kept as half floats, since in eight bits a level face leaned by a 256th. Each step reads the face at the pixel it lands in and takes the point where the line of sight meets that face's plane, since the pixel's middle lies off the slice by up to half a pixel. And the light is taken as a share of what the same slices find with nothing round the point, which a few slices do not quite give as 1. The ground far off, seen nearly edge on, can still come out a level of 255 darker in places.

Median frames at 1600 by 900, in hidden mode:

| Scene | Card, off | Card, on | WARP, off | WARP, on |
|---|---|---|---|---|
| Generated landscape, 1,600,000 bricks | 1.97 ms | 3.41 ms | | |
| Generated landscape, 200,000 bricks | | | 52 ms | 172 ms |
| Sphere 40 across | 0.40 ms | 0.67 ms | 13 ms | 69 ms |

On the card most of the cost of a large scene is drawing its faces a second time, for their depth and normals; the occlusion itself costs about 0.3 ms. On the processor it costs every pixel, so it is off there unless asked for.
### Soft shadows

The sun is not a point, so a shadow is sharp where it falls near what casts it and softer farther away: the edge of a tower's shadow is crisp at its foot and blurred at its tip. Soft shadows draw this, as the method of Randima Fernando does ([Percentage-Closer Soft Shadows](https://developer.download.nvidia.com/shaderlibrary/docs/shadow_PCSS.pdf), NVIDIA, 2005). It is the Graphics menu's Shadows set to Soft; Hard leaves the shadow map read as before, and None draws no shadows.

For each point, the shadow map is first searched round the point, at 8 points of a disc, for what stands between the point and the sun. The average distance of what is found, towards the sun, says how wide the soft edge is there:

```math
w = 2 \tan(\alpha) \, d
```

In words: the edge is as wide as the sun's angular width times the distance $`d`$ from what casts the shadow. Then the map is compared with the point at 16 points of a disc that wide, each blended over four texels as a plain shadow is, and the share of them in the sun is how much of the sun reaches the point. The disc's points are spread by the golden angle ([Vogel, 1979](https://doi.org/10.1016/0025-5564(79)90080-4)) and are the same at every pixel: turned from pixel to pixel, they made a grain that showed as specks along every soft edge. Where the search finds nothing in the way, or nothing but, the point is far from any edge, and it takes the plain shadow without the blend. The code is `soft_sunlight` in [common.wgsl](../render/src/shaders/common.wgsl).

The sun spans 0.53°, and Unreal's directional light is that wide unless it is set otherwise. Then a shadow 25 microbricks from what casts it is a quarter of a microbrick soft, finer than the shadow map's texels, which are a third of a microbrick on a large build. So the editor takes the sun as four times as wide, 2.1°, as through a little haze. On the ground under a tower 200 high, the edge of its shadow is 1.1 microbricks wide 20 microbricks from its foot and 3.7 wide 130 from it, where the plain shadow's edge is under a tenth of a microbrick at both (the test `a_shadow_is_softer_farther_from_what_casts_it` in [render/tests/shadows.rs](../render/tests/shadows.rs)).

Soft shadows are an override as Shadows are (`soft_shadows` in [common.wgsl](../render/src/shaders/common.wgsl)), so with them off the shader is the one before, and its pictures are the same to the byte. Median frames at 1600 by 900 on an RTX 4060 Ti, with ambient occlusion on:

| Scene | Off | On |
|---|---|---|
| Generated landscape, 1,600,000 bricks | 3.4 ms | 5.5 ms |
| Sphere 40 across | 0.67 ms | 1.04 ms |

The landscape costs the most because its turf of small bricks is nearly all near the edge of some shadow. On Windows' software renderer Shadows are None unless chosen, and on every software renderer they are not Soft unless chosen (see [Drawing on the processor](#drawing-on-the-processor)).
### Plastic

Plastic is lit as Unreal Engine lights a material it is given no settings for, since the game is made with Unreal: a dielectric whose Specular is 0.5 and whose Roughness is 0.5 ([Unreal's page on physically based materials](https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine)). A dielectric is a material that does not conduct, such as plastic or glass. Its light has two parts. The light that enters it is scattered by its colour and comes out every way, which is what gives a red brick its red. A little of the light is reflected at its surface before it enters, and that part is not coloured. Unreal takes a Specular of 0.5 as 4% reflected seen square on, the share for a refractive index of 1.5, as most plastics have. Seen more edge on, the surface reflects more, by Schlick's curve (see [Glass](#seen-through-glass-translucent-plastic-and-hologram)).

The reflected part is the sun's highlight and a soft reflection of what is round the brick. The highlight is the same `specular` that lights metal and glass (see [Metallic](#metallic)). A roughness of 0.5 spreads it into a broad, soft sheen over the part of a form that faces between the sun and the eye. A smoother surface would give a small bright spot that looks wet or varnished, and a rougher one hardly any sheen at all. What is round the brick is the `environment` that metal mirrors, blurred by the roughness, as `surroundings` in [materials.wgsl](../render/src/shaders/scene/materials.wgsl). It is taken as grey, at the brightness of the sky and ground it shows. Reflected in its own deep blue, it turned the sunlit top of a red brick pink: its blue rose from 46 to 75 of 255 while its red stayed.

The colour keeps only the light that the surface did not reflect, so a face's sheen does not wash its colour out. Seen from the sun's side, as a face the sun lights is mostly seen, the middle of a face is within six levels of 255 of the same face drawn matt, in each channel, for 64 paints across the range (the test `plastic_facing_the_sun_keeps_its_colour` in [render/tests/materials.rs](../render/tests/materials.rs)). The dark line round each face darkens the sheen with the rest, so the edges of bricks stay dark lines. Glass and Translucent Plastic are dielectrics too, and take their light from the same function, `dielectric`.

On a graphics card the sheen cost nothing that could be measured: the generated landscape took 2.0 ms a frame before and after. On Windows' software renderer it made a cube filling the view take 17 ms a frame where it took 11, and the 200,000 brick landscape 62 ms where it took 55. So the sheen is a setting in the Graphics menu, Shiny Plastic, on by default on a graphics card and off on the software renderers, where plastic is then drawn matt, as before. Off, the sheen is left out of the compiled shader by an override, `sheen` in [common.wgsl](../render/src/shaders/common.wgsl).
### Seen through: Glass, Translucent Plastic and Hologram

A brick of Glass or Translucent Plastic is seen through by its Transparency, the 0 to 10 of its slider; at 0 it is a solid brick. A hologram is always seen through, and its slider says how opaque it is. All three are drawn one way. Every solid face is drawn first, and writes its depth. One face seen through, laid over what is behind it, gives

```math
\mathrm{picture} = \mathrm{opacity} \times \mathrm{face} + (1 - \mathrm{opacity}) \times \mathrm{picture}
```

In words: a face half opaque leaves half of what was behind it. The faces seen through are tested against the solid faces' depth, so a wall in front of a pane hides it, but they write no depth of their own, so a pane hides nothing behind it.

Laying faces over one another this way gives the right picture only from the back forwards, and the card draws a tile's faces in the order of its buffer. The editor once sorted the tiles from the farthest to the nearest, as Unreal Engine, which the game is made with, sorts whole objects ([Using Transparency](https://dev.epicgames.com/documentation/unreal-engine/using-transparency-in-unreal-engine-materials)), and drew the faces turned away from the eye before those turned towards it. That was exact for a convex form, and wrong wherever two faces of one tile that face the eye overlap: a glass cube with a quarter cut away showed the far side of its notch over the near one, from some ways.

So the faces seen through are now drawn in any order, by weighted blended order-independent transparency, the method of Morgan McGuire and Louis Bavoil ([Weighted Blended Order-Independent Transparency](https://jcgt.org/published/0002/02/09/), 2013), in [render/src/effects/transparency.rs](../render/src/effects/transparency.rs). Each face is drawn into two pictures of its own, with sums and products that come out the same in any order:

- The sum: its colour adds each face's colour times its opacity times a weight $`w`$, and its alpha multiplies one less each face's opacity, so it ends as the share of what is behind that still shows, $`T = \prod_i (1 - a_i)`$.

- The weights: each face's opacity times its weight, added.

One pass over the screen then lays the faces' average colour over the picture, as opaque as all of them together:

```math
\mathrm{picture} = \frac{\sum_i w_i a_i c_i}{\sum_i w_i a_i} (1 - T) + T \times \mathrm{picture}
```

In words: what is behind shows through by exactly the share every face lets through, and the colour laid over it is the faces' colours averaged, each counted by its opacity and its weight. Where one face covers a pixel, its weight cancels and this is the face laid over the picture as before. Where several do, the order is lost, and the weight stands in for it: a nearer face counts more. The right weight of a face would be one over how much the faces in front of it let through, which only their order could tell. The weight is the cube of the distance to the nearest tile seen through in view over the face's own distance (`weight` in [render/src/shaders/scene/brick.wgsl](../render/src/shaders/scene/brick.wgsl)), so only the ratio of distances counts, whatever the size of the scene: a face twice as far counts an eighth as much. It is held between 1 and 1000 times its opacity, so that the sums stay where a half float is precise, and faces more than about eight times as far as the nearest count alike. The cube was chosen by measuring the pictures against drawing from the back forwards where that was exact, on a glass sphere and on four panes of Translucent Plastic in tiles of their own: the square and the eighth power both differed from it more on the sphere, and the eighth power less on the panes.

Both pictures are blended with one blend state, the colour added and the alpha multiplied, so no card needs to blend two pictures differently in one pass. The sum is RGBA in half floats and the weights one half float, formats WebGPU promises every card can draw into, blend and average with 4 samples a pixel; Anti-Aliasing offers more samples only where the card can draw both pictures with them (`Gpu::samples`). Where the picture has several samples a pixel, the two pictures have as many, and are averaged before the pass over the screen reads them. At the edge of a face that covers half a pixel, the averages give it half its opacity, as laying it over each sample did. The two pictures are made the first time a face seen through is in view, and let go once none has been for a few seconds or the window rests: at 1600 by 900 with 8 samples a pixel they take about 130 MB. The pass over the screen works only within the rectangle round the tiles seen through, since each pixel costs a software renderer time.

The method has known limits. Where several faces of different colours overlap, the colour is an average, not the exact layering: four strongly opaque panes in a row show more of the far panes' colours than drawing from the back forwards did. And a face's highlight, brighter than the faces behind it, is averaged with them, so the glints on glass over glass are dimmer. A convex form of one colour, such as a glass sphere, keeps its colour and its opacity exactly; only the light on its near and far sides, which differs, is mixed.

The faces seen through are drawn after the reflections of metal (see [Metallic](#metallic)), and laid over the picture in the pass that draws the marks, before them. So a metal face never covers glass in front of it, as they write no depth metal does not mirror them, and marks are drawn over glass. The code is `Renderer::draw_seen_through` in [render/src/scene/mod.rs](../render/src/scene/mod.rs), and the shader's `see_through_fragment`, which lights a face seen from inside its brick as the side turned to the eye and asks its material for its colour and opacity.

How opaque a face of Glass or Translucent Plastic is follows from its Transparency. Translucent Plastic at 10, its clearest, is still 0.12 opaque, so that a clear pane can be seen. Glass lets through 1.1 times the light Translucent Plastic does at the same Transparency, because the game's Glass is a little clearer, so Glass at 10 is 0.03 opaque. At 0 both let nothing through, and a brick of either at 0 is drawn as a solid brick: it looks as plastic does, hides its neighbours' sides and casts a shadow. The line round each face of glass is drawn more opaque than the rest of the face, so that the panes of a clear form can be told apart.

The two materials also look different, as they do in the game. Both are worked out for each pixel, with no texture and no extra pass:

- Glass is clear and glossy. Where a face mirrors the sun into the eye it shows the sun's highlight, white in its middle. The highlight is Unreal's, the same `specular` that lights metal (see [Metallic](#metallic)), on a smooth surface of roughness 0.4 that reflects 4% seen square on. Seen edge on it reflects more and lets less through, as real glass does: towards the outline of a form it is darker and less clear. How much more follows Schlick's approximation of the Fresnel equations ([Schlick, 1994](https://doi.org/10.1111/1467-8659.1330233)), `fresnel` in materials.wgsl, which metal shares:

  ```math
  R(\theta) = R_0 + (1 - R_0)(1 - \cos\theta)^5
  ```

  In words: a surface seen square on, where $`\theta`$ is 0, reflects $`R_0`$, which is 0.04 for glass, and seen ever more edge on it reflects ever more, all the light at a grazing angle. Seen square on, Glass is as opaque as its Transparency says; only what it reflects beyond $`R_0`$ is added. What it reflects is the sky and the ground round it, in grey, as plastic reflects them (see [Plastic](#plastic)).

- Translucent Plastic is milky. Light is scattered inside it, so it lays a pale haze of its own colour over what is behind it. It has the soft sheen of plastic, under the haze, and not the sharp highlight of glass. The haze is the face's only: the line round each face stays the dark line every brick has.

Nothing seen through casts a shadow: Glass and Translucent Plastic at any Transparency above 0, and Hologram always. The shadow map holds one depth for each of its texels, so a shadow is all or nothing: a pane that lets most of the light through would cast as dark a shadow as a wall, and a hologram is light with no body.

A form seen through is drawn as one shell, as the game draws it: from outside you see its near surface and, through it, the inside of its far surface, and no panes between the bricks it is built of. Where two bricks of one kind touch, of the same material and the same colour and slider, neither side between them is drawn ([core/src/brick/faces.rs](../core/src/brick/faces.rs)). This is one rule for every material seen through, a hologram's too. Where they touch over part of a side, only the rest of that side is drawn, as described in [Hidden sides are found once](#hidden-sides-are-found-once). Without this a sphere of glass 40 across drew 3,086 faces of glass, most of them inside it, and each laid another layer of tint over what was behind, so the sphere looked nearly solid. Now it draws 512, all on its surface.

Two kinds that touch both keep their sides, so a red pane against a blue one shows two panes, one of each. A side seen through against a solid brick is not drawn, but a solid brick's side against glass is, since it is seen through the glass.

The remainder of a side is drawn exactly where it is made of rectangles and of halves of rectangles on the lattice of microbricks. Where two triangles of different sizes or slopes overlap, what is left can have corners between the lattice's points, and there that piece of the side is drawn as it is: a small pane inside the form. Of the forms tried, the sphere, an ellipsoid, the round tube arch and the torus have none; a cone 40 across has 84 such sides, and the panes left inside it are 0.6% of the area of its sides.

WebGPU promises every card what the two pictures need, and wgpu's other backends (Vulkan, DirectX 12, Metal, OpenGL) give it too, so there is nothing to fall back to. Vulkan on a graphics card and WARP were tried.

A scene with nothing seen through costs what it did, and its pictures are the same to the byte. Glass costs for every pixel it covers, once for each face of glass in front of that pixel, since none hides another, and the two pictures and the pass over the screen cost a little more. Median frames at 1600 by 900 with the usual Graphics settings, in hidden mode, before and after the faces were drawn in any order (two runs each):

| Scene | RTX 4060 Ti, before | after | WARP, before | after |
|---|---|---|---|---|
| Sphere 40 across, plastic | 1.08 to 1.10 ms | 1.06 to 1.09 ms | 7 to 10 ms | 9 to 10 ms |
| The same, Glass (`--scene glass:sphere`) | 0.90 ms | 1.09 to 1.11 ms | 10 to 13 ms | 14 to 16 ms |
| Three panes before three cubes (`--scene glass:panes`) | 0.93 ms | 1.12 to 1.13 ms | 12 to 13 ms | 11 ms |
| A glass cube with a notch (`--scene glass:notch`) | 0.92 to 0.96 ms | 1.14 to 1.18 ms | 15 to 16 ms | 18 ms |
| Generated landscape, its top layer Glass, 1,600,000 bricks (200,000 on WARP) | 11 to 12 ms | 11 to 13.5 ms | 184 to 192 ms | 159 to 172 ms |

On the card the two pictures cost about 0.2 ms a frame, most of it clearing and averaging 8 samples a pixel of them. On WARP a small form of glass costs 2 to 5 ms more, and the landscape about a tenth less, as its faces are drawn in one draw a tile, unsorted. Earlier measurements, with other Graphics settings:

| Scene | Card | WARP |
|---|---|---|
| Generated landscape, 1,600,000 bricks | 1.9 to 2.0 ms | |
| The same, its top layer Glass | 5.2 ms | |
| Generated landscape, 200,000 bricks | | 63 to 72 ms |
| The same, its top layer Glass | | 167 to 174 ms |
| Sphere 40 across, plastic | 0.43 to 0.47 ms | 9 to 10 ms |
| The same, Glass (`--scene glass:sphere`) | 0.45 ms | 11 to 15 ms |
| Three panes before three cubes (`--scene glass:panes`) | 0.44 to 0.46 ms | 9 to 12 ms |

Drawing a form of glass as one shell made the glass sphere faster on the card: 0.75 ms a frame when every side between its bricks was drawn, 0.45 ms now. The landscape's turf is glass of 64 shades of green, and neighbours rarely share one, so it keeps nearly all its faces (2,990,604 of 3,005,163) and its frames are as before.

The glass sphere once took WARP 127 ms a frame, and so did the ground with no bricks at all, while the same ground with one small plastic brick took 7 ms. The time went on the ground's read of the shadow map. The ground reads the map at every pixel it covers, to know whether the sun reaches it. On WARP that read made a frame 1600 by 900 about 120 ms longer, some 85 ns for each of its 1.44 million pixels, and a frame 800 by 450 a quarter as much. Shadows are off on DirectX 12 (see below), so the read's result was never used: a number in the frame's settings said so, and the shader returned full sun before reaching the read. WARP made the read all the same. The shadow setting is now a constant fixed when the pipelines are made (an [override](https://www.w3.org/TR/WGSL/#override-decls), `shadows` in [render/src/shaders/common.wgsl](../render/src/shaders/common.wgsl)), and the pipelines are made again when it changes. With shadows off, the read is not in the compiled shader at all, and the glass sphere takes 11 to 15 ms. A hologram sphere takes 14 ms, where it took 126.

The frames with a plastic brick were quick because of a separate fault. The bricks' pipeline reads three groups of bindings and the ground's reads two of them, the first and the third. wgpu's DirectX 12 backend lays a pipeline's bindings out in a list, and the ground's third group sits one place earlier in the list than the bricks' does. When the ground followed a brick in the same pass, wgpu saw the same shadow group bound at the same group number, did not bind it again, and the ground's place for it was left holding the bricks' own buffer of tiles. So the ground read no shadow map, which was quick and wrong. It is why the ground came out shadowed where nothing casts a shadow on DirectX 12. The ground's layout now has the bricks' three groups, the tile buffer unread, so each group is in the same place for both pipelines; the test `the_ground_after_a_brick_is_shadowed_only_in_its_shadow` in [render/tests/picture.rs](../render/tests/picture.rs) draws shadows in software and checks the ground next to a brick is as bright as with no shadows.

### Glow

A glowing brick gives its own light, as a neon tube does. Its faces show their own colour at their own brightness whatever light falls on them: the sun, the sky and shadows leave them as they are, and so does the dark line round each face. A glowing form reads as one flat bright shape. This is how the game draws it at every slider setting, 0 included: screenshots of a white sphere in the game show a flat pale grey at 0 and flat white at 5.

The slider sets the light the face gives, as a share of its colour: 0.5 at 0, doubling every one and a half steps, so 5 at 5 and 50 at 10. White then shows as 206 of 255 at 0, as in the game. The tone curve that brings light into what a screen shows is applied to the brightest of the three channels, and the colour is scaled by it, so a colour keeps its hue as it brightens. Applied to each channel apart, as for lit faces, it turned a bright blue cyan.

The game also spreads a glowing brick's light round it as a soft halo, and casts its light on the bricks near it. Both are left out of the editor's view on purpose, as [scope.md](scope.md) explains.

### Metallic

Metal in the game is Unreal Engine's: a material whose metallic input is 1 has no colour of its own under its reflection, and its colour tints what it reflects ([Unreal's page on physically based materials](https://dev.epicgames.com/documentation/en-us/unreal-engine/physically-based-materials-in-unreal-engine)). So a metal face shows what it mirrors, tinted by its colour, plus the sun's highlight on it. A white metal brick is silver: its reflectance is held to silver's, 0.97, 0.96 and 0.92 of red, green and blue, from the table on that page, so it comes out a little warm. A reflectance of 1 made it a perfect mirror the colour of the sky.

The slider is Reflectivity, and in the game it runs the other way from its name: 0 is a mirror and 10 does not reflect at all. The editor takes it as Unreal's roughness, from 0 at 0 to 1 at 10. At 10 a metal brick mirrors no picture. It shows only the blurred light of the sky and the ground round it, and a wide, dim highlight where the sun is, as rough metal does.

How much light a face reflects is worked out as Unreal works it out: the sun's highlight by the microfacet model of Brian Karis, ["Real Shading in Unreal Engine 4"](https://blog.selfshadow.com/publications/s2013-shading-course/karis/s2013_pbs_epic_notes_v2.pdf), and the light from all round by his fit of its "split sum" for phones ([Physically Based Shading on Mobile](https://www.unrealengine.com/en-US/blog/physically-based-shading-on-mobile)). Both are functions in [materials.wgsl](../render/src/shaders/scene/materials.wgsl), `specular` and `reflectance`, with `fresnel` beside them; Glass's highlight is the same `specular`.

What a face mirrors comes from two places:

- **What is on the screen**, by screen-space reflections, as the game draws them ([render/src/effects/reflection.rs](../render/src/effects/reflection.rs), [render/src/shaders/effects/reflection.wgsl](../render/src/shaders/effects/reflection.wgsl)). The picture of everything solid is already drawn, with its depth. So each pixel of a metal face follows its mirror ray across the picture in steps, and where the ray first passes just behind what the picture shows, it has hit that. The steps follow the method of Morgan McGuire and Michael Mara, ["Efficient GPU Screen-Space Ray Tracing"](https://jcgt.org/published/0003/04/04/) (2014): evenly along the ray's line on the screen, cut where the line leaves the picture, with the distance worked out from one over the distance at each step. A ray takes at most 48 steps on a card and 16 on the processor, and stops at its first hit.

- **What is off the screen**, where a ray leaves the picture or meets nothing: `environment` in [common.wgsl](../render/src/shaders/common.wgsl), worked out with no texture. It is a sky pale at the horizon and deep blue overhead, and ground below the horizon that darkens downwards. The view's own sky is one colour, and a mirror of one colour showed every face turned up alike, like a clear glass ball. The game's metal sphere shows each face a different brightness.

The reflections cost a frame only when a metal brick is in view, in two passes after the picture, which draw only the metal faces. Every other face is moved behind the eye at its corners, so it reaches no pixel:

1. The rays are followed at half the picture's size each way, a quarter of its pixels, and none for a face at 10.

2. The picture is copied into the window, and the metal faces are drawn over it at full size. Each pixel blends the four traced pixels nearest it with four plain reads. A filtered read of a texture costs Windows' software renderer ten times as much: a metal sphere filling the view took 160 ms a frame there with one, and 29 ms without.

Neither pass has a depth buffer of its own: each pixel compares its own depth with the picture's, read as a texture. OpenGL can't read a texture that is the depth buffer of the same pass, even one only read (wgpu's `READ_ONLY_DEPTH_STENCIL`), so the comparison is done by hand everywhere. The picture's depth is made readable only once a metal brick has been in view. What is seen through and the marks, such as the rulers, are then drawn after these passes, in a pass of their own, so that the reflections never cover them.

### Hologram

A hologram in the game is light in the shape of the form, seen through: whitish, its far side showing through its near side, with level bands of light of different widths moving up and down it, and its brick edges faint. The slider is Opaqueness: 0 is the faintest and 10 the most opaque.

The bands are worked out in the shader from the height of each point in the world and the time, with no texture (`bands` in [materials.wgsl](../render/src/shaders/scene/materials.wgsl)). Three sets of stripes, of different spacing and speed, some moving up and one down, cross into bands of every width. The bands are level in the world, so they run unbroken round the form from face to face and brick to brick, as rings round a sphere, however the form is turned. That is the plain reading of "waves going up and down the brick". A band's edge is smoothed over the height one pixel spans there.

A hologram is drawn as glass is (see [Seen through](#seen-through-glass-translucent-plastic-and-hologram)): after everything solid, in any order with the glass, as one shell, writing no depth and casting no shadow. Only its colour and opacity are its own, from `hologram` in materials.wgsl.

The bands move, so frames are drawn while a hologram is in view. With no hologram in view the editor draws a frame only when something changes, as before. [app/src/run/pace.rs](../app/src/run/pace.rs) sets the pace of those frames and the time each one shows.

Motion looks smooth when each frame moves the bands by exactly as long as the frame before it stayed on the screen. A screen shows a new frame only when it refreshes, so a frame stays up for a whole number of refreshes. On a graphics card that waits for the screen (the Graphics menu's Vertical Sync), a frame is drawn at every refresh. The next frame is asked for as soon as one is done, and the card holds it back until the screen has shown the one before, so the screen sets the pace. The time then moves on by the number of refreshes since the frame before, at least one. For example, on a 60 Hz screen each frame moves the bands on by 1/60 of a second, and a frame that comes one refresh late moves them on by 2/60.

Where the card doesn't wait for the screen, frames are drawn on a timer that ticks at the screen's rate, and each frame shows the time of the tick nearest it. On the processor the timer ticks about 15 times a second, a whole number of refreshes apart: a frame of a hologram with the panel took Windows' software renderer 16 ms at 1600 by 900, and 15 frames a second kept 15% of a 16-thread processor busy.

The time is kept to well under a millisecond however long the window stays open, and starts again from 0 each minute with no jump: each set of stripes passes a point a whole number of times a minute (`MOVES_EVERY` in [render/src/scene/mod.rs](../render/src/scene/mod.rs)). A picture drawn with no window is drawn at time 0, so that it is the same each time; `--time` in the development version draws it at another.

The editor used to draw 30 frames a second on a card, on a timer counted from the end of the frame before, with each frame's time read from the clock. Those frames came a little slower than every second refresh of a 60 Hz screen, so most stayed up for two refreshes and some for three, while the bands moved by the same amount each time: that was the stutter. It was measured by drawing the real frame, scene and panel, with no window, against a modelled 60 Hz screen; the table gives the steadiest of three runs. The test `what_moves_moves_by_the_time_each_frame_is_shown` in [pace.rs](../app/src/run/pace.rs) checks the new way.

| Frames on a card, 60 Hz | Frames a second | Spread of the time each frame stays up | Largest gap between the bands' step and the time shown |
|---|---|---|---|
| Before: a timer at 30 a second | 29 | 5.7 ms | 33 ms |
| Now: every refresh | 60 | 0 ms | 0.001 ms |

What each material costs a frame, the median at 1600 by 900 in hidden mode, for the sphere form (`--scene sphere --material <number>:<intensity>`), and for one block of each material on a floor of metal behind a pane of glass (`--scene glass:materials`):

| Scene | RTX 4060 Ti | WARP |
|---|---|---|
| Sphere, Plastic | 0.43 to 0.47 ms | 9 to 10 ms |
| Sphere, Glow at 5 | 0.40 ms | 9.4 ms |
| Sphere, Metallic at 0 | 0.68 ms | 19 ms |
| Sphere, Hologram at 5 | 0.43 ms | 126 ms |
| One block of each material | 0.68 ms | 14 ms |

## Opening the graphics card

[render/src/card/mod.rs](../render/src/card/mod.rs) opens the card through each system's usual interface: [Vulkan](https://docs.vulkan.org/spec/latest/index.html) on Windows and Linux, [Metal](https://developer.apple.com/documentation/metal) on macOS, and WebGPU in a browser. Where that finds no card, Windows is tried again with [DirectX 12](https://learn.microsoft.com/en-us/windows/win32/direct3d12/directx-12-programming-guide), and then with [WARP](https://learn.microsoft.com/en-us/windows/win32/direct3darticles/directx-warp), Windows' own renderer that draws on the processor. On Linux, where Vulkan finds no card but only lavapipe, Mesa's Vulkan driver that draws on the processor (built on [llvmpipe](https://docs.mesa3d.org/drivers/llvmpipe.html)), OpenGL is tried for a card next. That helps a card with no Vulkan driver: older AMD and Intel graphics, older Nvidia cards on the open-source nouveau driver, and many virtual machines. Only then does lavapipe draw. `Gpu::fallbacks` says what was given up on the way, and the editor shows that as a warning.

OpenGL can't see one picture both as sRGB and as plain bytes, which the panel and the form thumbnails use to save work. There, the panel draws through the sRGB view, and each thumbnail is drawn into a picture of its own and copied across (`Gpu::views_both_ways`).

Only Vulkan and DirectX 12 are built into the Windows program, and only Vulkan and OpenGL into the Linux one. DirectX 12 adds about 0.9 MB, and isn't tried where Vulkan works, since a window opened through it took longer. OpenGL also adds about 0.9 MB: wgpu's OpenGL code and two crates, `glow` and `khronos-egl`. The OpenGL driver itself is the system's own, loaded as the card is opened, so the system's updates keep it patched.

The Graphics menu's Anti-Aliasing offers only the sample counts the card can draw (`Gpu::samples`). WebGPU promises every card 1 and 4 samples, and holds a device to that unless it is opened with [`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html#associatedconstant.TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES), which lets it use what its own card can do. So the device is opened with that feature wherever the card has it, and `Gpu::samples` reads the features the device was opened with. Before it did, Windows' software renderer once offered 8 samples that the device hadn't been opened for, and the program stopped at its first frame. The test `every_sample_count_offered_can_be_drawn` now draws with every count offered, on the card and on WARP. What is best ([render/src/graphics.rs](../render/src/graphics.rs), `Allowed::best`) is 8 samples on a graphics card of its own, 4 on graphics built into the processor, or in each case the most under that which the card can draw, and 1 on the processor.

## When the graphics card fails

Once the card is open, it can still fail: its driver can be reset or updated, which loses the device, or it can run out of memory. wgpu reports such an error to a handler on the device, and its own handler stops the program, which would lose the user's unsaved work. So [render/src/card/faults.rs](../render/src/card/faults.rs) gives every device a handler that keeps the error instead, and the editor reads what was kept before each frame ([app/src/run/shell.rs](../app/src/run/shell.rs), `faults`).

- **The device is lost.** The window opens the card again and makes again only what was on the lost card: the renderer, the window's surface, and the panel's textures, among them the letters and the pictures of the forms in the panel's list. Everything else is kept, so the window shows what it showed before: the forms and their undo history, the camera, the panel with its open menus, its notices and a file still being opened or saved with its bar. A notice says what happened. `Shell::reopen` in [app/src/run/shell.rs](../app/src/run/shell.rs) does this, and the test `a_reopened_card_shows_what_was_shown` there checks that a picture drawn on the new card is the same as one drawn on the old. If no card opens, the program ends with the reason, as it does when none opens at first. Hidden mode has nothing else to draw with, so it stops, or refuses each picture the MCP server is asked for.

- **The card runs out of memory.** A set of bricks the card had no room for is not given to it at all: [render/src/scene/mod.rs](../render/src/scene/mod.rs) makes a set's buffers inside an error scope for running out of memory, and on that error takes the set away. A set whose buffers failed would make every later frame fail with it, the panel's included; without it, everything else goes on being drawn. A notice says so, with what to do.

- **The card refuses a call.** That is a fault in the program, so it is written to the log, with the card's description of it, and the editor goes on.

Each fault is said once, however often it repeats. Buffers are filled the way wgpu's own `create_buffer_init` fills them, mapped as they are made, but that function stops the program where the mapping fails, as it does on a lost device; `filled` in [render/src/card/mod.rs](../render/src/card/mod.rs) leaves such a buffer empty instead. The tests `a_refused_call_is_kept_and_does_not_panic` and `a_lost_card_is_said_and_drawing_with_it_does_not_panic` in [render/tests/renderer.rs](../render/tests/renderer.rs) check the first and the last. Running out of memory can't be brought about in a test without filling the card.

## Drawing on the processor

On WARP or lavapipe every pixel costs the processor time, so what is best there keeps each frame short:

- **One sample a pixel.** One cube on WARP took 50 ms a frame at 1600 by 900 with four samples, and 11 ms with one. The edges of bricks are then jagged, and the warning says so.

- **The view at full size.** Drawing it half as large each way saves only about 6 ms more, too little for how much coarser it looks. Render Resolution still offers smaller sizes, down to 25%, for a slower processor.

- **No ambient occlusion.** It makes a frame of a sphere 40 across take 69 ms where it took 13; it can be ticked in the Graphics menu all the same.

- **No shadows unless they are chosen.** Every face, and the ground, then reads the shadow map: at 1600 by 900, the 200,000 brick landscape takes WARP 82 ms a frame with shadows and 51 ms without, and a sphere 40 across 13 ms with and 9 without. Mesa's lavapipe reads the same map in the same shader more quickly, 5 ms without shadows and 5 to 7 with for the sphere, so on Linux shadows stay on.

  Shadows on WARP once cost far more: the sphere took 162 ms a frame with them. The time went on WARP's comparison sampler, which compares a depth with four texels of the map and blends the four, and which the shader called for every pixel (`textureSampleCompareLevel`). A trace of WARP in Windows Performance Analyzer put nearly 90% of the time in the code WARP compiles from the shader, and a shadow map a sixteenth the size (1024 texels a side) was no quicker, nor was a sampler that compares one texel with no blending. The shader now reads the four texels itself with `textureLoad`, compares each and blends them as the sampler did (`lit_share` in [common.wgsl](../render/src/shaders/common.wgsl)), which took the sphere's frame from 162 ms to 13. Pictures are within 1 level of 255 of the sampler's, in under 500 pixels of 1.44 million, on a graphics card and on WARP, and a card draws them as quickly: the landscape with soft shadows and ambient occlusion takes 5.5 ms a frame, where it took 6.0. egui's shader reads its textures the same way for the same reason (see below).

  Shadows were once held back on DirectX 12 altogether, because the ground came out shadowed where nothing casts a shadow, the binding fault above. With it fixed, a graphics card through DirectX 12 (an RTX 4060 Ti, opened through DirectX 12 in place of Vulkan) drew five scenes within 2 levels of 255 of Vulkan's pictures, 7 for glass, and 12 pixels of 1.44 million more than 8 apart in the landscape, at the same speed: 1.1 ms a frame for the sphere and 6.8 to 7.1 ms for the 1.6 million brick landscape, against Vulkan's 1.1 and 6.2. So Shadows is offered on every card.

The panel, which the egui library draws, was once slower on WARP than the scene. Three choices make it quick, and none costs a graphics card anything:

- **The panel draws through a plain view of the frame.** The scene's colours are worked out in linear light and turned into sRGB as they are stored. egui's colours are sRGB already, so the panel is stored as it is, which is the setup egui is written for. The two views are `Views` in [app/src/run/shell.rs](../app/src/run/shell.rs).

- **egui reads its textures itself.** With egui's `predictable_texture_filtering`, its shader reads and blends the four texels it needs with `textureLoad`, where the card's sampler took WARP 40 ms a frame for the panel.

- **The panel's triangles are sent only when they change.** Each byte sent to the card cost WARP about 100 ns, 17 ms a frame for the panel, so the triangles are compared with those sent last. The panel's frame time is updated only twice a second, so that the panel stays the same while the camera moves.

On WARP at 1600 by 900, a frame with the panel and one cube took 71 ms at half size before these changes, and takes 15 ms at full size now; on an RTX 4060 Ti it takes 0.7 ms. The scene alone on WARP takes 7 to 11 ms a frame at full size. The test `software_frames_are_quick` fails above 40 ms a frame, to catch a change that makes software drawing slow again; it is run by hand (see [building.md](building.md#tests)).

## The ground

The ground is the level plane at height 0, and it is made of neither bricks nor triangles. One triangle covers the screen, and each pixel works out where its line of sight meets the plane ([render/src/shaders/scene/ground.wgsl](../render/src/shaders/scene/ground.wgsl)), so the ground has no edge and costs the same however far it reaches. It is lit and shadowed as bricks are, and writes its depth, so bricks stand on it and sink into it correctly. Far away it fades into the sky. Seen from beneath, it is drawn about two thirds see-through, so that what stands on it shows from below. The grid on it fades out where its lines would be closer than two pixels.

What the bricks' shader, the ground's and the marks' share (the frame's settings, the shadow map, the lights, the tone curve and the sRGB curve) is in [render/src/shaders/common.wgsl](../render/src/shaders/common.wgsl), which is put before each of them. A mark's colour is read by the same sRGB curve as a brick's, so a mark and a brick of one colour match. On the 1.58 million brick landscape a frame takes 1.76 ms with the ground and 1.54 ms without.

## Marks: rulers and dots

A mark is a line between two points of the scene that is a set number of pixels wide however far away it is. The rulers' lines and ticks are marks, and so are the dots on a form, each a line of no length shaded as a ball ([render/src/shaders/scene/marks.wgsl](../render/src/shaders/scene/marks.wgsl)).

Marks are drawn after the bricks, and the card compares each pixel's depth with the brick already drawn there, as it does to hide one brick behind another. So finding what is hidden costs nothing per brick. A mark is brought half a microbrick towards the eye first, because a ruler lies along its form's face and must not be hidden by it. The rulers' numbers are text drawn with the panel, each tested with one ray.

## Glow, slices and layers

Three more effects travel with each tile's position to the card, in [render/src/shaders/scene/brick.wgsl](../render/src/shaders/scene/brick.wgsl):

- **The glow** (`Renderer::set_glow`) adds white light to a set's faces, more where a face is seen edge on, so the form is rimmed with light and its own colours still show. `/debug grids` uses it.

- **The slice** (`Renderer::set_slice`) draws the Box Cut tool's planes and the part a click would cut. Each pixel near a plane is coloured red, green or blue for its axis, so the line wraps round the visible surface with no geometry of its own, and the pixels inside the part to be cut are darkened. The places a plane could snap to are drawn as rows of black lines the same way.

- **Layers** (`Renderer::set_layer`) keep two surfaces in one plane from flickering. Such surfaces come out at depths that differ in the last digit, differently at each pixel, as where the three floor triangles of a pyramid on a triangle meet. Each part of a form gets its own layer, which brings it nearer the eye by three hundred-thousandths of its distance: far more than the last digit, and far too little to see, 0.003 of a microbrick at a distance of 100.
