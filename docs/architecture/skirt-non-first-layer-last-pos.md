# Non-First-Layer Skirt Loop Splitting Using Numeric `last_pos`

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.hpp:224` (`GCode::last_pos()`): returns
  `m_last_pos.to_point()` directly without consulting `m_last_pos_defined`.
- `src/libslic3r/GCode.cpp:11470` (`GCode::set_extruder`): clears
  `m_last_pos_defined = false` at the end of a toolchange so the next travel
  move restores Z, while preserving the numeric `m_last_pos` coordinate
  (including any custom-G-code `position` write-back applied at
  `GCode.cpp:5396-5400`).
- `src/libslic3r/GCode.cpp:5963-5969` (`GCode::generate_skirt`): computes
  `Skirt::find_start_point(loop, skirt_start_angle)` and passes
  `&desired_start_point` to `extrude_loop` only when
  `first_layer && i == loops.first`. On every non-first layer (`!first_layer`)
  and every subsequent loop (`i > loops.first`), it invokes `extrude_loop`
  with `start_point = nullptr`.
- `src/libslic3r/GCode.cpp:8543-8549` (`GCode::extrude_loop`): resolves
  `Point last_pos = start_point ? *start_point : this->last_pos();` and splits
  non-perimeter loops via `loop.split_at(last_pos, false)` regardless of
  `m_last_pos_defined`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/skirt.rs`:
  `SkirtPlan::emit_loops` initializes `seam_target` from `find_start_point`
  only when `layer.first_layer` is true, and otherwise unconditionally uses
  `Point::new(state.last_scaled_position.0, state.last_scaled_position.1)` both
  before the first loop of non-first layers and after each emitted loop,
  removing the erroneous `state.last_position_defined` fallback to
  `find_start_point`.

## Included vs deferred and excluded behavior

- **Included**:
  - Non-first-layer skirt and draft-shield (`single_loop_draft_shield`) loop
    start-point selection across single-nozzle and multi-nozzle toolchanges,
    including per-object skirts with non-default `skirt_start_angle`, non-zero
    `extruder_offset`, and custom-G-code `{position[...]}` write-backs.
- **Deferred / excluded (upstream undefined behavior)**:
  - `src/libslic3r/GCode.cpp:1521-1524`: on a Type 1 prime tower whose
    `change_filament_gcode` omits an X or Y coordinate (for example, `M600`,
    Y-only, or Z-only motion), `Vec3f gcode_last_pos;` is uninitialized on the
    stack and `get_last_position_from_gcode` leaves missing axes as stack
    garbage. Ares keeps its deterministic behavior as recorded in
    [2026-10-30-tower-return-travel-uninitialized-read.md](2026-10-30-tower-return-travel-uninitialized-read.md).
