# A1: pending lift after a timelapse tool change keeps layer Z

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:6508-6516` marks the writer position unclear and
  adopts the last Z in the timelapse template (`set_position` changes only
  `m_pos(2)`; `GCodeWriter.hpp:130` leaves `m_lifted` untouched).
- `src/libslic3r/GCode.cpp:11348-11372` emits the toolchange retract/eager
  lift, renders `change_filament_gcode`, again marks the position unclear and
  adopts the template's last Z. The pending hop for the following travel wins
  over the older template lift in `GCodeWriter::travel_to_xyz`
  (`GCodeWriter.cpp:1001-1094`): the raised destination is an explicit XYZ
  move, then the residual lift is cancelled on the destination Z, never
  below it.
- `src/libslic3r/GCodeWriter.cpp:1096-1105,1541-1550` keeps `m_lifted` as the
  raised-above-nominal distance and `unlift` subtracts it from the current
  `m_pos(2)`.

Included: the `template_lifted` travel branch in the first-travel approach
when a new pending lift exists consumes that lift instead of treating the
template lift as a pure-XY travel. Deferred: toolchange retraction ordering
and unrelated template/tower motion.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/timelapse.rs:80-85` adopts
  the template Z and records `template_lifted`, leaving the lift amount as
  upstream does.
- `crates/ares-core/src/project_slice/gcode_emit/tool_transition/change.rs:110`
  adopts the custom change template's last Z without clearing the older lift.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/move_emit.rs:97-112`
  takes the template pure-XY branch even when `lifted_for_travel` is true. It
  then leaves the stale lifted amount to subtract from the lowered writer Z.
  Add `!lifted_for_travel` so the existing `lifted_amount > 0` branch
  (`:113-135`) consumes the pending lift and emits the raised XYZ move, after
  which the normal post-travel restatement descends to layer Z.

## Verification

New Native-backed parity case slices the saved project fixture
`tests/parity/sweep-parity/a1-timelapse-toolchange.3mf` (A1 mini 0.2 nozzle,
0.10 mm Standard process with `inner_wall_filament_id=2`, two stock PLA
filaments, timelapse and prime tower active) in both lanes and compares the
complete generated G-code and report against Native. It covers the toolchange
at layer Z 0.4 mm with a 0.4 mm hop; before the change Ares emits `G1 Z0`
where Native keeps `G1 Z.4`.
