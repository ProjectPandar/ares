# Corner smoothing for Lightning infill

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) enables
Lightning smoothing at every line count (`src/libslic3r/PrintConfig.hpp:179–201`).
`Fill/Fill.cpp:1016–1017,1036–1044` converts the regional percentage to a
fraction for internal infill. `Layer::make_fills` and
`Layer::generate_sparse_infill_polylines_for_anchoring` pass the factor,
resolution, line count and density to the filler. Both convert the density
percentage to a fraction in double precision before narrowing to float
(`Fill.cpp:1365,1423–1440,1566,1647–1678`).

`FillLightning::Filler::_fill_surface_single` rounds the open branches from
`Layer::convertToLines` before multiline expansion, intersection and connection
(`Fill/FillLightning.cpp:25–46`). The branch width is the scaled spacing times
the line count. For a single line, the maximum reach is half the branch spacing,
computed by dividing that width by the density fraction floored at `1e-4` and
halving the result. For multiple lines, the maximum reach is half the branch
width so adjoining outlines stay connected.

`FillBase.hpp:101–104` scales the resolution to point units.
`FillCornerSmoothing.hpp:17–31,48–58,126–132` and
`FillCornerSmoothing.cpp:210–303` limit the reach to the smaller of that
positive cap and half the shorter adjoining leg times the sanitized factor.
A zero cap leaves the reach unlimited. Endpoints stay fixed even if they
coincide. Hairpins stay sharp. Disabled smoothing and paths with fewer than
three points pass through unchanged.

## Rust boundary

`project_slice/group_fills/params/projection.rs` already supplies the factor
and resolution. Share `smooth_branches` between `project_slice/fill_entities/lightning.rs`
and `project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms_tail/lightning.rs`.
Replace the direct handoff from tree conversion to multiline expansion with
capped smoothing through `fill/corner_smoothing.rs`. Keep the existing curve
calculation, uncapped patterns, tree construction, overlap, clipping and
connection behavior. Closed polygon smoothing belongs to the Concentric path.

## Parity checks

Export `tests/parity/adaptive-cubic-bodies/mk4-stock.3mf` with Native. Exercise
one line at 10%, 50% and 100%, one line at 50% with 0.04 mm resolution, and
two lines at 50%. The 100% and two-line cases exercise the spacing and width
caps respectively. Compare direct CLI overrides and a second Native export
with the same settings. Slice the unchanged second export without overrides
in Native, the Ares API and the Ares CLI. Compare ordered G-code allowing only
the generator line to differ. Run the infill cohort in both parity lanes.
