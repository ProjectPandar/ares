# Object Used-Filament Extruder Collection

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintRegion.cpp:79-118` (`PrintRegion::collect_object_printing_extruders`): feature selectors are clamped to the first filament when `<= 0` or when `selector - 1 >= filament_diameter.size()`; the six feature selectors are gated by wall loops, brim, infill density, and shell layers.
- `OrcaSlicer/src/libslic3r/Model.cpp:2682-2743` (`ModelVolume::extruder_id`, `ModelVolume::get_extruders`): non-printing volumes (negative, support blocker/enforcer, invalid) and precise-seam helper volumes contribute no extruder. Printing volumes contribute every painted `mmu_segmentation_facets` state with non-empty triangles (1-based state index) plus the base extruder id, which falls back from a nonzero volume option to the object option and defaults to 1 when absent.
- `OrcaSlicer/src/libslic3r/Print.cpp:689-727` (`Print::object_extruders`, `Print::append_model_object_extruders`): collects all print-region extruders, then appends each model volume's `get_extruders()` values and each layer-range `extruder > 0` value as zero-based slots.
- `OrcaSlicer/src/libslic3r/Print.cpp:730-805` (`Print::support_material_extruders`, `Print::append_support_extruders`, `Print::extruders`): support selectors `0` mean the object's current extruders; positive selectors above the filament count clamp to slot 0, and the final union feeds `normalize_fdm_2` (`PrintApply.cpp:1350-1369, 2209-2210`, `PrintConfig.cpp:10478-10527`).

## Rust Destination Boundary

- `crates/ares-core/src/project/effective_config/usage.rs` owns the single object-part collector `append_object_filaments`: region feature selectors with upstream clamping, printing-volume painted states and base extruder id, and height-range `extruder > 0` entries. `collect_usage` also uses the upstream support clamp.
- `crates/ares-core/src/project_slice/extruders.rs` (`collect_project_object_extruders`) delegates to the same `object_usage_input` + `append_object_filaments` collector instead of maintaining a second region/volume implementation.

## Included and Deferred Upstream Behavior

- **Included**: painted facet extruder slots (including states beyond the saved filament count, which keep `Print::extruders()` length intact for `normalize_fdm_2`), base volume extruder fallback, precise-seam helper exclusion, layer-range extruder inclusion, and the support-selector clamp to slot 0.
- **Deferred**: `ModelVolume::update_extruder_count` repaint clamping on printer changes and `Print::extruders(true)` custom-G-code tool-change slots; both belong to their own apply/emission paths.

## Compatibility Shell Status

`project_slice/extruders.rs` previously duplicated region clamping and volume collection while `usage.rs` duplicated a weaker version (no painted states, no precise-seam exclusion, no region/support clamp). Both now call the shared object-part collector.
