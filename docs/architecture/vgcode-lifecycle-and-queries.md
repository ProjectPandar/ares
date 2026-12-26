# libvgcode Viewer Lifecycle, Bounding Boxes, Options, and Query APIs

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **`ViewerImpl::reset()` and `load()` Cleanup**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:974-1010,1132`.
   - Clears vertices, color caches, translucency state, layers, view range, extrusion roles, detected options, used extruders, accumulated times, layer-start caches, valid-line mask, enabled segment/option lists, and cached range settings. `load()` invokes `reset()` before ingesting non-empty input.
   - Destination: `crates/ares-vgcode/src/viewer/queries.rs`, `crates/ares-vgcode/src/viewer.rs`.

2. **Detected Options (`get_options`, `get_options_count`)**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1150-1152,1219-1221`, `ViewerImpl.hpp:187-188`.
   - Collects `move_type_to_option(v.move_type)` for every loaded vertex, then sorts by `OptionType` order and deduplicates.
   - Destination: `crates/ares-vgcode/src/viewer.rs`, `crates/ares-vgcode/src/viewer/queries.rs`.

3. **Time Mode Fallback on `load()` and `get_time_modes()`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1227-1228,1609-1618`.
   - If the active `time_mode` is not `Normal` and its total accumulated time is `0.0`, `load()` falls back to `TimeMode::Normal` (updating per-vertex `layer_duration` to match). `get_time_modes()` returns every `TimeMode` with positive total vertex time.
   - Destination: `crates/ares-vgcode/src/viewer.rs`, `crates/ares-vgcode/src/viewer/queries.rs`.

4. **Bounding Box & Viewer Query Accessors**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1643-1671`, `ViewerImpl.hpp:130-198`, `PathVertex.cpp:10`.
   - `get_bounding_box(&[MoveType])` and `get_extrusion_bounding_box(&[GCodeExtrusionRole])` return axis-aligned `[min, max]` bounds initialized to `[[f32::MAX; 3], [-f32::MAX; 3]]`, accompanied by upstream default filter slices `DEFAULT_BOUNDING_BOX_MOVE_TYPES` and `DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES`.
   - Exposes `is_spiral_vase_mode`, `get_vertices_count`, `get_vertex_at` (out-of-bounds returns `PathVertex::default()`), `get_current_vertex`, `get_layers_count`, `get_layer_z`, `get_layers_zs`, `get_layer_id_at`, `get_layers_estimated_times`, `get_used_extruders_count`, and `get_extrusion_roles_count`.
   - Destination: `crates/ares-vgcode/src/viewer/queries.rs`, `crates/ares-vgcode/src/lib.rs`.

## Included vs Deferred

- **Included:** `reset()`, `get_options` / `get_options_count`, `load()` `TimeMode::Normal` fallback, `get_time_modes`, `get_bounding_box`, `get_extrusion_bounding_box`, and all rendering-neutral `ViewerImpl` query accessors.
- **Deferred:** OpenGL buffer/texture release, `get_used_gpu_memory` / `get_used_cpu_memory`, shadow/tone/clipping-plane/gloss renderer uniforms, and COG/tool-marker rendering meshes.
