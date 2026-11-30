# core: forms to bricks

`brickwright-core` turns a form, such as a sphere or an arch with its settings, into the bricks that build it. It has no graphics and opens no files, so it builds the same for the desktop and for the web page, and its tests run anywhere. [app/](../app/README.md) holds the editor and [render/](../render/README.md) draws what this crate makes.

Every form takes one path to its bricks. The form describes its solid exactly; the solid is cut into flat regions; each region is laid on the grid of microbricks and its outline pulled taut; bricks that can be one are merged; and each brick's sides that can be seen are found, for the renderer. [docs/pipeline.md](../docs/pipeline.md) explains each step, with its maths, for readers new to it.

## The code

Each folder is one layer, in the order a form goes through them: what the user describes, its exact geometry, its bricks as they are built, each brick, and the document that places the forms.

| Folder or file | What it holds |
|---|---|
| `form/` | What the user describes: the forms, one file each, and in `form/mod.rs` the table of settings every form is written as, which the panel, saves, the MCP server and the launch arguments all read. `form/profile/` holds the cross-sections a band can have. |
| `geometry/` | Exact geometry, before anything is on the lattice: smooth curves through control points (`curve.rs`, for the spline, the Bézier path and the revolve), flat regions (`region.rs`), and the arithmetic of points and vectors the crate shares (`mod.rs`). |
| `solid/` | How a form becomes bricks: the one path from a form's exact description to its bricks (`mod.rs`); laying a region on the lattice of cells, and pulling each outline taut (`quantise/`); solids sloped both ways at once, built with no steps (`numbered.rs`); and joining bricks that can be one (`merge.rs`). |
| `brick/` | A brick and what is known of it: one brick on a grid, with its material and colour (`mod.rs`); the shapes a brick can have, as corner masks (`shape.rs`); which of its sides can be seen (`faces.rs`); whether two bricks' solids share space, and at what heights one raised meets another (`hull.rs`); and raw brick files, a list of bricks and nothing else (`raw.rs`, [docs/building.md](../docs/building.md#raw-brick-files)). |
| `document/` | A document: the forms of a build and the grids they stand on, and in `document/overlap.rs` the rule that two forms on one grid don't overlap, and how far a form dragged over others climbs onto them. |
| `fill.rs` | Filling in a template's `{name}`s, which the editor's words and xtask both use. |
| `lib.rs` | What the crate offers the others. |

## Testing

```sh
cargo test -p brickwright-core --release
```

The tests check properties of what is built, such as every opening enclosed and nothing past a form's outline, more than single pinned outputs ([AGENTS.md](../AGENTS.md#9-tests)). A change to how forms are built must keep the occupied shape identical cell for cell wherever it only reduces bricks, which a shape digest checks.
