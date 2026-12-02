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

The remaining pattern consumers, octrees and visible surface centering have
separate implementations.

The public slice API and CLI test uses two 10 mm cubes in one mesh with 20%
Hilbert infill. The control uses a common object box. Enabling `separated_infills`
changes the sparse extrusion geometry in Native G-code. The enabled case also
exercises an internal bridge on the second body. Both inputs must match Native
through the whole-output comparator. The Grid tests use the same two cubes
with `fill_multiline` set to 1 and 2. Each setting has a shared-box control
and a separated case whose Native sparse extrusion geometry must differ
from the control. Line, Triangles, Stars, Cubic and Quarter Cubic use the
same four input combinations.
