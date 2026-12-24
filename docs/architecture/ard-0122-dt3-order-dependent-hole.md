# ARD-0122: Refuse a large hole when Native's DT3 patch depends on facet order

ARD-0121 records the accepted flat-region decision. This note records the
chain 3 Delaunay hole-filling decision.

## Decision

`PMP::triangulate_hole` represents a border loop with `P` and `Q`
(`Triangulate_hole_polygon_mesh.h:128-145`) and searches 3D Delaunay facets
for a minimum-weight patch (`Triangulate_hole_polyline.h:763-1176`). Its
candidate order for a range is the cyclic order of `incident_facets(edge)`
starting at the cell stored in the edge (`Triangulate_hole_polyline.h:646-648,
936-961`). The start cell is selected by `finite_edges_begin()` using raw
`Cell_handle` pointer comparisons (`TDS_3/internal/Triangulation_ds_iterators_3.h:225-240,
281-289`), because cells have no insertion timestamp. Equal weights are
resolved by the strict `w < w_min` (`Triangulate_hole_polyline.h:957`), so
heap layout can decide the first equal-weight `v2`; because a parent weight
reads the sub-range apex (`Triangulate_hole_polyline.h:286-295`), a changed
sub-range choice can also change a parent's weight or choice.

Ares ports CGAL's symbolic Delaunay facet set (filtered exact `orient3d`,
`side_of_oriented_sphere`, coplanar orientation/circle predicates with
lexicographic symbolic perturbation; 2D and 3D; `fill_by_extra_triangles`
edge graph for missing border edges). For every range it keeps the set of
possible outcomes while it fits in 16 entries; a range is order-dependent
when its minimum weight has two different `v2`, a candidate outcome can
change the winner, or the set overflows (conservative refusal). If the whole
range `(0,n-1)` is order-dependent or overflows, `Error` is
`SliceError::StlRepairOrderDependentHole`:

> STL repair requires a hole triangulation independent of memory layout

The name is asserted by the two public block tests in both lanes. A patch
is never picked silently from Native's possible heap-dependent outcomes.
When the outcome set is unique, Ares emits the same triangles in the same
order as Native.

## Evidence

Two `gen/gen4.py` `spikes3d` loops (`dt3_spikes3d102.3mf`,
`dt3_spikes3d150.3mf`) were measured with Native 10 runs per lane
(official CGAL 6.2.1 and seeded CGAL 6.2):
- `dt3_spikes3d102.3mf`: official 1 STL hash, seeded 2 hashes (1 of 10 differs).
- `dt3_spikes3d150.3mf`: official 3 hashes, seeded 4 hashes.

Both are refused by Ares with the named error. The constructed models
(`flat_regular_150/250`, `sphere_150/250`, `grid_outline_150/250`,
`irregular_space_150/250`) and eight existing large-hole models had 1 hash
per lane over 10 runs. Varying every circulator start facet showed that
`sphere_150` (214 patches over 400 starts) and `hole250_wavy_sym` (109 over
400) are stable in 10 Native runs only by heap layout, so their outcome
sets overflow and they are refused too, separately named here. The other 14
stable models have a unique outcome and match Native's bytes; `hole101_wavy`
and `sphere_250` have ties in unused/losing sub-ranges but a unique root and
are repaired.

Insertion order and spatial sort do not depend on addresses or random
seeds: `boost::rand48` uses its fixed default seed, and 10,000 random loops
gave identical facet sets for range (spatially sorted), sequential and
reversed insertion, with the same aggregate hash in repeated processes.
`fill_by_extra_triangles` is deterministic for a fixed input once the
outcome-set check passes; on 10,000 random loops 4,178 took that path
(10 ties, 5 refused by the simple conservative form, 0 by the tightened
outcome set, 0 varying under starts). Over 10,000 random loops the simple
form refused 2,502, the tightened form 2,476, and 2,467 varied; no varying
loop was missed. All 100,000 differential random loops matched CGAL's facet
set exactly.

## CDT2 trace fallback

If the projected CDT2 patch is valid but tracing it fails or leaves an unused
apex, Ares continues to the DT3/cubic fallback instead of returning no patch.
This mirrors `triangulate_hole_polyline_with_cdt` returning false when a
face fails `is_valid` (`Triangulate_hole_polyline.h:1535-1539`), after which
`triangulate_hole_polyline` tries DT3/cubic (`:1597-1612`) as called from
`MeshRepair.cpp:827-831`; for loops up to 100 the same call falls directly to
the all-space cubic search (`Triangulate_hole_polyline.h:1207-1224`).

## Circle filter and hull facets

The coplanar circle filter now bounds the normal row before cancellation
(`|pq_j|*|pr_k| + |pq_k|*|pr_j|` from `|pq| <= |q| + |p|`, and likewise for
`n2`) and falls back to the exact determinant unless `|det| > 1e-9 * bound`.
The failing rounded-trigonometry quadruples now take the exact sign.

The 3D triangulation uses CGAL's explicit infinite vertex for hull facets
(`Delaunay_triangulation_3.h:1477-1517`); a hull-facet conflict is the
orientation test against the opposite finite vertex, and on the plane the
coplanar bounded-circle test. The 2D dim-2 triangulation keeps a finite
super triangle at `span * 1e24 + 1`; its coordinates are exact f64 inputs to
the exact `exact_incircle_f64` determinant (`Big`), the super triangle is
oriented positively, and because f32 inputs have at most 24-bit significands
every circumcircle through three input points has radius at most
`span * 2^48`, so the super vertices lie far outside every input circumcircle
and contribute only the hull/infinite facets. Differential facet sets on
25,000 loops for each input kind (axis-plane arcs with rounded-trig
offsets, off-plane tiny offsets, subdivided collinear borders, duplicates and
almost duplicates) are 0/25,000 against CGAL 6.2.1; before the fix they were
4,462, 4,609, 4,845 and 24,026. Closed models built with loops from the
13,916 mismatching kind 0-2 cases as holes produced no differing old/new
output or refusal, so the integration test is kept as it is.


## Candidate graph memory and observed refusals

`fill_by_extra_triangles` materializes the base Delaunay edge map plus one
entry per missing border edge and third vertex, which is quadratic in the
hole length. Ares stores only the base edge map and the missing border
edges, and generates the same sorted candidate set on demand from the base
map and the two incident missing edges per endpoint. This preserves the
patch bytes (a wavy ring hole of 5,000 vertices: 9.85 s / 95 MB, sha256
`f31ffeccfc435da4`, equal to Native; 2,500 vertices: 1.47 s / 94 MB;
10,000 vertices: 20.2 s / 90 MB; 20,000 vertices under
`ulimit -v 16000000`: 89.4 s / 117 MB, versus timeout at 100 s / 21 GB before
the change). Native on the same 20,000-vertex ring finishes in about 9
minutes and grows past 60 GB (39,692 faces); Ares now refuses holes whose
peak Delaunay cell allocation exceeds 104,652 cells by name (see ARD-0126).
The 10,000-vertex ring matches Native after the border snapping fix
(ARD-0127).

Observed Ares refusals (`SliceError::StlRepairOrderDependentHole`) on the
random box/torus/sphere generators: 14 of 300 models in one batch and 18 of
300 in another; one model from a fresh 1,000-model batch whose exact
projection makes two minimum hole outcomes tie; and 44 of 600 models in a
later box/torus/sphere/two-shape batch. Whether each tie comes from slot
order inside one block or from addresses of different blocks is the subject
of the cell-order probe.
