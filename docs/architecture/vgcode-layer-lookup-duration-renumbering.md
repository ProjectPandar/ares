# libvgcode Layer Lookup, Per-Vertex Layer Duration, and Layer ID Renumbering

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Ascending-Z binary search in `Layers::get_layer_id_at(float z)`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/Layers.cpp:74-78`.
   - `std::upper_bound(m_items.begin(), m_items.end(), z, [](float z, const Item& item) { return item.z > z; })` returns the first layer index whose Z strictly exceeds `z` (or `m_items.size()` when `z` is at or above the highest layer).
   - Destination: `crates/ares-vgcode/src/layers.rs` (`Layers::get_layer_id_at`).

2. **Per-vertex `PathVertex::layer_duration` in `ViewerImpl::load` and `ViewerImpl::set_time_mode`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1182-1185` (during `load`) and `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1556-1564` (`set_time_mode`), plus `ViewerImpl.hpp:107-108` (`get_time_mode` / `set_time_mode`).
   - After `Layers::update` accumulates per-layer times, every `PathVertex` receives `v.layer_duration = m_layers.get_layer_time(m_settings.time_mode, v.layer_id)`. Calling `set_time_mode(mode)` updates `m_settings.time_mode`, marks `update_colors = true`, and refreshes `v.layer_duration` for all vertices.
   - `update_color_ranges` (`ViewerImpl.cpp:1817-1878`) must also invalidate when `time_mode` changes so `LayerTimeLinear` / `LayerTimeLogarithmic` ranges refresh.
   - Destination: `crates/ares-vgcode/src/viewer.rs` (`ViewerImpl::load`, `get_time_mode`, `set_time_mode`), `crates/ares-vgcode/src/viewer/colors.rs` (`update_color_ranges`), and `crates/ares-wasm/src/moves/ranges.rs` (already reads `v.layer_duration`).

3. **Consecutive `layer_id` renumbering in `LibVGCodeWrapper::convert`**
   - Upstream: `OrcaSlicer/src/slic3r/GUI/LibVGCode/LibVGCodeWrapper.cpp:259-277`.
   - `Layers::update` (`Layers.cpp:25`) assumes consecutive 0-based `layer_id`s; an empty layer (such as a belt-printer layer change with no moves) would otherwise leave a gap and fold later vertices into the last layer created. `convert()` tracks `src_layer_id` and assigns consecutive `layer_id`s `0, 1, 2, ...` across all non-initial moves that exist.
   - Destination: `crates/ares-vgcode/src/convert.rs` (`ProcessorConversion`).

## Included vs Deferred

- **Included:** `Layers::get_layer_id_at` fix, `PathVertex::layer_duration` population on `load` and `set_time_mode`, `get_time_mode` / `set_time_mode`, `time_mode` cache key in `update_color_ranges`, and consecutive `layer_id` renumbering in `ProcessorConversion` / `from_processor_result`.
- **Deferred:** Translucent filament palettes, opacity segment partitioning, and `dim_previous_layers` (covered in the subsequent slice); OpenGL/shader rendering, `reset`, `get_bounding_box`, and `get_time_modes`.
