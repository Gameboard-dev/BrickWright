# Colour and material

Every form has one colour and one material, and all of its bricks share them in the game. Both are set in the panel, under the selected form's settings.

## Colour

The Colour button opens a picker for the form's red, green and blue. The picker stays open while you use it, and everything you change in it is one step of undo.

* Click **Pick**, beside the Colour button, then click any form in the view. The selected form takes that form's colour.

How far a form is seen through is not part of its colour. That is set by its material, below.

## Material

Material is what the bricks are made of in the game, chosen from the game's own list. Plastic is the usual one.

Every material but Plastic has a slider beneath it, from 0 to 10, as in the game. The slider's name says what it changes for that material:

* **Glass and Translucent Plastic:** Transparency, how far it is seen through. 0 is not at all and 10 is wholly clear.

* **Glow:** Glow, how brightly it glows. 0 is not at all and 10 is the brightest.

* **Metallic:** Reflectivity. 0 is like a mirror and 10 does not reflect at all. The game's scale runs this way too, the other way from what the name suggests.

* **Hologram:** Opaqueness, how opaque the hologram effect is. 0 is the faintest and 10 the most opaque.

A form first given one of these materials starts at 5, the game's usual.

The editor's view shows Glass and Translucent Plastic seen through by their Transparency, tinted by the form's colour. At 0 they look as Plastic does. At 10 a pane is nearly clear, and only its outline and a faint tint show. Glass is a little clearer than Translucent Plastic at the same Transparency, as in the game. Glass is glossy: it shows the sun's highlight, and grows less clear towards the outline of a form, where it is seen edge on. Translucent Plastic is milky, with a pale haze and no highlight. Glass casts no shadow in the view unless its Transparency is 0.

The view draws Hologram as the game does: a hologram form is always seen through, its far side showing through its near side, with level bands of light of different widths moving up and down it. The higher the slider, the more opaque it is. It casts no shadow.

A form of Glass, Translucent Plastic or Hologram is drawn as one shell, with no panes between its bricks of one colour and slider. Panes are drawn from the farthest to the nearest, as the game draws them. Two panes that cross, or bricks seen through close together, can sometimes be drawn in the wrong order where they overlap, which the game can show too.

The view draws a glowing form's faces as the game does: its own colour, unlit and with no lines between its bricks, brighter the higher the slider. At 0 it is still unlit, a little dimmer than its colour. The game's soft halo round a glowing form, and the light it casts on bricks near it, show only in the game.

The view draws Metallic as the game does too: a metal form mirrors what is round it, tinted by its colour, with the sun's highlight on it. At 0 it is a mirror. Higher, the mirrored picture fades and blurs into an even sheen, and at 10 nothing is mirrored. Brick edges show as faint bright lines. Bricks seen through are not mirrored.

The web page has the Material list too, so that every material can be tried there, though the page can't save or export what you build.
