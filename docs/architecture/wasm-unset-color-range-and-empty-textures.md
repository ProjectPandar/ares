# Unset `ColorRange` JSON Serialization and Empty Toolpath Texture Extent

## Upstream Boundary

- `OrcaSlicer/src/libvgcode/src/ColorRange.cpp:87-115` (`ColorRange::get_values`): an unset range keeps `m_range = {FLT_MAX, -FLT_MAX}` and `m_count = 0`, producing non-finite step/value floats that C++ `sprintf("%.*f")` formats without crashing (`OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:4205-4224`).
- `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:352-361` (`width_height`): assumes `vertex_count > 0` when computing `ceil(vertex_count / width)`.
- Destination boundaries:
  - `crates/ares-wasm/src/colors.rs` (`VertexBuffers::color_range`)
  - `web/packages/ares-wasm-js/src/toolpathTextures.ts` (`packTextures`)
  - `web/app/src/preview/LegendRange.tsx` (`RangeRows`)

## Root Cause

1. `crates/ares-vgcode/src/color_range.rs` preserves upstream `ColorRange.cpp` semantics (`range = [f32::MAX, -f32::MAX]`, `count = 0`), which is reached on empty toolpaths, before `prepareVertexColors`, or when `Custom`-only extrusions have the `Custom` role hidden for `Width` / `VolumetricFlowRate` / `ActualVolumetricFlowRate`. `serde_json` serializes the resulting `NaN` / `-Infinity` floats as JSON `null`, violating `ColorRange.values: number[]` and causing `LegendRange.tsx` (`value.toFixed(decimals)`) to throw an uncaught `TypeError`.
2. `packTextures` computes `width = Math.min(vertexCount, maxTextureSize)` and `Math.ceil(vertexCount / width)`. For `vertexCount === 0`, `0 / 0` yields `extent: [0, NaN]`.

## Included Behavior

- Keep `ares-vgcode::ColorRange` faithful to upstream `ColorRange.cpp`.
- In `VertexBuffers::color_range`, return JSON `"null"` (`None`) when `min > max` or either bound is non-finite, matching the existing `ColorRange | null` contract.
- In `packTextures`, return `extent: [0, 0]` with empty typed arrays (and valid empty probes when enabled) when `vertexCount === 0`.
- In `LegendRange.tsx` (`RangeRows`), guard empty palettes and filter out empty or non-finite values so the legend never throws on degenerate range data.

## Deferred / Out of Scope

- Changing `ares-vgcode::ColorRange` C++ parity semantics.
- Wiring WebGL translucency/dimming shaders for Batch 5b/6a `ares-wasm` viewer methods.
