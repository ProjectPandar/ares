# libvgcode View-Range Bounds Safety, Palette Fallbacks, and Dim-Layer Color Projection

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Empty Full Range and Spiral-Vase Single-Layer Step-Back**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1310-1371,2030-2106`.
   - When `first == last`, `update_view_full_range` resets the full range to `[0, 0]`; returning early matches the `first_it == end()` path and prevents `top_layer_only_view_range` from calling `set_enabled(top_first, 0)` (which `Range::set` would swap into a non-empty `[0, top_first]` range).
   - In `top_layer_start` (`ViewerImpl.cpp:2099-2105`) and `update_enabled_entities` (`ViewerImpl.cpp:1326-1330`), stepping back by one vertex for `shortened` or single-layer `spiral_vase_mode` (`layers_range[0] > 0 && layers_range[0] == layers_range[1]`) saturates at index `0` and does not step back across an empty `[0, 0]` range.
   - Destination: `crates/ares-vgcode/src/viewer/view_range.rs`, `crates/ares-vgcode/src/viewer/enabled.rs`.

2. **Bounds-Safe Legend Palette Lookups**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1465-1474`, `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:4923,5019,5121-5166`.
   - `color_print_legend` (`partial_times`) and `filament_legend` fall back to `DUMMY_COLOR` when an event's 1-based extruder id is `<= 0` or exceeds `tool_colors` (for example after `set_tool_colors` shrinks the palette before `colors()` re-pads it), avoiding out-of-bounds panics.
   - Destination: `crates/ares-vgcode/src/viewer/color_print.rs`, `crates/ares-vgcode/src/filament_legend.rs`.

3. **CPU Color Projection with `dim_previous_layers`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1429-1456`, `OrcaSlicer/src/libvgcode/src/Shaders.hpp:70-80` (`decode_color`).
   - `texture_colors_rgba_range` (and `texture_colors_range`) applies `layer_colors_state()`: vertices with `id != kept_vertex` and `layer != lit_layers[0] && layer != lit_layers[1]` scale RGB by `floor(rgb * dim_brightness)` when `dim_brightness >= 0.0`, otherwise replace RGB with `DUMMY_COLOR` when `layer < grey_below_layer`, preserving alpha in all cases. When `dim_previous_layers` is disabled (`dim_brightness < 0.0`), behavior is unchanged.
   - Destination: `crates/ares-vgcode/src/viewer/layer_colors.rs`.

## Included vs Deferred

- **Included:** Empty-range early return, saturating spiral-vase step-back guards, bounds-safe legend palette lookups, and `decode_color` parity in `texture_colors_rgba_range`.
- **Deferred:** GPU shader compilation/uniform upload and ImGui legend formatting.
