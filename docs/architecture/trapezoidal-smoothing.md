# Corner smoothing for multiline trapezoidal infill

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) enables
corner smoothing for Grid, Triangles, Tri-hexagon and Cubic when the line
count exceeds one (`src/libslic3r/PrintConfig.hpp:179–201`). Tri-hexagon
maps to `ipStars` (`PrintConfig.cpp:321`). `Fill/Fill.cpp:1016–1017,1036–1044`
converts the regional percentage to a fraction for internal infill.
`Layer::make_fills` and `Layer::generate_sparse_infill_polylines_for_anchoring`
forward the factor and print resolution (`Fill.cpp:1365,1424–1440,1566,1648–1663`).

`Fill/FillRectilinear.cpp:3529–3533,3569–3573,3589–3592,3606–3608`
selects `FillRectilinear::fill_surface_trapezoidal` modes 0 through 3.
After placing the rows, the routine rounds the open centerlines. It then
crops them against the surface expanded by half the total wall thickness
and builds the multiline outlines (`:3100–3111,3418–3437`). Rounding after
the crop could shorten an adjoining leg used to compute the corner reach.

`FillBase.hpp:101–104` scales the resolution to point units. The open path
smoother keeps endpoints fixed and allows each corner to reach half the
shorter adjoining leg times the sanitized factor. These patterns use no
additional distance cap or containment filter. Zero smoothing and paths
with fewer than three points pass through unchanged
(`FillCornerSmoothing.hpp:17–31,48–58,126–132` and
`FillCornerSmoothing.cpp:172–191,210–248,250–303`).

## Rust boundary

`project_slice/group_fills/params/projection.rs` already projects both
settings. The Grid, Triangles, Stars and Cubic constructors under
`project_slice/fill_entities` serve printed paths and the anchor callers in
`prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs`. Forward both
values through their `fill/*_trapezoidal.rs` surface geometry records.
Replace the zero-factor assumption in `fill/trapezoidal_tail.rs::finish`
with `fill::corner_smoothing::smooth` on each positioned row, using
`resolution / scale.factor()` before the first intersection. Keep the
existing smoother, row phase, overlap, clipping, connection, single-line
paths and other patterns unchanged.

## Parity checks

Export the tracked `tests/parity/adaptive-cubic-bodies/mk4-stock.3mf` with
Native. Test each pattern at two lines and 50% smoothing. Also exercise
Triangles at 100%, Tri-hexagon at 0.04 mm resolution and Cubic with three
lines and separated infills. For each case, compare direct CLI overrides
and a second Native export with those flags sliced without overrides.
Check both the API and CLI on the resaved project. Compare complete ordered
G-code with live Native, allowing only the generator line to differ.
Run the existing infill cohort in both parity lanes.
