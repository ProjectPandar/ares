# Object Used-Filament Extruder Collection

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintRegion.cpp:79-118` (`PrintRegion::collect_object_printing_extruders`): feature selectors are clamped to the first filament when `<= 0` or when `selector - 1 >= filament_diameter.size()`; the six feature selectors are gated by wall loops, `Print::has_brim()` (`Print.cpp:852-854`), infill density, and shell layers.
- `OrcaSlicer/src/libslic3r/Model.cpp:2682-2743` (`ModelVolume::extruder_id`, `ModelVolume::get_extruders`): non-printing volumes (negative, support blocker/enforcer, invalid) and precise-seam helper volumes contribute no extruder. Printing volumes contribute every painted `mmu_segmentation_facets` state with non-empty triangles (1-based state index) plus the base extruder id, which falls back from a nonzero volume option to the object option and defaults to 1 when absent.
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:4565-4584` (`PrintObject::object_extruders`, **B**): collects `this->all_regions()` feature extruders plus `ModelVolume::get_extruders()` for every model volume. A height range contributes only through the regions it actually created; it is never read as a raw range option here.
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:4586-4602` (`PrintObject::printing_extruders`, **C**): starts from B; when `PrintObject::has_support_material()` (`Print.hpp:506-511`: `enable_support`, `enforce_support_layers > 0`, or `raft_layers > 0`) holds, appends positive `support_filament` and `support_interface_filament` selectors clamped to `filament_count > 0 ? filament_count - 1 : 0`; if the result is empty it pushes slot 0; finally sorts and deduplicates.
- `OrcaSlicer/src/libslic3r/Print.cpp:689-727` (`Print::object_extruders`, `Print::append_model_object_extruders`, **A**): collects every object's print-region extruders, then appends each model volume's `get_extruders()` values and each raw layer-range `extruder > 0` value as zero-based slots; finally sorts and deduplicates. This is equivalent to the union of B over all objects plus all raw height-range extruders.
- `OrcaSlicer/src/libslic3r/Print.cpp:730-805` (`Print::support_material_extruders`, `Print::append_support_extruders`, `Print::extruders`): print-level support selectors `0` mean the object's current extruders; positive selectors above the filament count clamp to slot 0; `Print::extruders` starts from A and is the print-level candidate set for tool ordering and validation.

## Rust Destination Boundary

- `crates/ares-core/src/project/effective_config/usage.rs` owns the three pure collectors and the print-wide brim predicate:
  - `append_object_filaments` implements **B** (regions plus printing-volume painted/base extruders, no raw layer ranges).
  - `append_printing_filaments` implements **C** on top of B, including the support-material selectors with the last-slot clamp and the empty-result slot 0.
  - `append_print_object_filaments` implements **A** over all object inputs: B for every object plus the raw `layer_range_extruders` values, sorted and deduplicated.
- `crates/ares-core/src/project_slice/extruders.rs` exposes the per-object B/C and print-level A queries plus the `Print::extruders(false)` composite (A + print-level support extruders + tower selector). Every caller selects the collector matching its upstream line; no caller appends layer ranges or support filaments itself.
- `collect_usage` uses A for its object-filament list before applying the print-level support selector rules.

## Included and Deferred Upstream Behavior

- **Included**: painted facet extruder slots (including states beyond the saved filament count, which keep `Print::extruders()` length intact for `normalize_fdm_2`), base volume extruder fallback, precise-seam helper exclusion, clipped region feature selection, print-wide `has_brim` gating, raw height-range inclusion only in A, C's support-filament inclusion and last-slot clamp, print-level support clamp to slot 0, and A's raw `value - 1` range slots.
- **Deferred**: `ModelVolume::update_extruder_count` repaint clamping on printer changes, `Print::extruders(true)` custom-G-code tool-change slots, and tower-selector insertion outside the print-level candidate helpers; each belongs to its own apply/emission path.

## Compatibility Shell Status

The earlier single `append_object_filaments` collector mixed A, B, and C: it added raw height ranges to every object and omitted support filaments from per-object callers. The three collectors above replace that shell; the old unified behavior has no remaining caller.
