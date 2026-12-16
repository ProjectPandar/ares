# Corner smoothing for Concentric infill

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) enables
Concentric smoothing for all line counts (`src/libslic3r/PrintConfig.hpp:179–201`).
`Fill/Fill.cpp:1016–1017,1036–1044` converts the regional percentage to a
fraction for internal infill. `Layer::make_fills` and
`Layer::generate_sparse_infill_polylines_for_anchoring` forward that factor
and the print resolution (`Fill.cpp:1365,1423–1440,1566,1647–1678`).

`FillConcentric::_fill_surface_single` builds closed rings by contracting the
domain and applying successive offsets. It rounds every ring before the
outside-in union (`Fill/FillConcentric.cpp:37–80`). The sparse branch of the
thick-polyline overload delegates to this same routine (`:196–200`).

`FillCornerSmoothing.cpp:210–248,250–282,305–322` caps reach at half the
integer ring pitch supplied by Concentric. The shared smoother also limits
reach to half the shorter adjoining leg times the sanitized factor. The last
vertex precedes the first and the first follows the last in the input stream.
Discard these two extra emissions so both end vertices can round. Remove
adjacent duplicates after rounding coordinates with `floor(x + 0.5)` and
drop a repeated closing vertex. Disabled smoothing and rings with fewer than
three points pass through unchanged.

Concentric loops receive no later clip against the region. To avoid cutting
across a wall, `FillConcentric.cpp:59–76` checks a chord from the incoming
leg at the chosen reach to the outgoing leg at the same reach. At fractions
0.25, 0.5 and 0.75, truncate the interpolated coordinates toward zero.
Each sample must lie in at least one region from the original contraction.
`ExPolygon.hpp:61`, `ExPolygon.cpp:115–125` and `Polygon.cpp:768–775` include
contour and hole boundaries and exclude hole interiors. A failed sample
keeps the corner sharp.

## Rust boundary

Pass the projected factor and resolution through `project_slice/fill_entities/concentric.rs`
and `project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs`.
`project_slice/fill_entities/ironing.rs` keeps the defaults of zero smoothing
and 0.0125 mm resolution (`Fill.cpp:1814–1816`, `FillBase.hpp:75,102–104`).

In `fill/concentric_sparse.rs`, retain the contracted regions for containment
and replace the direct handoff to `union_contours` with closed-ring smoothing.
Use the existing integer point-in-polygon predicate for hole interiors.
Extend `fill/corner_smoothing.rs` with polygon wrapping and a borrowed corner
filter. `corner_smoothing/shapes.rs` supplies the cached vertices together so
the filter runs once per eligible corner. `plane_path/smoothing.rs` carries
the smoother lifetime. Keep the curve calculation, open paths, ring pitch,
ordering, multiline expansion, clipping and solid Arachne generation unchanged.

## Parity checks

Use Native to export `tests/parity/adaptive-cubic-bodies/mk4-stock.3mf`.
Exercise one line at 10%, 50% and 100%, one line at 50% with 0.04 mm
resolution, two lines at 50% and three lines at 50% with separated infills.
The 100% case exercises the containment veto. Compare direct CLI overrides
and a second Native export with matching flags. Slice the unchanged export
in Native, the Ares API and the Ares CLI without overrides. Compare ordered
G-code allowing only the generator line to differ. Run the infill cohort in
both parity lanes.
