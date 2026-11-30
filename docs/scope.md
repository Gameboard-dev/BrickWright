# What Brickwright leaves out, and why

Brickwright is an editor for making builds that are then used in Brickadia. Some things the game does, and some things a large commercial program would do, are left out of it on purpose. This page lists each one with the reason, so that the decision can be found again, and remade if the reason ever stops holding.

## Advanced lighting in the view

The editor's view shows each material well enough to see what a build will look like, and no more. The game is made with Unreal Engine 5, whose lighting can go much further, at a cost on every frame that only a game needs to pay. These of its lighting features are left out:

- **Bounced light,** from the game's global lighting, Proto Lumen: light that bounces from one surface onto another, such as sunlight off the ground onto a wall. Working out bounced light costs a great deal on every frame, and the game already does it properly. The light that glowing bricks cast on the bricks round them is the exception, planned with a cheaper method that works it out only when bricks change ([PLANNED.md](../PLANNED.md#light-from-glowing-bricks)).

- **Hardware ray tracing,** which some graphics cards offer to trace shadows, reflections and lighting exactly, is planned for after 1.0.0, as settings offered only where the card has it ([PLANNED.md](../PLANNED.md#ray-tracing)). Until then, and on every card without it, the editor's shadows come from one shadow map of the sun, which works on every card and on the processor.

- **Real mirrors.** A metallic brick in the editor reflects only what is on the screen, by tracing its reflection across the picture already drawn (screen-space reflection), and a simple sky where that finds nothing. Things behind the camera or off the edge of the picture don't appear in it, as they would in a true mirror. Showing them would mean drawing the scene again from each mirror, or tracing rays.

- **Rounded edges.** Real plastic bricks have slightly rounded edges that catch the light, and a shader could fake them cheaply. Brickadia's microbricks are sharp-edged wedges of every shape and size, and rounding their edges would make them look wrong; each brick's edge is drawn as the dark line the game shows.

- **The halo round glowing bricks** (bloom). The game blurs a soft glow over the picture round anything bright. In the editor it would cost an extra pass of blurring each frame, for a look that tells the builder nothing about their build.

A glowing brick is drawn flat and bright, as the game draws its surface. [renderer.md](renderer.md) says how each material is drawn.

## Exact see-through drawing

Glass, Translucent Plastic and Hologram are drawn in any order, by weighted blended order-independent transparency: how much of what is behind them shows is exact, and where several overlap, their colours are averaged, the nearer counting more. So no face is ever drawn over a nearer one, but stacked panes of strong, different colours mix more than they would in the game.

The game has an optional exact mode, "Multi Layer Alpha Blending", which its own description says "can be extremely slow", needs DirectX 12, and is unsupported on AMD cards. The editor has no such mode. Exact methods, such as drawing the scene again for each layer of glass (depth peeling) or keeping a list of every layer for each pixel, cost from one extra pass per layer to memory for every layer, and some don't work on every system. The editor's drawing works the same everywhere, including drawing on the processor, and is quick. [renderer.md](renderer.md) says how it works.

## Code signing

The release packages are built only by GitHub, from the published code, and each comes with a signed attestation that anyone can check (see [CONTRIBUTING.md](../CONTRIBUTING.md)). They are not signed with a Windows or Apple code-signing certificate. That signature is what Windows SmartScreen and macOS Gatekeeper look for. Getting one costs money every month or year, except through the Microsoft Store, which costs work instead (see below).

For a free, open-source program made by one person, that cost buys little. The program still runs once the user allows it:

- **On Windows,** SmartScreen may show "Windows protected your PC", and the user chooses **More info**, then **Run anyway**. On Windows 11 with Smart App Control turned on, an unsigned program is blocked with no way to allow it, short of turning Smart App Control off ([Microsoft's questions and answers](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions)).

- **On macOS,** Gatekeeper refuses the app the first time, and the user allows it once in System Settings, under Privacy & Security ([Apple's page](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)). The app does carry a free ad-hoc signature, which Apple silicon needs to run it at all.

If the program ever needs signing, these are the official routes:

- **Windows, free, through the Microsoft Store:** registering as a developer is free, after an identity check ([Microsoft's page](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account)). A program sent to the Store as an MSIX package is signed by Microsoft, and Microsoft says users "will never see a SmartScreen warning" for it ([SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)). A plain `.exe` sent to the Store must already be signed with one's own certificate, so only MSIX avoids the cost. It was not taken for three reasons:

  - **Packaging.** Every release would need an MSIX package as well, and a Store review before it reaches users.

  - **Two downloads.** The Store's copy is re-signed by Microsoft, so it is not the file the release workflow built and attested.

  - **Saving for the game.** A packaged program's new files in AppData "are written to a private per-user, per-app location" ([how packaged programs run](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)), which other programs don't see. Brickwright writes worlds into the game's folder and the copied prefab into its own, both under AppData, so the game might not find either. Whether a package may turn that off, and whether the Store would allow it, has not been checked.

  The route for publishing a Windows program in the Store starts at [Publish Windows apps to Microsoft Store](https://learn.microsoft.com/en-us/windows/apps/publish/).

- **Windows, paid:** [Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/overview), formerly Trusted Signing, is Microsoft's own signing service, which Microsoft recommends for programs given out other than through its Store. Its price starts at $9.99 a month. Even signed, a program earns SmartScreen's trust only as people download it ([Microsoft's page on SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)).

- **macOS, paid:** a [Developer ID](https://developer.apple.com/developer-id/) certificate to sign with, and [notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution), in which Apple checks the signed app. Both come with the [Apple Developer Program](https://developer.apple.com/programs/), at $99 a year.

- **Free, for open-source projects, on Windows:** the [SignPath Foundation](https://signpath.org/) signs open-source software free of charge, for projects it accepts. It suits a project that already has releases and users.

**On Linux,** nothing like SmartScreen or Gatekeeper exists: a downloaded program runs once it is marked as one that may run. What a signature proves there is where a package came from, and the release already proves that with `SHA256SUMS` and its attestation. apt checks signatures on a repository's lists of packages, not on a single `.deb` installed from a file, which is installed with no signature check ([SecureApt](https://wiki.debian.org/SecureApt)). Debian's optional `debsig-verify` checks a signature inside one `.deb`, though Debian notes such signatures "are not widely used". These routes were not taken:

- **A signed apt repository of our own** would let `apt` check every update, for free, but needs a repository to host and a signing key to guard.

- **[Flathub](https://docs.flathub.org/docs/for-app-authors/submission)** takes submissions for free and builds the published copy itself. Its sandbox lets a program write only to its own folder unless it is given more ([Flatpak's permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)), so saving worlds into the game's folder would need a permission that Flathub's reviewers look at. Flathub's pages don't say who signs its builds.

- **An AppImage** can carry a GPG signature ([AppImage's page](https://docs.appimage.org/packaging-guide/optional/signatures.html)), but nothing checks it unless the user runs a separate tool.

## A 32-bit Windows program

Only a 64-bit Windows program is built. Windows 11 has no 32-bit edition, 32-bit Windows 10 is rare and past the end of its support, and a 32-bit program could hold fewer bricks. Windows on Arm runs the 64-bit program through its own emulation.

## Saves of older versions

A save from an earlier version of Brickwright is not read. Keeping old formats readable would mean keeping old code for every change, and the editor's builds live in the game, where the prefab or world is the lasting copy.
