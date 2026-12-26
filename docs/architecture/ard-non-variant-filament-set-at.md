# Non-Variant Filament Vector `set_at` Front-Copy Resize (`OrcaSlicer.cpp:3738-3773`, `Config.hpp:451-472`)

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:3738-3773`:
  - In `CLI::run`, `--load-filaments` iterates over each loaded filament slot in order (`index = 0..n`, target slot `filament_index - 1`).
  - Keys in `{"compatible_prints", "compatible_printers", "model_id", "dev_model_name", "filament_settings_id"}` and `filament_dev_options` are skipped before reaching `set_at`.
  - For every remaining vector key present in a loaded filament config, `m_print_config.option(opt_key, true)` returns the existing embedded vector or constructs a 1-element vector initialized from `FullPrintConfig::defaults()`.
  - For non-variant filament keys (`:3770-3772`), upstream calls `opt_vec_dst->set_at(opt_vec_src, filament_index - 1, 0)`. Loaded filaments that omit `opt_key` never call `set_at`.
- `OrcaSlicer/src/libslic3r/Config.hpp:451-472`:
  - `ConfigOptionVector<T>::set_at(rhs, i, j)` resizes `this->values` to `i + 1` whenever `this->values.size() <= i`, filling newly created slots with a copy of `this->values.front()` (not the option's default and not `null`).
  - Assigning from an empty source vector throws `ConfigurationError("ConfigOptionVector::set_at(): Assigning from an empty vector")`.
  - Consequently, for an option absent from embedded project settings:
    - Leading omission `[omit, v1]` produces `[default, v1]`.
    - Trailing omission `[v0, omit]` stays length 1 (`[v0]`).
    - Interior omission `[v0, omit, v2]` grows via `values.front()` to `[v0, v0, v2]`.

## Ares Destination Boundary

- `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs`:
  - Expose `pub(super) fn try_default_value(key: &str) -> Option<RawConfigValue>` decoding element 0 of the registered `PrintConfigDef` default wire value without panicking on unregistered keys, reused by both `SparseVariants::default_value` and `filament_slot`.
- `crates/ares-core/src/project/domain/profile_input/overlay/filament_slot.rs`:
  - Replace the per-index `filament_slot` fallback shell (which previously expanded every key to `selected` and filled omitted slots independently from `embedded_raw` or option defaults; see `docs/architecture/filament-slot-default-fallback.md`) with sequential `overlay_non_variant_filament_vector()` matching `OrcaSlicer.cpp:3738-3773` and `Config.hpp:451-472`.
- `crates/ares-core/src/project/domain/profile_input/overlay.rs`:
  - Add `FilamentSlots::target(source)` and delegate the non-variant branch in `merged_profile_raw` directly to `overlay_non_variant_filament_vector()`.

## Included Upstream Behavior

- Sequential `option(opt_key, true)` + `set_at(src, target, 0)` growth across dense and sparse `--load-filaments` slots (e.g. `f0;;f2`) for all non-variant filament vector options (booleans, floats, integers, strings, enums), covering leading omission (`[default, v1]`), trailing omission (`[v0]`), interior omission front-copy (`[v0, v0, v2]`), and embedded-present sparse overrides.
- Skipping `SKIPPED_BY_SET_AT` keys before `set_at`.
- Preserving the `InvalidInput` error `"ConfigOptionVector::set_at(): Assigning from an empty vector"` when a loaded filament supplies an empty vector for a non-skipped option.

## Deferred Upstream Behavior & Native UB Note

- Unregistered non-variant filament keys absent from `options::registry::option_definition` continue to fall back to `RawConfigValue::Null` only if resizing an empty vector with no embedded element and no registered default.
- Separate upstream Native UB observed during multi-extruder verification (excluded from Ares parity targets): `OrcaSlicer/src/libslic3r/GCode.cpp:1521-1524` declares an uninitialized stack `Vec3f gcode_last_pos` before calling `GCodeProcessor::get_last_position_from_gcode()` (`OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:4331-4392`), which only writes axes present in `change_filament_gcode`. When `change_filament_gcode` omits `X` (e.g., Bambu Lab H2D with prime tower enabled), `generate_path_to_wipe_tower()` (`GCode.cpp:887-1002`) reads uninitialized stack memory for `gcode_last_pos[0]`, causing divergence even between official and seeded Native binaries.
