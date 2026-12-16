# No-rack automatic grouping with detailed physical nozzle inventory

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) builds a physical nozzle list from `extruder_nozzle_stats` even when `extruder_max_nozzle_count` is one per extruder. Automatic grouping enumerates assignments to that expanded list. When the maxima do not enable the multi-nozzle result, `ToolOrdering` still reads the solver's physical nozzle IDs through the separate two-entry default nozzle list.

## Source and Rust boundary

The source paths below start at `src/libslic3r`. The Rust paths start at `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/`.

1. `GCode/ToolOrdering.cpp:1506–1527,1553–1557` uses the configured maximum only when a head's parsed statistics are absent or empty. For populated concrete heads it looks up the nominal volume; a missing key gives zero. A populated Hybrid head emits every keyed volume and count. `MultiNozzleUtils.cpp:25–40` sorts groups and assigns dense IDs only to positive nozzle counts. In `context/inventory.rs`, remove the single-reported-nozzle rejection and keep this per-head expansion.
2. `GCode/ToolOrdering.cpp:1640–1644` rejects an empty effective nozzle list before any grouping path. In `context.rs`, reject only an empty expanded list. Preserve the existing limits, filament-type, switcher, dynamic-map and mixed-slot boundaries, including declaration limits derived from the expanded physical volumes rather than only nominal head volumes.
3. `GCode/ToolOrdering.cpp:1763–1767,1807–1808,1831–1841,1877–1880` selects the nozzle-centric solver for automatic requests and passes custom sequences only when the configured maxima have no multi-nozzle head. `FilamentGroup.cpp:955–972,334–340,391–415,1090–1130,1314–1329` enumerates or clusters over the expanded physical list. In `enumeration.rs` and `sequence.rs`, run no-rack automatic grouping over a non-default expanded list, score physical nozzle-group assignments, and retain custom-sequence handling.
4. `GCode/ToolOrdering.cpp:1846–1855,1859–1880,1901–1916` applies the master-extruder preference only in Auto For Flush and wraps the no-multi-nozzle result with `build_default_nozzle_list`. `MultiNozzleUtils.cpp:142–215,319–369` bounds-checks published nozzle IDs against that selected list. In `mod.rs`, apply the master preference only in Auto For Flush and publish no-rack results through the two-entry default groups with out-of-range IDs yielding extruder map zero, volume map -1 and nozzle map -1. Multi-nozzle maxima keep the expanded list.

## Scope and verification

This change covers static automatic grouping with detailed statistics under one-nozzle-per-head maxima. It preserves rack multi-nozzle grouping, empty-AMS Match failure, manual and Nozzle Manual paths, TPU dispatch, switchers, dynamic maps, mixed slots and volume filters. Existing static two-group behavior remains unchanged when the expanded list matches the default groups.

Use Native-saved H2C fixtures containing populated concrete and Hybrid statistics, the two-plate static control and existing rack manual projects. Run both public slicing lanes. The detailed-inventory cases must match Native on the emitted `filament_map`, `filament_map_2`, `filament_nozzle_map`, `filament_volume_map` and normalized report fields, without comparing whole G-code headers. Controls must retain their current maps and reports.
