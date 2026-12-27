# Spiral-Vase Toolchange Lazy Lift Eager Lift Stacking

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:10838-10896` (`GCode::retract`): computes
  `needs_lift = toolchange || retraction_length > 0 || use_firmware_retraction`,
  applies the `retract_lift_enforce` `can_lift` surface gate, and calls
  `m_writer.lazy_lift(lift_type, m_spiral_vase != nullptr)` when
  `needs_lift && can_lift`.
- `src/libslic3r/GCodeWriter.cpp:901-932` (`GCodeWriter::lazy_lift`): when
  `spiral_vase` is true, the lazy lift is not deferred in `m_to_lift`; it
  checks `must_skip_lift_now()`, records `m_lifted = target_lift`, and
  immediately emits `_travel_to_z(m_pos(2) + target_lift, "lift Z")`.
- `src/libslic3r/GCode.cpp:11062` (`GCode::set_extruder`): calls
  `this->retract(true, false)` for the outgoing toolchange retraction, so a
  spiral-vase print lifts immediately before the object-change label and the
  filament-end template.
- `src/libslic3r/GCode.cpp:11348` (`GCode::set_extruder` custom change
  template): prefixes the custom change G-code with
  `this->retract(false, false, LiftType::SpiralLift, true)`, whose eager lift
  raises again from the already-raised `m_pos(2)` (`GCodeWriter.cpp:936-980`).
  The two lifts therefore stack (for example `Z10.4` before the label and
  `Z10.8` before the change template at `z_hop = 0.4`), and the changed
  writer Z drives the downstream travel heights, cooling speeds, and
  processor M73 progress.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/travel.rs`:
  `retract_for_toolchange` currently schedules a deferred normal lazy lift
  through `lift::schedule_for_toolchange`. It must take the spiral-vase
  branch of `lazy_lift` and emit the immediate lift before the object label,
  while keeping the deferred branch for non-spiral prints.
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift.rs`:
  add the toolchange-aware spiral lazy-lift helper honoring the same
  `m_lifted == 0 && m_to_lift == 0`, `retract_lift_above/below`,
  `retract_lift_enforce`, and belt unknown-position gates as
  `GCodeWriter::lazy_lift`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift/eager.rs`:
  reuse the existing spiral-vase immediate Z formatting/state update so the
  subsequent `retract_for_custom_toolchange` eager lift stacks from the new
  writer Z.

## Included vs deferred and excluded behavior

- **Included**:
  - Immediate spiral-vase toolchange lazy lift before object-change labels
    and filament-end templates, including its stacked eager lift, across
    `Auto Lift`, `Normal Lift`, `Slope Lift`, and `Spiral Lift`, on flat-bed
    and belt printers, and with `retract_lift_above/below/enforce` limits.
  - Multi-object by-object toolchanges where the print has
    `spiral_mode = 1`, plus single-object by-layer toolchanges with
    `spiral_mode = 1` (the single object has one material assignment or uses
    per-layer custom tool-change G-code).
- **Deferred / excluded**:
  - Spiral filter disabling on layers that emit a toolchange
    (`src/libslic3r/GCode.cpp:7573` sets `result.spiral_vase_enable = false`)
    is a separate Ares layer-filter discrepancy affecting single-object
    custom per-layer toolchange projects (`x1c-cube-tool-change-to-3` with
    `print_sequence = by layer`).
  - Header-only `filament_nozzle_map` and `; filament:` list differences on
    unrelated saved projects are outside this slice.
  - `spiral_mode = 1` with `print_sequence = by layer` on multi-object
    projects is rejected by both engines' validation (`Print.cpp` spiral
    admission); the reach sweep exercises the valid by-object form.
