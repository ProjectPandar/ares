# Preserve region perimeter order when estimating curl

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) builds
one ordered list of external perimeter segments per layer. In
`src/libslic3r/Support/SupportSpotsGenerator.cpp:132–176,181–185,200`,
`estimate_malformations` traverses regions and each region's flattened
perimeters. `ExtrusionEntityCollection.cpp:129–150` preserves the order
of the children. The full segment list becomes the next layer's distance
tree, including the zero-length segment at each entity's first point.

`AABBTreeLines.hpp:172–204,336–350` and `AABBTreeIndirect.hpp:129–215,557–636`
partition lines by centroid and retain the first visited line at the minimum
distance. Two lines meeting at a corner can be equally close to a new
segment's midpoint and carry different curl heights. The selected height
feeds `estimate_curled_up_height` (`SupportSpotsGenerator.cpp:93–129`).
Changing the input order can therefore change the artificial overhang
distance and the rounded speed on ordinary and sloped outer walls
(`GCode/ExtrusionProcessor.hpp:594–611,647–708`, `GCode.cpp:9693–9769,10186–10233`).

## Rust boundary

`crates/ares-core/src/project_slice/extrusion_islands.rs` assigns a unique
`source_order` to each perimeter collection before grouping it by island.
In `curl_estimation.rs::external_entities`, replace island traversal order
with that original collection order for the estimator. Keep each collection
paired with its region so it retains the region's nominal flow width.
Preserve the order of paths and points within collections.

Leave island print order, distance-tree traversal, curvature and height
arithmetic, scarf speed limits, interpolation and G-code emission unchanged.

## End-to-end comparison

Use Native to save `tests/parity/adaptive-cubic-bodies/mk4-stock.3mf`, then
resave it with one of the following changes per case. Slice the resulting
project without overrides in Native and Ares. Compare ordered G-code with
only the generator line normalized, including standalone feedrates and M73.

| Setting | Value |
|---|---|
| `filament_shrinkage_compensation_z` | `150%` |
| `overhang_4_4_speed` | `15` |
| `precise_outer_wall` | `0` |
| `seam_slope_type` | `external` |
| `wall_maximum_resolution` | `0.25` |
| `wall_sequence` | `outer wall/inner wall` |

Run both official and seeded references. Preserve the existing curl,
overhang, seam and scarf comparisons in each lane.
