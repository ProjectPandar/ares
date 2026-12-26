# Painted Base Region Opening Paths Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp:1194` (`apply_mm_segmentation`) and `PrintObjectSlice.cpp:1302` (`apply_fuzzy_skin_painting`):
  - After subtracting painted color or fuzzy-skin masks from the parent `LayerRegion` slices (`mine` / `layer_region_remaining_polygons`), upstream filters thin unprintable slivers with:
    ```cpp
    mine = opening(union_ex(mine), scaled<float>(5. * EPSILON), scaled<float>(5. * EPSILON));
    ```
  - Immediately afterward (`:1199` / `:1309`), upstream converts the resulting `Polygons` to `ExPolygons` with `union_ex(mine)`.
- `OrcaSlicer/src/libslic3r/ClipperUtils.cpp:704-711, 490-495`:
  - `Slic3r::opening(const Slic3r::ExPolygons&, float, float)` executes `c2_offset2_closed(ExPolygonsProvider(expolygons), -delta1, delta2, DefaultJoinType, DefaultMiterLimit, out)` directly into `C2::Paths64` via `c2_offset_closed_paths` (preserving the `c2_offset_as_group` check and avoiding any `PolyTree64` roundtrip), then returns `c2_to_polygons(out)`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/region_slices/painted/apply.rs` (`split_layer`):
  - Replace `paths(opening_ex(&union_ex(&mine, FillRule::NonZero)?, delta, JoinType::Miter, 3.0)?)` with `opening_paths(&paths(union_ex(&mine, FillRule::NonZero)?), delta, delta, JoinType::Miter, 3.0)?`.
- `crates/ares-core/src/project_slice/region_slices/painted/apply/fuzzy.rs` (`split_layer`):
  - Apply the same `opening_paths` replacement for `layer_region_remaining_polygons` matching `PrintObjectSlice.cpp:1302`.

## Included and Deferred Behavior

- **Included**: Matching `Slic3r::opening(const ExPolygons&, float, float)` via `opening_paths` (`c2_offset_closed_paths` directly to `Paths64`, no `PolyTree64` roundtrip) in painted multi-material and painted fuzzy-skin base-region cleanup.
- **Deferred**: No changes to `closing_ex` multi-region merge or Voronoi graph segmentation.
