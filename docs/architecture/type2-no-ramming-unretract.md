# Type 2 tower: skip unretract when the outgoing tool does not ram

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`src/libslic3r/GCode.cpp:1729-1778`, `GCode/WipeTower.hpp:178-184`,
`GCode/WipeTower2.cpp:1459-1461`: a Type 2 tool change result sets
`unretract_on_arrival = tool_ramming_enabled(old_tool)`. When the outgoing
tool does not ram (`single_extruder_multi_material && enable_filament_ramming`
or `filament_multitool_ramming`), the tower travel / descent uses `unlift()`
only instead of `unretract()`; the outgoing tool is still retracted and stays
retracted for the change. Commit `6b94c488` (v2.5.5 #18433) skips the double
retract/unretract.

## Rust boundary

- `wipe_tower/result.rs`: `ToolChangeResult.unretract_on_arrival` default true.
- `wipe_tower/tool_change.rs`: Type 2 tool changes set it from the old tool's
  ramming condition (SEMM + ramming or multitool ramming).
- `wipe_tower/emit.rs`: computes `unretract_on_arrival = result field ||
  priming || new_tool is None || !needs_change` and passes it to travel and
  descent; `motion/tower.rs` travel/change_z skip the unretract when false.

## Verification

`crates/ares-cli/tests/orca_parity/type2_no_ramming_unretract.rs`: rewrites
`bbl-type1-tower/enabled.3mf` to type 2, no SEMM, no ramming, tool change on
wipe tower on, and compares the `CP TOOLCHANGE` retract/unretract moves with
official v2.5.5; a ramming control stays unchanged.
