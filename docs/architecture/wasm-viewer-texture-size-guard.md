# Viewer Texture Dimension Validation Guard

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream and Bridge Boundary

- **Upstream:** `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:352-361` (`width_height` packs vertex buffers into 2D textures with positive row width `>= 1`).
- **Gap:** `prepareViewerTextures(size, options)` in `web/packages/ares-wasm-js/src/toolpathTextures.ts:36-41` accepted non-positive or non-finite `maxTextureSize` values (`0`, negative numbers, `NaN`, `Infinity`, or non-integers). Passing `0` caused `packTextures()` to compute `extent = [0, 0]`, allocate 0-length `positions` and `heightsWidthsAngles` buffers, silently drop all vertex writes on non-empty toolpaths, and return corrupted non-empty `segments` and FNV-1a probes.
- **Fix:** Validate `Number.isInteger(size) && size >= 1` at `prepareViewerTextures`, throwing a `RangeError` without mutating the previously configured texture limit or options.
- **Destination:** `web/packages/ares-wasm-js/src/toolpathTextures.ts` and `web/scripts/viewer-empty-range.test.mjs`.

## Included vs Deferred

- **Included:** Positive-integer boundary validation in `prepareViewerTextures` and regression tests for `0`, negative, `NaN`, `Infinity`, and fractional values.
- **Deferred:** WebGL `MAX_TEXTURE_SIZE` runtime querying in the browser renderer.
