# Non-BBL multi-extruder static filament maps publish with mixed slots

## Upstream boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:1799-1805`
  (`ToolOrdering::get_recommended_filament_maps`): for non-BBL multi-extruder
  printers (`has_multiple_extruder && !print->is_BBL_printer()`), returns the
  trivial per-filament assignment `ret[i] = i` for `i < extruder_nums` and
  `master_extruder_id` for extra slots (for example `[0, 1, 0]` for 3 filaments
  on a 2-extruder IDEX printer) without gating on `filament_is_mixed`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:3054-3086`: writes the
  derived `filament_map`, `filament_volume_map`, and `filament_nozzle_map` back
  to print config via `Print::update_filament_maps_to_config`.

## Rust boundary

- `crates/ares-core/src/options/project_variants/filament_maps.rs:51-56`
  (`update_static_filament_maps`): previously returned `Ok(None)` whenever
  `mixed && physical_count > 1`, skipping write-back on non-BBL multi-extruder
  projects containing a mixed filament slot and leaving `filament_nozzle_map`
  and `filament_volume_map` at their single-element defaults (`1` and `0`).
- Fix: remove the `mixed && physical_count > 1` early bailout in
  `update_static_filament_maps` so static write-back matches
  `ToolOrdering.cpp:1752-1805,3054-3086`.

## Included and deferred

- Included: allowing `update_static_filament_maps` to write `filament_map`,
  `filament_volume_map`, and `filament_nozzle_map` when `filament_is_mixed`
  contains an active mixed slot on multi-extruder printers handled by the static
  path.
- Deferred: BBL multi-head automatic grouping with mixed slots (handled by
  `tool_ordering/filament_group`).
