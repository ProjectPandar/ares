# Cross Hatch sparse infill smoothing

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) admits
Cross Hatch at any multiline count in `src/libslic3r/PrintConfig.hpp:179–201`.
`Fill/Fill.cpp:1017,1036–1044` converts the regional percentage to a fraction
for internal infill. Both `Layer::make_fills` and
`Layer::generate_sparse_infill_polylines_for_anchoring` forward this factor
and the print resolution (`Fill.cpp:1365,1424–1440,1566,1648–1663`).
`FillBase.hpp:102–104` scales the resolution to the coordinates of the path.

`FillCrossHatch::_fill_surface_single` (`FillCrossHatch.cpp:186–240`)
generates repeat or transition lines and translates them by the aligned
bounding box minimum. It rounds the corners of these lines before multiline
expansion, clipping, short-path removal, connection and rotation back.
Straight repeat lines have no corners to round.

`FillCornerSmoothing.hpp:17–31,49–58,126–132` and
`FillCornerSmoothing.cpp:210–248,253–303` treat each line as an open path.
The reach is half the shorter adjoining leg times the sanitized factor.
The endpoints stay fixed. Zero smoothing and paths shorter than three points
pass through unchanged. Cross Hatch uses the default uncapped reach and no
corner filter.

## Rust boundary

`project_slice/group_fills/params/projection.rs` already projects both
values. The printed path in `project_slice/fill_entities/crosshatch.rs` and
the anchor path in `project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs`
drop them when building `CrossHatchFillParams`. Carry both values into
`fill/cross_hatch.rs` and use `fill::corner_smoothing::smooth` on each
translated polyline with tolerance `resolution / scale.factor()` before
`multiline_offset::apply`. Preserve body selection, overlap, pattern phase,
clipping and connection. Other pattern kernels and the shared smoother
remain unchanged.

## End-to-end checks

Use Native to export `tests/parity/adaptive-cubic-bodies/mk4-stock.3mf`.
The saved project selects Cross Hatch. Exercise 10%, 50% and 100% smoothing,
then 50% with two lines, with 0.04 mm resolution, and with two lines and
separate infill bodies. For each case, compare the direct slice flags on
the Native save and a second Native export with those flags followed by a
slice without overrides. Compare the complete ordered G-code against live
Native, allowing only the generator line to differ. Include the public API
and CLI on the resaved inputs and the CLI on the direct overrides. Retain
existing zero-smoothing and infill coverage in both parity lanes.
