# core: forms to bricks

`brickwright-core` turns a form, such as a sphere or an arch with its settings, into the bricks that build it. It has no graphics and opens no files, so it builds the same for the desktop and for the web page, and its tests run anywhere. [app/](../app/README.md) holds the editor and [render/](../render/README.md) draws what this crate makes.

Every form takes one path to its bricks. The form describes its solid exactly; the solid is cut into flat regions; each region is laid on the grid of microbricks and its outline pulled taut; bricks that can be one are merged; and each brick's sides that can be seen are found, for the renderer. [docs/pipeline.md](../docs/pipeline.md) explains each step, with its maths, for readers new to it.

## The code

| File or folder | What it holds |
|---|---|
| `lib.rs` | What the crate offers the others. |
| `form/` | The forms, one file each, and in `form/mod.rs` the table of settings every form is written as, which the panel, saves, the MCP server and the launch arguments all read. `form/profile/` holds the cross-sections a band can have. |
| `solid.rs` | The one path from a form's exact description to its bricks. |
| `region.rs` | Flat regions, described exactly. |
| `quantise/` | Laying an exact region on the lattice of cells, and in `quantise/taut.rs` its last step: each outline pulled taut, which the solid and the round profiles also use. |
| `numbered.rs` | Solids sloped both ways at once, built with no steps. |
| `curve.rs` | Smooth curves through control points, for the spline, the Bézier path and the revolve. |
| `hull.rs` | Whether two bricks' solids share space, exactly, and at what heights one raised meets the other. |
| `merge.rs` | Joining bricks that can be one brick. |
| `faces.rs` | Which sides of each brick can be seen. |
| `shape.rs` | The shapes a brick can have, as corner masks. |
| `brick.rs` | One brick on a grid, with its material and colour. |
| `document/` | A document: the forms of a build and the grids they stand on, and in `document/overlap.rs` the rule that two forms on one grid don't overlap, and how far a form dragged over others climbs onto them. |
| `raw.rs` | Raw brick files: a list of bricks and nothing else ([docs/building.md](../docs/building.md#raw-brick-files)). |
| `fill.rs` | Filling in a template's `{name}`s, which the editor's words and xtask both use. |

## Testing

```sh
cargo test -p brickwright-core --release
```

The tests check properties of what is built, such as every opening enclosed and nothing past a form's outline, more than single pinned outputs ([AGENTS.md](../AGENTS.md#9-tests)). A change to how forms are built must keep the occupied shape identical cell for cell wherever it only reduces bricks, which a shape digest checks.
