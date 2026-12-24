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
