# libvgcode Viewer Load, Reset, and Pending Updates Parity

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Eager Color and Entity Refresh in `ViewerImpl::load`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1289-1295`.
   - After loading vertices and initializing layer/view ranges, `load()` runs `update_colors()` followed by `update_enabled_entities()` so color ranges, per-vertex colors, translucency flags, and enabled entity lists are immediately consistent without waiting for a separate `colors()` call.
   - Destination: `crates/ares-vgcode/src/viewer.rs`.

2. **Full Palette and Range Clearing in `ViewerImpl::reset`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:974-1010`.
   - `reset()` resets all `ColorRanges` bounds/counts and clears `tool_colors` and `color_print_colors`, preventing stale ranges or palettes from leaking across resets or empty loads.
   - Destination: `crates/ares-vgcode/src/viewer/queries.rs`, `crates/ares-vgcode/src/viewer/colors.rs`.

3. **Explicit `ViewerImpl::apply_pending_updates`**
   - Upstream: `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1496-1507`.
   - Exposes `apply_pending_updates(&mut self)` so callers mutating view type, palettes, time mode, or visibility can explicitly flush pending color updates before enabled-entity partitioning (in the upstream order).
   - Destination: `crates/ares-vgcode/src/viewer/enabled.rs`.

## Included vs Deferred

- **Included:** Eager `update_colors()` + `update_enabled_entities()` in `load()`, clearing `ranges` / `tool_colors` / `color_print_colors` in `reset()`, and public `apply_pending_updates(&mut self)`.
- **Deferred:** OpenGL texture/VBO uploads, GPU memory accounting, and renderer shader uniform sync inside `ViewerImpl::render()`.
