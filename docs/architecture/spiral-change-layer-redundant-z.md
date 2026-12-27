# Spiral-Vase Change-Layer Z Travel Suppression

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:10460-10468`: when `spiral_mode` is
  enabled, `retract_when_changing_layer` and
  `filament_retract_when_changing_layer` are forced to false, so
  `change_layer` does not perform the layer-change retract/lift.
- `src/libslic3r/GCode.cpp:8458-8485` (`GCode::change_layer`): after the
  optional retract, `if (m_spiral_vase)` calls
  `m_writer.travel_to_z(z, comment.str())`; `m_need_change_layer_lift_z` is
  set for the next travel, and `m_writer.get_position().z() = z` finalizes the
  nominal writer Z.
- `src/libslic3r/GCodeWriter.cpp:1156-1173` (`GCodeWriter::travel_to_z`):
  when `!force && !will_move_z(z)`, the writer only adjusts `m_lifted` and
  returns an empty string; it emits `_travel_to_z` only when Z actually
  changes.
- `src/libslic3r/GCodeWriter.cpp:1279-1295` (`GCodeWriter::will_move_z`):
  without an active lift, a target Z within `EPSILON` of `m_pos.z()` does not
  move.
- `src/libslic3r/GCode.cpp:10650-10684` (`GCode::travel_to_xyz` callers):
  the first travel after `change_layer` passes `m_need_change_layer_lift_z`
  as `force_z`, so even when `change_layer` suppressed its standalone Z
  move, the first travel still emits the combined `G1 X... Y... Z... F...`
  line with its travel feedrate.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/spiral_vase.rs`:
  `SpiralVaseFilter::append_layer_z` currently emits the layer Z line
  unconditionally whenever spiral mode is enabled. It must honor the same
  `will_move_z` gate (and update `lifted_amount`/`lifted` like
  `travel_to_z` when suppressed) before writing the line.
- `crates/ares-core/src/project_slice/gcode_emit/layers/boundary.rs`:
  `append` already computes `will_move_z` from the live writer Z before the
  layer change; pass it into `spiral.append_layer_z` instead of duplicating
  the condition. When the standalone Z line is suppressed, the existing
  `layer_change_travel_pending` / `force_z` first-travel path restores the
  combined XYZ move and feedrate.

## Included vs deferred and excluded behavior

- **Included**:
  - Spiral-vase layer changes where the live writer Z already equals the
    target layer Z (for example after a multi-object by-object transition
    whose custom tool-change G-code leaves the writer at the next layer Z);
    suppressing the duplicate `G1 Z...` also keeps the cooling buffer's
    feedrate state aligned so the first travel retains `F...`.
- **Deferred / excluded**:
  - Spiral filter disabling on toolchange layers (`src/libslic3r/GCode.cpp:7571-7573`
    sets `result.spiral_vase_enable = false` when `!gcode_toolchange.empty()`)
    is a separate Ares layer-filter discrepancy affecting single-object
    per-layer tool-change projects (`x1c-cube-tool-change-to-3` with
    `print_sequence = by layer`).
  - Header-only `filament_nozzle_map` and `; filament:` list differences on
    unrelated saved projects are outside this slice.
