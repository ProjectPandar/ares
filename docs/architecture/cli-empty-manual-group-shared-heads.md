# Empty Nozzle Manual group publishes an empty layered map

## OrcaSlicer v2.5.0 boundary

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/GCode/ToolOrdering.cpp:3105-3112` stores the grouping result
  on the print even when it is the empty `LayeredNozzleGroupResult` returned by
  `get_recommended_filament_maps` for a mis-sized Nozzle Manual map. `GCode.cpp:3421`
  and `:10900-10918` copy that result's empty extruder map into the writer at
  layer 0. `Extruder.cpp:39-46` returns extruder id 0 for every filament whose
  index is beyond the (empty) map, so all shared retraction state lives on one
  physical head; `Extruder.cpp:48-130` shares the retraction counters through
  `m_share_retracted`.
- `Print.cpp:5310` passes the same empty layered group to the type-1 wipe
  tower; `ToolOrdering.cpp:1846-1855,1859-1880` keeps the empty group result
  rather than no result when a manual group has no nozzles.
- `OrcaSlicer.cpp:6809` writes the manual plate map from the input map, and
  `:7117-7130` writes the engine-resolved map back to the plate only for the
  automatic modes. A Nozzle Manual slice therefore exports the saved short
  `filament_maps` value, not the runtime padded extruder map.

## Rust boundary

- `recommend.rs` leaves `ordering.layered_group` as `None` when the manual
  grouping has no groups. Publish `LayeredNozzleGroupResult::default()` in that
  case, matching the non-null empty result retained by Native.
- `motion/extruder_registry.rs` leaves each filament's physical head unchanged
  when the layer map has no nozzle entry. `Extruder::extruder_id()` falls back
  to 0 for ids beyond the map size, so set the physical head to 0 for absent
  entries.
- `wipe_tower/type1/planning.rs` passed `None` when the ordered nozzle list was
  empty; pass the empty layered group instead so tower tool changes and flush
  lookup use the same empty map.
- `project/export/sliced/plate_maps.rs` used the runtime resolved extruder map
  for every manual-head CLI plate. Keep that only for automatic modes; for a
  manual head export the saved/extra map when present.

## Verification

Use `filament-group-flush-mechanisms/h2c_auto_flush_h2c_thirteen_defined_xy.3mf`
with `filament_is_support` cleared and CLI options `--filament-map-mode
'Nozzle Manual' --filament-map 2 --filament-volume-map 1 --filament-nozzle-map 0
--prime-tower-skip-points=0`. Native and Ares must match the process status,
stdout, stderr, result report, every plate archive member (normalizing only the
generated-by header line) including `slice_info.config`'s short
`filament_maps = 2`, and the full G-code.
