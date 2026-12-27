# Scarf Flow on Mixed-Color Sublayers (`GCode.cpp:9347-9355`, `9518-9524`, `9869-9870`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:9475-9524`:
  - `_extrude_piece` computes `_mm3_per_mm` from `path.mm3_per_mm * print_flow_ratio * filament_flow_ratio`, applies role and scarf flow ratios, then applies the mixed-sublayer ratio: `if (m_sub_layer_flow_ratio > 0.0) { _mm3_per_mm *= m_sub_layer_flow_ratio; effective_height = m_sub_layer_height; }`.
  - `e_per_mm` is derived from that final flow for normal and sloped paths alike (`:10102-10116`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:9869-9870`:
  - Width/height processor tags use `effective_height` (the sublayer height while a mixed sublayer is active).
- `OrcaSlicer/src/libslic3r/GCode.cpp:9347-9355`:
  - Sloped path Z interpolation continues to use the sloped path's own `height` against `m_nominal_z` (the active sublayer nominal Z).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/scarf/emit.rs`, `motion/path/variable.rs`, `motion/path/contour.rs`:
  - Compute sloped and contoured path flow through `extrusion::effective_flow_at_emission(properties, state)` so the active `state.mixed_sublayer.flow` ratio is included before `for_length`.
  - Keep the sloped Z interpolation on `properties.height` and `state.layer_z`; the existing path tag emission already uses the mixed sublayer height.

## Included Upstream Behavior

- Sloped scarf extrusion on split mixed-color layers uses the sublayer flow ratio, matching Native E values and the surrounding width/height processor markers.
- Non-mixed layers and non-sloped paths stay byte-identical.

## Deferred Upstream Behavior

- Mixed-sublayer flow scaling for other emission paths is already owned by their existing `effective_flow_at_emission` callers.
