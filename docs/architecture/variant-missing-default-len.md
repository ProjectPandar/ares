# Per-Variant Missing Default Length After `filament_self_index` Regeneration

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:3516-3546`: validates `m_print_config`'s
  `filament_self_index` against `filament_count` (`min >= 1`,
  `max == filament_count`, `size >= filament_count`) and regenerates it to
  `[1, ..., filament_count]` whenever stale or out of range.
- `OrcaSlicer/src/OrcaSlicer.cpp:3566-3570` and
  `OrcaSlicer/src/libslic3r/PrintConfig.cpp:11402-11428`
  (`normalize_filament_values_to_variants`): materializes any per-variant option
  defined only by a loaded filament at its 1-element default, then expands it
  to `self_index->size()` only if the validated/regenerated `filament_self_index`
  satisfies `filament_count > 0 && filament_count < self_index->size()`.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs`:
  compute `resolved_self_index(embedded, filament_count)` once using the
  `OrcaSlicer.cpp:3516-3546` validity rule, reuse it for `variant_ranges`, and
  store `missing_default_len` on `SparseVariants` (`ids.len()` when
  `filament_count > 0 && ids.len() > filament_count`, else `1`), replacing the
  unvalidated `missing_default_len(embedded)` helper that inspected stale
  `embedded["filament_self_index"]` before regeneration.

## Included and Deferred Behavior

- **Included:** Bounding missing per-variant default initialization to the
  regenerated `filament_self_index` length when `embedded["filament_self_index"]`
  disagrees with `filament_count` (for example non-BBL projects truncated to a
  smaller `filament_count`).
- **Deferred:** None; `default_value` and slot replacement logic stay unchanged.
