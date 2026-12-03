# Layer-change current filament

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), paths relative to `src/libslic3r/`.

- `GCode::process_layer_change_gcode` (`GCode.cpp:6106-6142`) renders `layer_change_gcode` with a config override that
  sets, from the writer's current filament (`GCode.cpp:6113-6119`):
  - `current_filament_id` = `m_writer.filament()->id()`;
  - `current_nozzle_id` = `nozzle_id_for_gcode_placeholder(group_result, current_filament_id,
    m_writer.filament()->extruder_id(), m_layer_index)` (`GCode.cpp:241-247`). With a group result, this is
    `LayeredNozzleGroupResult::get_nozzle_id(filament, layer)` (`MultiNozzleUtils.cpp:454-458`); without one, it is
    the filament's extruder.
- Every group result built in this revision uses the static form (`MultiNozzleUtils.cpp:142-156`, and `:183-235`
  returns through it; callers `ToolOrdering.cpp:1773-1879`, `FilamentGroup.cpp:137`). So the per-layer map is the
  default filament-to-nozzle map, and the layer index does not change the nozzle.
- The stock Bambu Lab X2D 0.4 nozzle and P2S 0.4 nozzle `layer_change_gcode` templates read
  `close_additional_fan_first_x_layers[current_filament_id]` and related vectors at that index. Every X2D and P2S
  nozzle preset inherits them.

## Current Ares

- The layer-change context (`project_slice/gcode_emit/layer_gcode.rs`) builds `placeholders::base_config` and
  `motion::refresh_writer_state`. That publishes `current_extruder` and `current_nozzle_id` for the active filament
  once a filament is selected (`motion/writer_state.rs`), but never `current_filament_id`.
- Only the start G-code (`machine/first_filaments.rs::InitialFilaments::insert_machine`) and the tool change
  (`tool_transition/change/dynamic/mod.rs`) publish `current_filament_id`.
- A project carrying the stock X2D or P2S template therefore fails with "Failed to generate G-code for invalid custom
  G-code. layer_change_gcode Parsing error at line 11: Not a variable name". Native slices the same bytes.
- The web composes the stock template for a stock-named printer without `different_settings_to_system`, as the GUI
  does (`PresetBundle.cpp:5525-5532`, `:6325-6328`; `Preset.cpp:1090-1117`). So every X2D or P2S slice in the web fails.

## Change

In the layer-change context, after the writer state, publish:
- `current_filament_id`: the writer's active logical filament (`state.extruders.active_id()`);
- `current_nozzle_id`: that filament's nozzle through the existing static lookup
  (`state.initial_filaments.nozzle_id`). This is the lookup the tool change already uses for
  `nozzle_id_for_gcode_placeholder`, and equals `get_nozzle_id(filament, layer)` for the static group result.

No other render site changes.

## Deferred

- **The parser's persistent `current_filament_id`.** Upstream also keeps it in the placeholder parser at start and at
  each tool change (`GCode.cpp:1577`, `:3763`, `:11003`, `:11412`). So templates without their own override, such as
  `machine_end_gcode`, see the last selected filament. The stock H2C `machine_end_gcode` reads it. Ares's end context
  does not publish it. This is a separate slice with its own witness.
- **Per-layer nozzle maps.** No caller in this revision builds them. If a later revision does, the layer index must
  reach the lookup.

## Verification

CLI orca_parity tests (`runner/layer_change_current_filament.rs`), official and seeded lanes, on
`tests/parity/preheat-normal-move-durations/x2d-two-prisms.3mf`. That project is Native-exported from synthetic
geometry: stock X2D 0.4 nozzle, two Bambu PLA Basic filaments on two objects, Manual heads `[1, 2]`. Its
`layer_change_gcode` is byte-identical to the pinned stock template.

- **The stock template.** The unmodified project: Native's complete G-code equals Ares (API and CLI) under the ordered
  generator-only comparison.
- **The current filament.** The stock template with one marker line,
  `; LAYER_CHANGE_FILAMENT {layer_num} {current_filament_id} {current_nozzle_id}`:
  - Ares's marker lines equal Native's, layer by layer.
  - Native has a layer whose current filament is not the initial one, with a different nozzle. So a fixed initial
    value cannot satisfy the test.

Each test fails on the current code at the layer-change parsing error.
