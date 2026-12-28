# Type 1 tower travel with an empty change G-code

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`src/libslic3r/GCode.cpp:1518-1531`: after a Type 1 tower tool change with no
`change_filament_gcode`, the head can still be over the part (or wherever a
firmware `Tn` left it). When the physical extruder changes, or when the change
does not finish the first tool change / joins the tower layer below, the
emitter travels to the tool-change start on the tower before the first wipe.
Commit `b8b5b1cc` (v2.5.5 #18538) adds this travel, including for firmware
`Tn` extruder switches.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/state.rs`: carries
  the `layer_joined` flag used by joined layers (default false).
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs`:
  computes `extruder_changes` and `tool_may_travel` like v2.5.5, and when the
  change G-code is empty emits the start-position travel before the wipe
  (`!priming && (extruder_changes || (!nozzle_change && (!finish_first ||
  joined_below_layer)))`).

## Verification

`crates/ares-cli/tests/orca_parity/type1_empty_change_travel.rs`: rewrites
`bbl-type1-tower/enabled.3mf` with an empty change G-code and a type 1 tower,
and compares the generated G-code with official v2.5.5.
