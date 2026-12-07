# Project 3D hull vertices for arrangement

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) builds arrange polygons through `get_instance_arrange_poly` in `src/libslic3r/ModelArrange.cpp:107–136`. `ModelInstance::get_arrange_polygon` removes the instance's XY translation and Z rotation before asking `ModelObject::convex_hull_2d` for the outline (`src/libslic3r/Model.cpp:3920–3939,1819–1850`). Each model part's `ModelVolume::calculate_convex_hull_2d` projects the cached 3D hull vertices through the linear transform, truncates to integer XY, and applies the XY offset after forming the part polygon (`Model.cpp:2811–2837`). The 3D hull uses Qhull 8.0.2 with `Qt` through `its_convex_hull` (`src/libslic3r/TriangleMesh.cpp:1358–1434`).

## Port boundary

In `crates/ares-core/src/plater/arrange_job/polygon.rs`, use the [ported 3D hull vertices](qhull-qt-facet-repair.md) as the input to the existing per-part projection when the imported volume yields a hull. Feed the hull the volume's ordered mesh vertices in `f32` before applying the arrange transform. Retain the current matrix composition, scale truncation, part translation, and combined object polygon.

Defer upstream hull caching and the handling of a failed 3D hull. Continue to project the imported mesh vertices when the hull returns `None`, preserving the current arrange input for those meshes. In `duplicate-minimal.3mf`, Native fails to build a hull after import and keeps the starting position. Passing an empty polygon to the Ares arranger sends the item off-plate. That case needs separate coverage of Native's hull-failure behavior. The STL export that retains `(0, 0)` also follows the hull-failure path. The G-code exclusion outline has its own projection path.

## Verification

Compare `PlaterSession::arrange(ArrangeScope::All, …)` against a live Native `--arrange 1 --export-3mf` run in both parity lanes. Disable rotations, Y alignment, and the calibration exclusion in both. Use the existing arrange comparison of build transforms at the exporter's nine significant digits, printable flags, and plate membership.

| Saved project | Native XY in mm | Before the port |
| --- | --- | --- |
| `mirror-minimal.3mf` | `(217.378668, 209.962752)` | `(212.998635, 209.994123)` |
| `duplicate-original.3mf` | `(213.000001, 210)` | Exact match |

The 17-vertex witness reaches Qt mirror deletion and yields a 10-vertex hull. Verify the witness fails and the control passes before implementation. After implementation, run both cases and the existing plater arrange suite in the official and seeded lanes. Check the deferred case separately for unchanged Ares placement.
