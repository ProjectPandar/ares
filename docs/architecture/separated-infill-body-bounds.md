# Connected-body bounds for separated infill

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
prepares connected bodies in `src/libslic3r/PrintObject.cpp:740–784` before
bridge anchoring. `ConnectedBodies.cpp:27–83` joins islands whose polygons
intersect on consecutive layers. It assigns a body to each layer island and
merges the bounds of all islands belonging to a body. `Fill/Fill.cpp:1307–1329`
selects the body of the island with the greatest positive overlap with the
fill surface. The whole-object box applies when there is no match.

The Rust preparation boundary is `project_slice/prepare_infill/external_surfaces`.
It can use the merged layer slices from `project_slice/perimeters/classic/traversal.rs`.
The `separated_infills` region option follows the pattern and role predicates
in `PrintConfig.hpp:141–171` and `Fill/Fill.cpp:1019–1021` into fill grouping.
`project_slice/fill_entities/plane_path.rs` uses the selected bounds for
materialization, following `Fill/Fill.cpp:1482–1486` and
`Fill/FillPlanePath.cpp:99–115`. The sparse plane-path anchoring adapter uses
the same bounds. The rectilinear materializer and sparse anchoring adapter pass
the selected center to the grid snap, following `Fill/FillBase.cpp:421–449`
and `Fill/FillRectilinear.cpp:2786–2811`. Consistent patterns extend that box
about its center and follow its rotation. Symmetric zig-zag paths use the
extended box's X center before rotation, following `Fill/FillBase.cpp:1715–1728`
and `Fill/Fill.cpp:1496–1499`.

Grid uses the same per-expolygon selection for its printed lines and sparse
anchors (`Fill/Fill.cpp:1482–1486,1671–1674`). Ordinary Grid rotates the selected
box center into each sweep frame (`Fill/FillBase.cpp:421–449`,
`Fill/FillRectilinear.cpp:3004–3024`). Trapezoidal Grid extends the selected box
around its center and uses that center to phase and transpose the grid
(`Fill/FillBase.cpp:1715–1728`, `Fill/FillRectilinear.cpp:3165–3175`). The whole
object supplies the box when separation is disabled or no body overlaps.
Line uses the selected box center for both printed sparse lines and sparse
anchors (`Fill/Fill.cpp:1482–1486,1671–1674`). The fill direction takes its
reference from the box center (`Fill/FillBase.cpp:421–449`), then Line rotates
that reference into its scanline frame before aligning the grid
(`Fill/FillLine.cpp:25–49`). Both Line multiline settings use this reference.

Triangles, Stars (`tri-hexagon`), Cubic and Quarter Cubic select the same
connected-body box per expolygon for printed fill and sparse anchors
(`Fill/Fill.cpp:1482–1486,1671–1674`). Their sweep generator rotates the box
center into each sweep frame without changing the pattern-specific offsets
(`Fill/FillRectilinear.cpp:3004–3026,3567–3647`). For multiline greater than
one, Triangles, Stars and Cubic instead use trapezoidal modes 1, 2 and 3.
Those modes rotate the surface about the box center, lay out rows relative
to it with the existing layer and Z phases, translate the generated rows
back, and rotate the output about the same center
(`Fill/FillRectilinear.cpp:3100–3147,3237–3426,3479–3484`). Quarter Cubic
uses sweeps at both multiline settings.

## Honeycomb and lateral sparse patterns

Both printed sparse infill and bridge anchoring select the box from the
original fill expolygon, before any offset, rotation, or clipping
(`Fill/Fill.cpp:1482–1486,1671–1678`). Use the existing `LayerBodyBounds`
lookup with `SurfaceFillParams::separated_infills` and the whole-object box as
fallback. Do not change how bodies are built, how overlap is measured, or how
the sparse separation flag is derived (`Fill/Fill.cpp:1019–1021,1307–1329`).

- **Honeycomb and 3D Honeycomb** opt into `aligned_to_origin()`
  (`Fill/FillHoneycomb.hpp:23`, `Fill/Fill3DHoneycomb.hpp:28`).
  `Fill::fill_surface` offsets the expolygon, translates the resulting
  contours and holes by minus the selected box center, and translates the
  completed paths back (`Fill/FillBase.cpp:131–147`). Honeycomb rotates about
  its hex center and snaps to the hex module in that local frame
  (`Fill/FillHoneycomb.cpp:49–81`). 3D Honeycomb rotates the local domain
  around zero and snaps to the octahedral grid; its Z phase is independent of
  the XY translation (`Fill/Fill3DHoneycomb.cpp:343–405,425–433`). Pass the
  selected center to the existing generators in `fill/honeycomb.rs` and
  `fill/three_d_honeycomb.rs` from their `project_slice/fill_entities`
  materializers and the `sparse_anchoring/honeycomb.rs` and `arms.rs` adapters.
  Keep the family's existing offsets, grid math, clipping and connection
  rules. The whole-object box is centered at zero in print-object coordinates.
- **Lateral Honeycomb and Lateral Lattice** use
  `FillRectilinear::fill_surface_by_multilines`, including at multiline 1
  (`Fill/FillRectilinear.cpp:3550–3564,3652–3709`). Their generators keep the
  surface in print-object coordinates. `_infill_direction` supplies the
  selected box center, then each sweep rotates that point into its scanline
  frame before grid alignment (`Fill/FillBase.cpp:421–449`,
  `Fill/FillRectilinear.cpp:2930–2945,3004–3024`). Set the existing
  `MultilineFillParams::reference` per expolygon in the lateral materializers
  and in `sparse_anchoring/arms_tail.rs`. Keep the Z-dependent sweep offsets,
  density, odd-layer reversal, and the existing distinction between printed
  and anchoring overlap removal. Native sets the lateral pattern on printed
  params, while anchoring uses the default `FillParams::pattern`
  (`Fill/Fill.cpp:1449,1646–1667`, `Fill/FillBase.hpp:109`,
  `Fill/FillRectilinear.cpp:3040–3041`).

This slice changes only these four sparse patterns and their bridge anchors.
Other pattern consumers, visible surface centering, support, ironing and
adaptive octrees retain their current paths. No new shared helper is needed.

## Verification

The public slice API and CLI test uses two 10 mm cubes in one mesh with 20%
Hilbert infill. The control uses a common object box. Enabling `separated_infills`
changes the sparse extrusion geometry in Native G-code. The enabled case also
exercises an internal bridge on the second body. Both inputs must match Native
through the whole-output comparator. The Grid tests use the same two cubes
with `fill_multiline` set to 1 and 2. Each setting has a shared-box control
and a separated case whose Native sparse extrusion geometry must differ
from the control. Line, Triangles, Stars, Cubic and Quarter Cubic use the
same four input combinations.

Honeycomb, 3D Honeycomb, Lateral Honeycomb and Lateral Lattice use the same
public slice API and CLI fixture with multiline 1 and 2, each with separation
on and off. The enabled cases must change Native sparse extrusion XY moves
relative to the corresponding disabled case. The fixture also exercises
internal bridges; retain those moves in the whole-stream comparison so a
correct printed lattice does not mask incorrect bridge anchors. Require the
shared-box controls and all enabled cases to match the pinned reference in
both official and seeded runs. Compare the same named infill, bridge,
multiline and neighboring surface tests on base and tip, with no lost passes.
