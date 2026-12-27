# Layer Height Tag `f32` Subtraction Parity

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:6683-6689` (`GCode::process_layer`): computes the layer-height comment value in single precision as `float height = first_layer ? static_cast<float>(print_z) : static_cast<float>(print_z) - m_last_layer_z;` where `m_last_layer_z` stores `static_cast<float>(prev_print_z)`, and formats it via `sprintf(buf, ";%s%g\n", GCodeProcessor::reserved_tag(GCodeProcessor::ETags::Height).c_str(), height)`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc` (`layer_height` computation for `boundary::LayerBoundary`, line 170).

## Included

- Subtract `layer_z as f32 - previous_layer_z as f32` in `f32` before widening to `f64` (`f64::from(layer_z as f32 - previous_layer_z as f32)`), eliminating the 1-ULP `%g` rounding discrepancy on non-exact raft and variable layer heights (e.g., `0.47515151_f32 - 0.2_f32` formatting as `0.275151` instead of `0.275152`).
- Preserve byte-identical output on layers where `f32` and `f64` subtraction agree.

## Deferred

- Adjacent `GCode.cpp:6684` `m_last_height` and `m_max_layer_z` consumers (already stored in `f32` in `motion::EmitState`).
