# By-object filament map publication and config write-back

Source boundary: `OrcaSlicer/src/libslic3r/Print.cpp:3670-3744`,
`ToolOrdering.cpp:3023-3091`, `ToolOrdering.cpp:479-501`,
`Print.cpp:4626-4759`, and `bbs_3mf.cpp:752-777` (all v2.5.0 `40ecc66f7`).

`Print::process` gathers the sequential per-object tool orderings and computes
the multi-nozzle grouping result in every filament-map mode
(`Print.cpp:3683-3695`, `Print.cpp:3715-3716`). The grouping result is stored
on the print (`set_nozzle_group_result`) before G-code export so runtime nozzle
placeholders, processor nozzle occupancy, wipe-tower planning, and the exported
3MF `slice_info.config` nozzle stamps read that one published result. Only when
`map_mode < fmmManual` does that path merge the derived maps back into the print
config (`Print.cpp:3721-3741`). In manual modes the saved map values stay in the
config block while the separate grouping result still publishes the resolved
assignment.

By layer, `ToolOrdering::reorder_extruders_for_minimum_flush_volume` owns the
grouping and writes the maps back in every mode
(`ToolOrdering.cpp:3063-3091`). A single-object by-object print takes the same
write-back path through the per-object ordering because the `not_sequential`
predicate admits `objects.size() == 1`
(`ToolOrdering.cpp:3023-3024`, `ToolOrdering.cpp:3057-3058`,
`ToolOrdering.cpp:3078-3091`). Multi-object by-object prints keep the early
`Print.cpp` gate, so manual modes leave the config maps unchanged.

The resolved project carries one published grouping-result field
(`published_maps`), populated whenever static grouping runs (automatic,
`Manual`, and `NozzleManual`, one or several objects). Its readers are the
first-layer placeholder map lookup, process nozzle assignments, processor
preheating and slot tracking, type-1 wipe-tower planning, and both
`archive/slice_info.rs` nozzle readers. Settings-map readers keep reading the
project settings; only `placeholders/manual_nozzle.rs::insert_maps` checks the
map mode to preserve the template map override behavior in `NozzleManual`.

## Included behavior

- Skip the `filament_map`, `filament_volume_map`, and `filament_nozzle_map`
  config write-back for multi-object by-object prints in manual modes; keep
  auto-mode by-object and all by-layer write-backs.
- Publish the grouping result independently of the config write-back for every
  static grouping path, including by-object prints that skip map write-back and
  manual single-head sequential prints. Runtime readers and 3MF `slice_info`
  export read that published result.
- Preserve the single-object by-object write-back behavior and the dynamic
  regroup path (`Print.cpp:3790-3803`).

## Deferred behavior

- None. The slice-used filament list and origin-travel rules are covered by a
  separate document.
