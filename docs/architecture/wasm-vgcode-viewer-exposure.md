# WASM Rendering-Neutral Exposure of libvgcode 2.5.0 Viewer Data

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Translucent Filaments and RGBA Color Buffers**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1357-1368,1462-1501,1594-1600,1826-1843`, `ViewerImpl.hpp:81,127`.
   - Exposes `VertexBuffers::vertexColorsRgbaRange`, `setTranslucentFilaments`, `isTranslucentFilaments`, `enabledTranslucentSegmentsCount`, `hasTranslucentToolpaths`, `takeToolColorsRgba`, and `takeColorPrintColorsRgba` alongside the existing RGB buffers so browser viewers can draw opaque segments before trailing translucent segments without changing existing callers.
   - Destination: `crates/ares-wasm/src/colors.rs`, `crates/ares-wasm/src/moves.rs`, `crates/ares-wasm/src/moves/processed.rs`.

2. **Layer Dimming State and Time Mode Controls**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1429-1456,1556-1618`, `ViewerImpl.hpp:107,121-125`.
   - Exposes `setDimPreviousLayers`, `isDimPreviousLayers`, `setDimPreviousLayersBrightness`, `dimPreviousLayersBrightness`, `layerColorsState` (`{litLayers, greyBelowLayer, dimBrightness, keptVertex}` JSON), and `timeMode` / `setTimeMode` / `timeModes`.
   - Destination: `crates/ares-wasm/src/layer_colors.rs`, `crates/ares-wasm/src/lib.rs`.

3. **Packed `Vec4` Segment Geometry Buffers and Option Radii**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1084-1116,1648-1658`, `ViewerImpl.hpp:169-172`.
   - Exposes `positionsVec4Range` (`[x, y, z, layer_id + is_joint * 0.5]`), `heightsWidthsAnglesRange` (`[height, width, angle, depth_bias]`), and `setTravelsRadius` / `travelsRadius` / `setWipesRadius` / `wipesRadius`, preserving existing stride-2/stride-3 getters.
   - Destination: `crates/ares-wasm/src/heights_widths.rs`.

## Included vs Deferred

- **Included:** Additive `wasm_bindgen` byte/typed-array/JSON getters and setters over `ares-vgcode::ViewerImpl` for RGBA colors, translucency opacity partitioning counts, layer dimming state, packed `Vec4` segment geometry buffers, option radii, and time-mode switching.
- **Deferred:** WebGL/WebGPU shader upload, camera/shadow matrices, and UI legend rendering.
