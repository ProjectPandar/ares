# libvgcode Public API Boundary Safety

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Non-Zero Starting `layer_id` in `Layers::update`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/Layers.cpp:25-44`.
   - `Layers::update` pushes a new `Item` when `items` is empty or `vertex.layer_id == items.len()` without aborting via a release-active `assert_eq!` when a direct caller passes a non-zero initial `layer_id`. Combined with `ViewerImpl::load`'s `monotonic_layers` check, direct `Layers::update` and `ViewerImpl::load` calls remain panic-free on native and `wasm32` targets.
   - Destination: `crates/ares-vgcode/src/layers.rs`.

2. **Bounds-Checked `ViewerImpl::get_marker_time`**
   - Upstream: `OrcaSlicer/src/libvgcode/include/ViewerImpl.hpp:176-178`, `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:452-454`.
   - When `window_vertex` is out of bounds (including an empty or reset viewer), `get_marker_time` returns `MarkerTime { elapsed_seconds: 0.0, vertex_seconds: 0.0 }`, matching `get_estimated_time_at` instead of panicking on slice indexing.
   - Destination: `crates/ares-vgcode/src/viewer.rs`.

3. **Signed Extruder Matching in `color_print_legend`**
   - Upstream: `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:3370`.
   - Compares `i32::from(id) + 1 == item.extruder` rather than truncating `item.extruder as u8`, preventing negative values such as `-1` from wrapping to `255` and falsely matching `extruder_id == 254`.
   - Destination: `crates/ares-vgcode/src/viewer/color_print.rs`.

## Included vs Deferred

- **Included:** Panic-free `Layers::update` on non-zero starting `layer_id`, bounds-checked `ViewerImpl::get_marker_time`, and signed extruder matching in `color_print_legend`.
- **Deferred:** Upstream `GCodeProcessor` layer-id renumbering (already handled in `crates/ares-vgcode/src/convert.rs`).
