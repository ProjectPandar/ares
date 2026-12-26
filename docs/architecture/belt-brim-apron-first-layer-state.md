# Belt Brim Apron Null-Layer First-Layer Travel State

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:6155-6245`: `GCode::process_belt_brim_layer` clears `m_layer = nullptr;` (`GCode.cpp:6197`) while emitting apron brim bands via `emit_belt_brim_bands` (`GCode.cpp:6255-6291`).
- `OrcaSlicer/src/libslic3r/GCode.hpp:991-1003`: `GCode` distinguishes two `on_first_layer` overloads:
  - `on_first_layer()` (no-arg, `GCode.hpp:991`): `m_layer != nullptr && m_layer->id() == 0 && abs(m_layer->bottom_z()) < EPSILON`. Returns `false` when `m_layer == nullptr` (belt brim apron) and on tilted belt layers whose `bottom_z` is non-zero.
  - `on_first_layer(point_slicing_mm, width)` (pointwise, `GCode.hpp:998-1003`): queries `belt_height_above_floor(point_slicing_mm, h, width)` and returns `h <= initial_layer_print_height + EPSILON` on a belt printer (`true` for points lying on the belt plane, including belt brim bands).
- `OrcaSlicer/src/libslic3r/GCode.cpp:10522-10548`: `GCode::travel_to` selects travel acceleration and travel jerk via the no-arg `this->on_first_layer()`, so belt brim travels emit `travel_acceleration` / `travel_jerk` rather than `initial_layer_travel_acceleration` / `initial_layer_travel_jerk`, while belt brim extrusions (`_extrude_piece`, `GCode.cpp:9326-9350`) use the pointwise `on_first_layer(point, width)` check and emit `initial_layer_acceleration` (`M204 P...`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/skirt_brim.rs`: `emit_belt_brim` previously replaced `state.on_first_layer` with `true` for the duration of belt brim emission, causing `motion/state/travel.rs:23,38` (`GCode.cpp:10522-10548`) to select `initial_layer_travel_acceleration` and `initial_layer_travel_jerk` instead of `travel_acceleration` and `travel_jerk`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/belt_bands.rs`: `EmitState::path_on_first_layer` already reads the per-piece belt floor classification (`state.belt_piece`) populated by `motion/path/belt_split.rs` from `state.belt_bands` (installed in `layers/belt_brim.rs:221`), with `self.belt_brim_emit` as the fallback when `belt_piece` is absent. Removing the `state.on_first_layer = true` override in `emit_belt_brim` preserves the exact upstream distinction between no-arg `on_first_layer()` (layer state from `drive.inc:164,231` / `tool_entry.rs:352`) and pointwise `on_first_layer(point, width)`.

## Included and Deferred Upstream Behavior

- **Included**:
  - Preserving `state.on_first_layer` (false on belt brim apron layers and tilted non-zero-`bottom_z` layers) during `motion::emit_belt_brim`, so travel acceleration and travel jerk match `GCode.cpp:6197,10522-10548`.
  - Retaining pointwise first-layer belt-plane classification for belt brim extrusions (`path_on_first_layer`, fan band index `0`, and first-layer travel feedrate).
- **Deferred**:
  - No other changes to planar brim (`brim_emit.rs`) or belt brim geometry (`project_slice/belt/brim`).
