# G-code emission v2.5.5 rewrite slice

Target: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
This slice ports package D of the 2.5.0 to 2.5.5 move. Each section names the
upstream file and v2.5.5 commit and the Ares destination boundary; tower and
sliver-layer hunks in `GCode.cpp` stay with package C.

## `ef8348ff` — omit `bed_temperature_formula` for non-BBL printers

- Upstream: `GCode.cpp:8397-8408 (v2.5.5)` `GCode::append_full_config`;
  `Print::is_BBL_printer` (`Print.hpp:1353-1354`).
- Ares destination: `options/config_export/writer.rs::write_config_block` and
  `options/config_export/full_config.rs::write_entries`; the caller already
  computes the printer identity used by the runtime tail.
- Included: the full-config config block omits `bed_temperature_formula` when
  the applied printer is not a Bambu Lab printer; Bambu Lab printers keep the
  key. Slicing still uses the option.
- Deferred: none.

## `90979fda` — write the T command before filament start G-code

- Upstream: `GCode.cpp:11029-11081 (v2.5.5)` single-extruder branch of
  `GCode::set_extruder`; same order as the multi-extruder branch.
- Ares destination: `project_slice/gcode_emit/tool_transition.rs`
  (`set_extruder`, shared `append_semm_temperature`),
  `layer_gcode/startup.rs` (initial non-BBL selection) and
  `motion/tool_selection.rs::toolchange` (returns whether a command was
  written so IMEX suppression and empty commands skip the M104).
- Included: the single-extruder path writes `T<n>` (when the writer emits
  one), syncs the active config, re-sends the nozzle temperature for
  single-extruder multi-material without a prime tower, then renders
  filament start G-code and pressure advance. BBL initial selection and
  single-filament prints without a T command are unchanged.
- Deferred: none.

## `3eb2d3ca` — travel back from a lift at the lifted height, then descend

- Upstream: `GCode.cpp:10491,10643-10680 (v2.5.5)` travel routing and
  `GCodeWriter.cpp:1107-1142 (v2.5.5)` `travel_to_xyz`; exclusion routing
  starts at the live writer height (`GCode.cpp:10494`).
- Ares destination: `motion/exclusion.rs::route_travel`,
  `motion/path/start_travel/approach/move_emit.rs` (descend after XY
  when the lifted nozzle ends lower with a known position and an XY move).
- Included: a lifted nozzle keeps its height over a detour and only
  descends at the target; the Z move is timed from the target XY.
- Deferred: none.
