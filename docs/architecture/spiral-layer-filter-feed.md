# Spiral-Vase Filter Feed for Every Non-Nop Layer

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:5191-5198` and `:5288-5295` (`GCode::process_layers`):
  the spiral-mode pipeline filter runs on every non-nop `LayerResult`:
  `spiral_mode.enable(in.spiral_vase_enable)`, then
  `spiral_mode.process_layer(std::move(in.gcode), last_layer)`. Only
  `LayerResult::make_nop_layer_result()` bypasses it.
- `src/libslic3r/GCode.cpp:6630-6636` (`GCode::process_layer`): a layer with no
  extruders returns a non-nop, empty `LayerResult`; the filter therefore still
  calls `enable(false)` and `process_layer("")`.
- `src/libslic3r/GCode.cpp:6163-6172` (`process_belt_brim_layer`): belt-brim /
  apron layers return a non-nop `LayerResult` with `spiral_vase_enable = false`
  and their full g-code, so the filter observes the layer.
- `src/libslic3r/GCode/SpiralVase.cpp:73-87`: with `m_enabled == false`,
  `process_layer` still executes `m_reader.parse_buffer(gcode)` before returning
  the g-code unchanged. This updates the reader's last Z/XY and is required for
  the next spiral layer's base Z and ramp (`SpiralVase.cpp:99-141`).
- Support-only, tower-only, skirt-only and brim-only layers are normal non-nop
  `LayerResult`s with `spiral_vase_enable = false`; upstream still feeds their
  g-code to the reader.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`: owns the
  single spiral filter call (`process_finished_layer` / `process_empty_layer`) for every finished non-nop layer:
  - empty/extruder-less layers before `Stage1Msg::EmptyLayer` (disabled, empty
    input, still clears transition state);
  - pure belt-apron prologue layers before `cooling_result::send_layer`
    (disabled, full layer buffer);
  - normal layers after `layer_end::emit_if_missing` and before
    `cooling_result::send_layer` (full layer buffer,
    `enabled = spiral.body_layer() && !spiral.toolchange_disabled()`,
    `final_layer = spiral_last_layer`).
- `crates/ares-core/src/project_slice/gcode_emit/layers/object_entry.rs`:
  no longer calls `spiral.process_layer`; it only publishes the per-layer
  `spiral.body_layer()` into `state.spiral_vase_layer` (geometry/loop-clipping
  gate) while the driver handles the filter call once per layer.
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs` and
  `tool_entry/sublayer.rs`: no filter invocation or `last_layer` /
  `layer_output_start` plumbing.

## Included vs deferred and excluded behavior

- **Included**: object layers, support-only layers, tower-only layers,
  skirt/belt-brim-only layers, pure belt-apron layers, and empty layers all feed
  the spiral filter reader. Slice A's toolchange flag still disables the filter
  for filament-change layers while still feeding the reader.
- **Deferred / excluded**:
  - First-layer `Print::has_brim()` admission is documented in
    `spiral-first-layer-brim.md`.
  - Settings-block insertion of normalized spiral options is owned by the W37
    normalization branch.
  - Belt/printer validation refusals and Native-only crashes are out of scope.
