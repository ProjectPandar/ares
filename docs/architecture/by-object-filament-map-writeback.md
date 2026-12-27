# By-object filament map publication and config write-back

Source boundary: `OrcaSlicer/src/libslic3r/Print.cpp:3670-3744`,
`ToolOrdering.cpp:3023-3091`, `ToolOrdering.cpp:479-501`, and
`Print.cpp:4626-4759` (all v2.5.0 `40ecc66f7`).

`Print::process` gathers the sequential per-object tool orderings and computes
the multi-nozzle grouping result in every filament-map mode
(`Print.cpp:3683-3695`, `Print.cpp:3715-3716`). The grouping result is stored
on the print (`set_nozzle_group_result`) before G-code export so runtime nozzle
placeholders, processor nozzle occupancy, and per-layer map lookups read it.
Only when `map_mode < fmmManual` does that path merge the derived maps back into
the print config (`Print.cpp:3721-3741`). In manual modes the saved map values
stay in the config block while the separate grouping result still publishes the
resolved assignment.

By layer, `ToolOrdering::reorder_extruders_for_minimum_flush_volume` owns the
grouping and writes the maps back in every mode
(`ToolOrdering.cpp:3063-3091`). A single-object by-object print takes the same
write-back path through the per-object ordering because the `not_sequential`
predicate admits `objects.size() == 1`
(`ToolOrdering.cpp:3023-3024`, `ToolOrdering.cpp:3057-3058`,
`ToolOrdering.cpp:3078-3091`). Multi-object by-object prints keep the early
`Print.cpp` gate, so manual modes leave the config maps unchanged.

Ares currently writes the grouping maps into the applied config in both
orders (`tool_ordering/filament_group/mod.rs:225-270` and
`tool_ordering/recommend/manual_nozzle.rs:140-160`), and the config exporter
prints those applied maps (`options/config_export/full_config.rs:323-346`).
That leaks `filament_map`, `filament_volume_map`, and `filament_nozzle_map`
write-backs into by-object manual config blocks.

## Included behavior

- Skip the `filament_map`, `filament_volume_map`, and `filament_nozzle_map`
  config write-back for multi-object by-object prints in manual modes; keep
  auto-mode by-object and all by-layer write-backs.
- Keep publishing the grouping result independently of the config write-back.
  Runtime consumers (nozzle placeholders, process nozzle assignments, processor
  nozzle occupancy, and preheating paths) read the published grouping maps;
  config placeholders continue to read the applied config maps, matching the
  upstream split.
- Preserve the single-object by-object write-back behavior and the dynamic
  regroup path (`Print.cpp:3790-3803`).

## Deferred behavior

- None. The header slice-used filament list is covered by a separate change.
