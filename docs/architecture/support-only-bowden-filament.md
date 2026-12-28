# Support-only filaments stay on the Bowden nozzle

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):
- `GCode/ToolOrdering.cpp:1573-1600` (`7c74e7d6`): `get_filament_usage_types`
  marks each physical filament ModelOnly, SupportOnly or Hybrid from the print
  objects' expanded model and support-interface filaments.
- `GCode/ToolOrdering.cpp:1629-1640`: full config `has_filament_switcher`
  raises the AMS capacity.
- `GCode/ToolOrdering.cpp:1641-1644,1688`: `prefer_non_model_filament` is true
  for Bowden extruders.
- `FilamentGroup.cpp:383-387`: BestCost adds `SUPPORT_PREFER_REWARD` (100)
  for each SupportOnly filament placed on a preferred nozzle group.
- `GCode/ToolOrdering.cpp:1803-1812`: `apply_master_extruder_preference` never
  swaps a support-only filament off a Bowden extruder.

## Rust boundary

- `filament_group/mod.rs`: `FilamentUsageType`, Input carries usage types;
  master-extruder swap checks support-only filaments on Bowden heads.
- `filament_group/context.rs`: store usage types and per-head
  `prefer_non_model` from `extruder_type`; the raw option reader already takes
  `has_filament_switcher` from the full project config.
- `filament_group/enumeration.rs`, `enumeration/manual.rs`: add the +100
  support preference reward in the group enumeration candidates.
- `tool_ordering/recommend.rs`: compute usage types from each object's
  filaments and support selectors, with mixed-slot expansion.

## Verification

`crates/ares-cli/tests/orca_parity/support_only_bowden_filament.rs`: rewrites
the X2D three-object fixture so filament 3 is support-interface only, with a
flush matrix that would otherwise prefer placing it on the Direct Drive head,
and compares `; filament_map` with official v2.5.5; the model-filament control
keeps its grouping.
