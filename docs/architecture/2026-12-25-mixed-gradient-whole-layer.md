# Whole-layer mixed-filament resolution honours first-layer gradient start

## Upstream boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:2314-2342`
  (`ToolOrdering::resolve_mixed_filaments`): parses `filament_mixed_gradient`
  and `filament_mixed_gradient_range` (`start` defaulting to `0.10`, valid when
  both endpoints are strictly in `(0, 1)`) for every 2-component mixed slot
  regardless of `enable_mixed_color_sublayer`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:2705-2726`: in the
  whole-layer Deficit Round-Robin branch (`!sublayer_enabled || layer_idx == 0`),
  layer 0 (`layer_idx == 0`) accumulates `[gradient_info[ext].start, 1.0 -
  gradient_info[ext].start]` instead of `s.ratios` without overwriting
  `s.ratios`. Subsequent whole layers (`layer_idx > 0` when `!sublayer_enabled`)
  revert to the snapped configured mixing ratios `s.ratios`.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed/gradient.rs`:
  expose `parse_start(range: &str) -> f64` sharing the `(0, 1)` `f32`-parsed
  range logic with `Gradient::new`.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed.rs`:
  store `gradient_start: Option<f64>` on `Slot` whenever `count == 2 &&
  gradient_enabled` (independent of `sublayers`). In `Slot::resolve`, pass
  `&[start, 1.0 - start]` to `Slot::select` on `index == 0` without mutating
  `self.ratios`, so whole-layer resolution on `index > 0` continues using the
  snapped configured ratios.

## Included and deferred

- Included: parsing 2-component `gradient_start` independent of
  `enable_mixed_color_sublayer`, using `[start, 1 - start]` on layer 0 only,
  and preserving `self.ratios` for later whole layers.
- Deferred: no changes to sublayer gradient run segmentation or per-part
  gradient splitting (`enable_mixed_color_sublayer = 1`).
