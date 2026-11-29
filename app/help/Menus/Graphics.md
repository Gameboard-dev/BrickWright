# Graphics

The Graphics menu sets how the view is drawn. Open it with the Graphics button at the top of the panel. Only what this computer can do is offered, a change is seen at once, and the choices are kept for next time. None of them changes the bricks that are built.

## Smoothing

How many samples each pixel is drawn with: Off (one sample), 2, 4 or 8. More samples smooth the edges of bricks. A graphics card hardly notices the extra work, but a computer that draws on its processor does. Only the counts that this graphics card can draw are listed.

## View size

How large the scene is drawn before it is stretched over the view: Full, or 1/2, 1/3 or 1/4 of the view each way. A smaller scene is coarser and quicker to draw. The panel is drawn at full size whatever this says, so it stays sharp.

The time saved matters only where the processor draws, and even there it is little.

## Shadows

Whether bricks cast shadows on each other and on the ground.

Shadows are on, except on a Windows computer that draws on its processor. There Windows' software renderer draws them slowly: a landscape of 200,000 bricks that takes 51 ms a frame takes 82 ms with shadows, and a small build 13 ms where it takes 9. They are off there unless you tick them. On Linux, the software renderer draws them quickly, and they are on.

## Soft shadows

Makes shadows sharp near what casts them and softer farther away, as the sun's are: the shadow of a tall tower is crisp at its foot and blurred at its tip. It needs Shadows on; with Shadows off, this box is greyed and unticked.

On a graphics card it adds about 2.6 ms to a frame of a landscape of 1.6 million bricks, and 0.4 ms to a small build.

## Ambient occlusion

Darkens the light from the sky where surfaces meet: in inside corners, under overhangs and round the foot of a brick on the ground. The sun's light and glowing bricks are left as they are. It makes the shapes of a build easier to read.

On a graphics card it adds about 1.4 ms to a frame of a landscape of 1.6 million bricks, and 0.3 ms to a small build. On a computer that draws on its processor it adds about 60 ms to a frame or more, so it is off there unless you tick it.

## Plastic sheen

Lets plastic reflect a little light, as real plastic does: a soft highlight where the sun glances off it, and a faint reflection of the sky toward its edges, which grows stronger as a face turns away from you. The colour of each brick stays true. Unticked, plastic is lit flat, with no highlight.

On a graphics card it costs no time that could be measured. On a computer that draws on its processor it made a cube filling the view take 17 ms a frame where it took 11, so it is off there unless you tick it.

## Wait for the screen

Draws a frame only when the screen shows one, which saves power and stops tearing. Unticked, frames are drawn as fast as they can be.

## Best for this computer

The button at the foot of the menu sets each setting to what suits this computer:

- **On a graphics card of its own:** 8 samples, or the most the card offers below that.

- **On graphics built into the processor:** 4 samples, or the most offered below that.

- **Drawing on the processor:** No smoothing, so that drawing keeps up.

In every case the view is drawn at full size and frames wait for the screen. Shadows are on, except with Windows' software renderer. Soft shadows, ambient occlusion and plastic sheen are on with a graphics card, and off when drawing on the processor.

## Resting in the background

While you use another window, such as the game's, the editor rests: it frees the graphics card memory it draws with, about 160 MB in a window 1600 by 900, so that the other program has it. The window still shows its last picture, and anything that moves in it, such as a hologram's bands, stands still until you come back. While the editor is minimised it draws nothing, and after a minute it also frees its bricks on the graphics card. Coming back draws the view again at once; for a very large build the first picture can take a fifth of a second.

Type **/rest off** in the console to keep everything on the graphics card while you work elsewhere, and **/rest on** to rest again. **/rest** alone says which it is.
