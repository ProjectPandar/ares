# libvgcode Per-Vertex Joint Flag, Depth Bias, Mutable Palettes, and Tool View

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundaries

1. **Per-Vertex `is_joint`, `Vec4` Positions, and Depth Bias (`extract_pos_and_or_hwa`)**
   - Upstream: `OrcaSlicer/src/libvgcode/include/Types.hpp:42` (`Vec4`), `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1032-1120` (`is_line`, `is_joint`, `extract_pos_and_or_hwa`).
   - `is_joint(vertices, i)` detects where two valid segments meet at vertex `i`, including across a repeated in-place phantom vertex that starts a split path.
   - `positions_vec4` packs `[x, y, z - (extrude ? 0.5 * h : 0), layer_id + (is_joint ? 0.5 : 0.0)]`.
   - `heights_widths_angles` packs `[height, width, angle, bias]` with depth bias `0.05` for wipes, `0.1` for options, and `0.0` otherwise.
   - Destination: `crates/ares-vgcode/src/types.rs` (`Vec4`), `crates/ares-vgcode/src/viewer/heights_widths.rs`.

2. **Mutable Role/Option Colors, Palette Setters, and `update_colors` Padding**
   - Upstream: `OrcaSlicer/src/libvgcode/include/Viewer.hpp:167-212,240-264`, `OrcaSlicer/src/libvgcode/src/ViewerImpl.cpp:1462-1474,1844-1935`.
   - Exposes `get/set/reset_default_extrusion_roles_colors`, `get/set/reset_default_options_colors`, `get/set_tool_colors`, `get_tool_colors_count`, `get/set_color_print_colors`, `get_color_print_colors_count`, and `set_color_range_palette`.
   - `get_vertex_color` reads the viewer's mutable role and option palettes instead of static defaults, and `update_colors` pads `tool_colors` with `DUMMY_COLOR_WITH_ALPHA` up to `max_used_extruder_id + 1`.
   - Destination: `crates/ares-vgcode/src/viewer/palettes.rs`, `crates/ares-vgcode/src/viewer/colors.rs`, `crates/ares-vgcode/src/viewer.rs`.

3. **`ViewType::Tool` Exposure in `ares-wasm`**
   - Upstream: `OrcaSlicer/src/libvgcode/include/Types.hpp:78-100` (`EViewType::Tool`, all 17 view types).
   - Destination: `crates/ares-wasm/src/colors.rs` (`VIEW_TYPES = ViewType::ALL`).

## Included vs Deferred

- **Included:** `Vec4`, `is_joint`, `positions_vec4*`, `heights_widths_angles*`, mutable role/option/tool/color-print/color-range palettes, `update_colors` tool-palette padding, and `ViewType::Tool` WASM exposure.
- **Deferred:** OpenGL buffer/texture uploads, shader uniforms, and `ViewerImpl` lifecycle/query APIs (`reset`, `get_options`, `get_bounding_box`, `get_time_modes`, covered in the next slice).
