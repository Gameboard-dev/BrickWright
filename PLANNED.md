# Planned

What is planned for Brickwright after 1.0.0, with enough detail that the work can be picked up by anyone, and judged before it is merged. Nothing here is promised by a date. What Brickwright leaves out on purpose, and why, is in [docs/scope.md](docs/scope.md); what it does today is in [docs/](docs/). The first version of Brickwright, written before this one and now archived, is at [Gameboard-dev/Brickadia-Prototype-Tool](https://github.com/Gameboard-dev/Brickadia-Prototype-Tool).

Each change here keeps the rules every change keeps ([AGENTS.md](AGENTS.md), [CONTRIBUTING.md](CONTRIBUTING.md)). In particular, a new effect in the view is a Graphics setting compiled out of the shaders when it is off, so that off costs nothing ([AGENTS.md](AGENTS.md#code-that-runs-for-every-pixel)), and its cost is measured on a graphics card and on the software renderers before its default is chosen.

## Simple view and Render view

The Graphics menu of 1.0.0 stays as it is: its settings, Shadows, Soft shadows, Ambient occlusion and Plastic sheen among them, cost little enough to model with in real time. The features below cost more, and modelling should never wait on them, so the view will have two kinds, switched between with one key, as other modelling programs have:

- **Simple view,** for modelling: quick and plain, with every feature below off, and the settings of today as the Graphics menu has them.

- **Render view,** to see the build as the game will show it: with each feature below that is turned on.

Each feature is also a setting of its own in the Graphics menu, which says whether Render view uses it: each step of the glass, the light from glowing bricks, and each use of ray tracing. One can be kept and another turned off, and each is compiled out of the shaders while it is off, as the settings of today are, so Simple view costs nothing for the features it leaves out. Switching to Simple view and back keeps each setting as it was.

Blender works the same way: its view is Solid while a model is made, and Material Preview or Rendered to see how it will look, one key apart ([Blender's manual](https://docs.blender.org/manual/en/latest/editors/3dview/display/shading.html)). Brickwright's Render view is the game's own look, which is worth seeing while building, since that is what the build is for; Simple view keeps modelling quick wherever Render view would slow it.

How the game lights a build, which Render view follows, is described in Unreal Engine's documentation of [Lumen](https://dev.epicgames.com/documentation/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine).

## Glass that looks like glass

Glass in the editor today tints what is behind it, shows the sun's highlight and grows more reflective towards its edges, and its faces are blended in any order ([docs/renderer.md](docs/renderer.md#seen-through-glass-translucent-plastic-and-hologram)). Glass in Unreal Engine, which the game is made with, looks far more like glass. Most of the difference comes from a few effects, each of which works out each pixel on its own, so each runs on the software renderers too, only more slowly. Only the last one needs a graphics card.

The steps are in the order they would be built, the first giving the most for the least:

1. **Refraction.** What is behind the glass is bent by it, as a lens bends it, instead of only being tinted. Before the glass is drawn, the picture of everything solid is copied, as it already is for the reflections in metal ([render/src/scene/copy.rs](render/src/scene/copy.rs)). Each pixel of glass then reads that copy a little to one side of itself, by an offset worked out from the face's normal, the glass's index of refraction (about 1.5) and how far behind it the solid surface is. The cost is one more texture read for each pixel of glass, which a graphics card hardly notices and a software renderer pays as it pays for the glass already. It is the change that would be noticed most: glass that bends what is seen through it reads as glass, and glass that only tints it reads as tinted film.

2. **Thickness.** Thick glass tints more than thin glass: a glass sphere is darker through its middle than at its rim. The glass's far faces are drawn first into a depth picture of their own; the thickness at each pixel is then the far depth less the near one, and the tint follows the Beer–Lambert law, which says how light fades as it passes through a material:

   ```math
   \mathrm{through} = e^{-\mathrm{absorption} \times \mathrm{thickness}}
   ```

   In words: each microbrick of glass lets through the same share of the light that reaches it, so twice as thick lets through that share squared. It costs one more pass over the glass, and one more depth picture while glass is in view. With several layers of glass, the thickness is that of the nearest piece, which is what the eye notices.

3. **Glass in the reflections.** Metal already mirrors what is on the screen ([render/src/effects/reflection.rs](render/src/effects/reflection.rs)). Glass would take part in the same pass, reflecting what is round it by the share Fresnel's equations give it, as it already does for the sky. This is the costliest step for a software renderer, as the reflections in metal are, so its default there would be off.

4. **Frosted glass.** Rough glass blurs what is behind it. The copy of the solid picture from step 1 is made again at half, quarter and eighth size, and rough glass reads a smaller copy, by how rough it is. It costs one pass to make the smaller copies, while frosted glass is in view.

5. **Traced glass.** With a graphics card that can trace rays, the light through glass could be traced exactly: what is seen through several panes, bent by each, and what glass reflects even off the screen. This needs ray tracing, below, and so a card that offers it.

The order-independent blending of today stays underneath all of these, so no face of glass is ever drawn over a nearer one. Its known limit, that stacked panes of strong, different colours mix more than they would in the game, is unchanged by steps 1 to 4.

## Light from glowing bricks

In the game, a glowing brick lights the bricks round it in its own colour: a red lamp turns the wall beside it red, and the light fades with distance and stops at whatever stands in its way. The game does this with Unreal Engine's global lighting, Lumen. In the editor today a glowing brick is drawn bright, but lights nothing else ([docs/renderer.md](docs/renderer.md#glow)).

The plan is light that is worked out when bricks change, never on every frame, and read in a frame at the cost of one texture read for each pixel, so that it runs on the software renderers too:

1. **A grid of light over the build.** The space round the bricks is divided into cells several microbricks wide, each holding a colour of light. A cell full of solid bricks is marked as one light can't pass.

2. **The light spread when bricks change.** Each glowing brick puts its colour, by its glow slider, into the cells it stands in, and the light is spread from cell to cell, a step at a time, losing some at each step and stopped at cells that block it. Light spread this way goes round a corner, as light does, and not through a wall. This is done on the processor, on the thread that builds bricks, only when a glowing brick or something in its light is added, moved, changed or removed, as the bricks are built only then ([AGENTS.md](AGENTS.md#code-that-runs-every-frame)). The renderer draws with no compute passes, so that every card and browser can run it, and this needs none.

3. **The grid given to the card as a 3D texture.** Each pixel of a brick reads the grid where it stands, blended between the nearest cells, and adds that light to what it takes from the sky. One texture read for each pixel costs a software renderer about what a material's look already does.

How fine the cells are trades sharpness against memory and the time to spread the light: cells 4 microbricks wide over a space 1,000 microbricks wide on each side are 15 million cells, about 60 MB at four bytes each, so the grid would cover only the space near glowing bricks, or be coarser further from them. That, and the cost of spreading light through the generated landscape, would be measured before a size is chosen.

The limits: light is as sharp as the cells, so it bleeds a little round corners finer than a cell; and it goes one way, from glowing bricks to what is round them, so a lit wall doesn't light the floor in turn. Two other ways were weighed and turned down. Treating each glowing brick as a light that every pixel adds up gives sharp light, but costs more for each glowing brick near a pixel, and blocking it needs a shadow map for each. Spreading the glow across the picture already drawn, as the reflections in metal are found, costs every frame, and the light would change as the camera turns, since what is off the screen would light nothing.

Light bounced from one surface to another, such as sunlight off the ground onto a wall, stays out, as [docs/scope.md](docs/scope.md#advanced-lighting-in-the-view) says.

## Ray tracing

Graphics cards with ray tracing can trace shadows, reflections and lighting exactly, where the editor now uses one shadow map of the sun and reflections of what is on the screen. wgpu, which the editor draws with, offers ray tracing only as an experimental feature on some systems, so this waits on wgpu: it would come as Graphics settings offered only where the card has it, with the present drawing kept for every other card, the web page and the software renderers. Glass (step 5 above), mirrors that show what is off the screen, and shadows with exact soft edges would follow from it. [docs/scope.md](docs/scope.md#advanced-lighting-in-the-view) says why the game's bounced light stays out even then.

## New forms and builds

Some of these, such as the buildings, were made in the [first version of Brickwright](https://github.com/Gameboard-dev/Brickadia-Prototype-Tool), and its code is a reference for making them again here, as forms with the settings table, the one path to bricks and the tests every form has.

- **Volumetric terrain:** ground with volcanoes, caves, natural arches, tunnels and networks of caves, which a height map can't hold, since a cave has ground above and below it.

- **Marshland:** wet, low ground of shallow water and tufts.

- **Water zones:** the game's water, a zone that may overlap bricks and shows water on its top surface. It needs the game's identifier for the zone, and can't be used for waterfalls, which stay bricks.

- **Lights:** the game's light bricks, placed and shown in the editor.

- **Vehicles.**

- **Buildings,** such as a cathedral and a Victorian mansion, made of forms that can each still be changed.

- **A Model form:** a 3D model laid on the lattice of microbricks as a form, with its outline kept as exactly as other forms keep theirs.

- **A picture generator,** which makes pictures to lay on forms with stable-diffusion.cpp, downloaded only when the user asks and checked against a hash before it is loaded ([AGENTS.md](AGENTS.md#languages-crates-and-unsafe-code) has the rules for such a library).

## Using the editor

[ACCESSIBILITY.md](ACCESSIBILITY.md#known-limitations) lists what is not yet done for people who use the editor differently, and says what each would take. In short:

- **A screen reader for the panel,** by turning on egui's AccessKit connection ([ACCESSIBILITY.md](ACCESSIBILITY.md#making-the-panel-readable) has the steps).

- **Selecting and moving forms from the keyboard,** without a mouse.

- **A setting to pause all motion,** such as a hologram's moving bands, which follows the system's own preference to reduce motion where there is one.

- **The panel's contrast measured, and the size of its words chosen from a menu.**

## Translations

The editor can show any language it has ([CONTRIBUTING.md](CONTRIBUTING.md#translations)), and English is the only one so far. Before a second language is added, two things need changing so that it works fully:

- **Help links that find their page by an English word.** The ⓘ beside a form's settings, and the rows of the Controls and Graphics menus, find their help page by the name the panel shows. Once that name is translated, the page is no longer found and the ⓘ disappears. They should find the page by the English name, as the other ⓘ buttons do (`form_page` and `Panel::row` in [app/src/panel/mod.rs](app/src/panel/mod.rs), and `ui::setting` in [app/src/ui/mod.rs](app/src/ui/mod.rs)).

- **The names of keys in the Controls menu,** such as Ctrl and Shift, which are also how `controls.json` saves them. Showing them translated (German keyboards say Strg) means keeping how a key is shown apart from how it is saved.

## Speed

- **Dragging a large form over another.** A form dragged over others climbs onto them, and the height it climbs to is worked out exactly on every frame of the drag. Two spheres 500 microbricks wide, of about 9,300 bricks each, take about 11 ms a frame, most of it pairing up the bricks that stand over one another. A grid of columns, built once when the drag begins, would pair them in far less.

## Releases

- **The macOS build tried by a person on a Mac.** It is built and tested on GitHub's Macs, but nobody has yet used it on one ([ACCESSIBILITY.md](ACCESSIBILITY.md)).

- **Signed builds,** so that Windows and macOS don't warn before the first run. The ways to do it, free and paid, and why none is taken yet, are in [docs/scope.md](docs/scope.md#code-signing).
