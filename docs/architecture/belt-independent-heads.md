# Independent physical heads on a belt printer

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) aggregates tool demand across placements in `src/libslic3r/GCode/ToolOrdering.cpp:557–615`. In `get_recommended_filament_maps` (`:1752–1807`) an ordinary non-BBL multi-extruder printer maps filament index to physical extruder index before considering automatic grouping. `Print::update_filament_maps_to_config` publishes the resulting maps (`Print.cpp:4656–4676,4701–4719`).

The CLI compares the original and merged nozzle vectors, and rebuilds the flush matrix on an absent matrix or a changed input that requires a rebuild (`src/OrcaSlicer.cpp:1824–1836,3336–3340,3417–3442,3851–3866`). It sizes the matrix to `colours² × heads`, extends multipliers, and fills the segments from the configured nozzle datasets (`:3944–4019`). `GCode::append_full_config` scales and rounds the segments and rejects a malformed supplied matrix when there is no rebuild (`src/libslic3r/GCode.cpp:8272–8298`).

## Rust scope

`crates/ares-core/src/project_slice/belt.rs` and `belt/filament_admission.rs` admit the complete independent-head case: two physical Standard heads with complete drive, variant-ID and dataset columns, one nozzle per head, non-BBL Auto For Flush, and two plain PLA slots assigned to distinct ordinary model parts in by-layer order. Each object uses its assigned filament for all extrusion roles. Preserve existing single-head admission and the logical and physical slot bounds. Support, brim, active purge, painted or mixed material, dynamic maps, custom plate tool events, nozzle clusters, incomplete head columns, non-identity mapping modes, and other previously excluded configurations are outside this slice.

No changes to `options/flush_matrix.rs`, `options/project_variants/filament_maps.rs`, or `gcode_emit`: the existing rebuild, static map write-back, motion, and footer already produce the reference result for the complete independent-head input. A malformed supplied matrix still reaches the existing validation; do not pad it to force acceptance. Do not replicate unchecked indexing of underspecified hardware vectors. Mixed-component config validation and grouping or footer behavior with a nozzle cluster are separate upstream boundaries.

## Public CLI parity

Use standalone synthetic 3MF inputs derived from the distinct belt placements fixture. Run the same two-part geometry using the standard parity configuration and the IdeaFormer IR3 V2 stock profile with the explicit independent-head hardware and material settings. Both Native lanes must print wall extrusion on T0 and T1, publish physical map `1,2` and nozzle map `0,1`, and agree with Ares over full ordered G-code. Include rejection witnesses for unadmitted head or mapping configurations and for the wrong-size matrix with no rebuild trigger.
