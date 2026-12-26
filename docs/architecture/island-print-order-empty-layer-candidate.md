# Island Print Order With Empty Leading Layer Candidate (`PrintObject.cpp` / `GCode.cpp:8924`)

## Upstream Source Boundary
- **Files**: `OrcaSlicer/src/libslic3r/PrintObject.cpp`, `OrcaSlicer/src/libslic3r/GCode.cpp:8915-8926`
- **Behavior**: When a `PrintObject` has `layer_config_ranges.xml` splitting its Z span into multiple `LayerRangeRegions`, an object that sits above the lowest height range (for example, a floating object at `z > 1.0` with a range `[1.0, 2.5]`) produces a leading `layer_candidates[0]` with an empty `model_parts` vector. Upstream does not index an empty leading range; slicing proceeds to normal validation and emits the standard floating-object error (`rc = 156` / `result.json`).

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/island_print_order.rs` (`prepare`)

## Root Cause & Replacement
`island_print_order::prepare` previously indexed `traversal.print_object_config(index).0.layer_candidates[0].model_parts[0].region.is_infill_first.0` unconditionally, panicking with `index out of bounds: the len is 0 but the index is 0` (`rc = 101`) whenever the first `layer_candidates` entry had no intersecting model parts.

Resolve `is_infill_first` from the first non-empty `model_parts` entry across `layer_candidates`, falling back to `all_regions.first()` and `false`, so floating objects with `layer_config_ranges.xml` reach the normal Native-parity `rc = 156` validation error instead of panicking.

## Scope
- **Included**: Panic-free `is_infill_first` lookup in `island_print_order::prepare` and parity coverage for floating objects with `layer_config_ranges.xml`.
- **Deferred**: Other `bbs_3mf.cpp` XML leniency slices are handled in their own commits.
