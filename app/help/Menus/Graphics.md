# Graphics

The Graphics menu sets how the view is drawn. Open it with the Graphics button at the top of the panel. Only what this computer can do is offered, a change is seen at once, and the choices are kept for next time. None of them changes the bricks that are built.

## Anti-Aliasing

Smooths the jagged edges of bricks by drawing each pixel several times over and averaging: Off, or multisample anti-aliasing (MSAA) at 2x, 4x or 8x. More is smoother. A graphics card hardly notices the extra work, but a computer that draws on its processor does. Only the levels that this graphics card can draw are listed.

## Render Resolution

How large the view is drawn before it is stretched to fill the window, from 25% to 100% of the window each way, in steps of 5%. At 50%, the view has a quarter of the pixels, so it is coarser and quicker to draw. The panel is drawn at full size whatever this says, so it stays sharp.

At 50% and 25%, each pixel drawn fills an even square of the window. At other values, such as 75%, some fill one more row or column than their neighbours, which can make thin lines look uneven.

The time saved matters only where the processor draws, and even there it is little. At 100% the view is drawn straight into the window, with no stretch at all.

## Shadows

Whether bricks cast shadows on each other and on the ground, and what kind:

- **None:** No shadows.

- **Hard:** Every shadow has a sharp edge.

- **Soft:** Shadows are sharp near what casts them and softer farther away, as the sun's are: the shadow of a tall tower is crisp at its foot and blurred at its tip. On a graphics card this adds about 2.6 ms to a frame of a landscape of 1.6 million bricks, and 0.4 ms to a small build.

Shadows are on, except on a Windows computer that draws on its processor. There Windows' software renderer draws them slowly: a landscape of 200,000 bricks that takes 51 ms a frame takes 82 ms with shadows, and a small build 13 ms where it takes 9. They are None there unless you choose otherwise. On Linux, the software renderer draws them quickly, and they are Hard.

## Ambient Occlusion

Darkens the light from the sky where surfaces meet: in inside corners, under overhangs and round the foot of a brick on the ground. The sun's light and glowing bricks are left as they are. It makes the shapes of a build easier to read.

On a graphics card it adds about 1.4 ms to a frame of a landscape of 1.6 million bricks, and 0.3 ms to a small build. On a computer that draws on its processor it adds about 60 ms to a frame or more, so it is off there unless you tick it.

## Shiny Plastic

Lets plastic reflect a little light, as real plastic does: a soft highlight where the sun glances off it, and a faint reflection of the sky toward its edges, which grows stronger as a face turns away from you. The colour of each brick stays true. Unticked, plastic is lit flat, with no highlight.

On a graphics card it costs no time that could be measured. On a computer that draws on its processor it made a cube filling the view take 17 ms a frame where it took 11, so it is off there unless you tick it.

## Vertical Sync

Draws a frame only when the screen shows one, which saves power and stops tearing. Unticked, frames are drawn as fast as they can be.

## Recommended

The button at the foot of the menu sets each setting to what suits this computer:

- **On a graphics card of its own:** MSAA 8x, or the most the card offers below that.

- **On graphics built into the processor:** MSAA 4x, or the most offered below that.

- **Drawing on the processor:** Anti-Aliasing off, so that drawing keeps up.

In every case Render Resolution is 100% and Vertical Sync is on. Shadows are Soft on a graphics card, Hard when drawing on the processor, and None with Windows' software renderer. Ambient Occlusion and Shiny Plastic are on with a graphics card, and off when drawing on the processor.

## Resting in the background

While you use another window, such as the game's, the editor rests: it frees the graphics card memory it draws with, about 160 MB in a window 1600 by 900, so that the other program has it. The window still shows its last picture, and anything that moves in it, such as a hologram's bands, stands still until you come back. While the editor is minimised it draws nothing, and after a minute it also frees its bricks on the graphics card. Coming back draws the view again at once; for a very large build the first picture can take a fifth of a second.

Type **/rest off** in the console to keep everything on the graphics card while you work elsewhere, and **/rest on** to rest again. **/rest** alone says which it is.
