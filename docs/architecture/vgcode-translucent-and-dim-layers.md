# libvgcode Translucent Filaments, Opacity Sorting, and Dim Previous Layers

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **RGBA Color & Palette Types (`ColorWithAlpha`, `PaletteWithAlpha`)**
   - Upstream: `OrcaSlicer/src/libvgcode/include/Types.hpp:61-63`, `include/GCodeInputData.hpp:29-33`.
   - `ColorWithAlpha = [u8; 4]` (alpha `255` is opaque) and `PaletteWithAlpha = Vec<ColorWithAlpha>` are used for `GCodeInputData::{tools_colors, color_print_colors}` and `ViewerImpl::{tool_colors, color_print_colors, vertices_colors}`.
   - Destination: `crates/ares-vgcode/src/types.rs`, `crates/ares-vgcode/src/input_data.rs`, `crates/ares-vgcode/src/viewer.rs`.

2. **Filament Color Decoding & Rendering Adjustment**
   - Upstream: `OrcaSlicer/src/libslic3r/Color.cpp:340-375` (`decode_color`), `OrcaSlicer/src/slic3r/GUI/3DScene.cpp:103,110,114-124` (`adjust_color_for_rendering`, `FullyTransparentMaterialThreshold = 0.1f`, `FULL_BLACK_THRESHOLD = 0.2f`), `OrcaSlicer/src/slic3r/GUI/LibVGCode/LibVGCodeWrapper.cpp:69-98` (`convert(ColorRGBA)` and `convert_filament_colors`).
   - `#RRGGBB` decodes with alpha `1.0`; `#RRGGBBAA` decodes all 4 channels (leaving invalid hex pairs at `ColorRGBA::BLACK()` defaults `[0, 0, 0, 1]`). Alpha is clamped to `>= 0.1`; dark colors with `r, g, b < 0.2` are lifted to `grey = 0.2 + 0.3 * (1.0 - alpha)`. RGB channels are then converted via `max((u8)(v * 255.0), 48)` and alpha via `round(255.0 * alpha)`.
   - Destination: `crates/ares-vgcode/src/convert.rs`.

3. **Per-Vertex Alpha & Opacity Segment Partitioning**
   - Upstream: `OrcaSlicer/src/libvgcode/src/Settings.hpp:29-30` (`translucent_filaments`, default `true`), `Viewer.hpp:69-70,147-149`, `ViewerImpl.cpp:1357-1371,1462-1514,1594-1600,1826-1843`.
   - `get_vertex_alpha` returns filament alpha only for `MoveType::Extrude` when `translucent_filaments` is enabled and `view_type` is `Tool`, `Summary`, or `ColorPrint` (returning `255` on layers containing ColorPrint options in `Summary`/`ColorPrint`).
   - `apply_pending_updates` runs `update_colors` before `update_enabled_entities` because `update_colors` tracks `has_translucent_colors` and marks `update_enabled_entities = true` whenever translucency enters or leaves.
   - `update_enabled_entities` stably partitions `enabled_segments` into opaque (`alpha == 255`) segments first in print order followed by translucent (`alpha < 255`) segments in print order, recording `enabled_translucent_segments_count` (`has_translucent_toolpaths() = count > 0`).
   - Destination: `crates/ares-vgcode/src/settings.rs`, `crates/ares-vgcode/src/viewer/colors.rs`, `crates/ares-vgcode/src/viewer/enabled.rs`, `crates/ares-vgcode/src/viewer/layer_colors.rs`.

4. **Dim Previous Layers Settings & Neutral Layer-Coloring State**
   - Upstream: `OrcaSlicer/src/libvgcode/src/Settings.hpp:23-28` (`dim_previous_layers = false`, `dim_previous_layers_brightness = 0.4f`), `Viewer.hpp:137-143`, `ViewerImpl.cpp:1405-1440` (`set_layer_colors`), `ViewerImpl.cpp:1586-1607`.
   - `set_dim_previous_layers_brightness` clamps to `[0.0, 1.0]`. Rendering-neutral `LayerColorsState` exposes the exact `lit_layers`, `grey_below_layer`, `dim_brightness`, and `kept_vertex` values computed by `set_layer_colors` without OpenGL uniforms.
   - Destination: `crates/ares-vgcode/src/settings.rs`, `crates/ares-vgcode/src/viewer/layer_colors.rs`.

5. **WASM & Legend Caller Preservation**
   - `crates/ares-wasm` (`takeToolColors`, `takeColorPrintColors`, `vertexColorsRange`) and `ares-vgcode` legends (`filament_legend`, `color_print_legend`) retain their existing RGB contracts by projecting `[r, g, b]` from `ColorWithAlpha`.

## Included vs Deferred

- **Included:** `ColorWithAlpha` / `PaletteWithAlpha`, `convert_filament_colors` + `adjust_color_for_rendering`, `translucent_filaments`, `get_vertex_alpha`, `colors()` RGBA slice, opaque/translucent `stable_partition` + `enabled_translucent_segments_count` + `has_translucent_toolpaths`, `dim_previous_layers` + `dim_previous_layers_brightness` + `LayerColorsState`.
- **Deferred:** OpenGL shaders/textures/blending passes, mutable role/option/palette setters, per-vertex `is_joint`/depth bias, and `ViewType::Tool` WASM exposure.
