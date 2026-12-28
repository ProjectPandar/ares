# Filament Slot Count with Short `filament_diameter`

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1823,1893` (`filament_count = current_filaments_name.size()`, from `filament_settings_id`)
- `OrcaSlicer/src/OrcaSlicer.cpp:3202-3205` (`inherits_group` and `different_settings_to_system` resized to `filament_count + 2`)
- `OrcaSlicer/src/OrcaSlicer.cpp:3516-3548` (`filament_self_index` validation and regeneration sized to `filament_count`)
- `OrcaSlicer/src/OrcaSlicer.cpp:4243-4244` (`resize_mixed_filament_metadata(m_print_config, filament_count, filament_count)`)
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10654-10672,11402-11452` (`set_num_filaments`, `normalize_filament_values_to_variants`, `resize_mixed_filament_metadata`)
- `OrcaSlicer/src/libslic3r/Config.hpp:901,1085,1426,1978` (`ConfigOptionVector::is_nil()` inspects all vector elements)

When a saved multi-filament BBL 3MF carries a `filament_diameter` vector shorter than the authored `filament_settings_id` slot list (e.g. `filament_diameter = ["1.75"]` in a 2-extruder project), upstream `CLI::run` still derives `filament_count` from `filament_settings_id.size()` (`OrcaSlicer.cpp:1823,1893`). Consequently, `filament_self_index`, `filament_settings_id`, the seven `filament_is_mixed` / `filament_mixed_*` vectors, `different_settings_to_system`, and `inherits_group` all retain the authored 2-slot width rather than shrinking to `filament_diameter.size()`.

## Rust Destination Boundary

- `crates/ares-core/src/project/raw_settings/filament_variants.rs`
  - In `ProjectSettingsRaw::normalize_preset_filament_config`, when `SelfIndexRule::Refresh` runs, derive `count` from `decoded_vector_len("filament_settings_id")` when non-zero (falling back to `decoded_vector_len("filament_diameter")` only when `filament_settings_id` is absent or empty). This preserves authored `filament_settings_id` slots and `filament_self_index` sizing (`OrcaSlicer.cpp:1823,1893,3516-3548`) so `initialize_cli_loaded_project_config` sizes mixed metadata and preset groups to `filament_count`.
- `crates/ares-core/src/options/config_export/collector.rs`
  - Compute `active_count` using `filament_diameter.0.len().max(filament_settings_id.0.len())` so numeric vectors in multi-filament projects with a short `filament_diameter` vector do not drop non-nil trailing filament slots.
- `crates/ares-core/src/project/load/settings/empty_vectors.rs`
  - Compute `filament_count` using `filament_diameter.0.len().max(filament_settings_id.0.len())` so empty-vector crash guards recognize multi-filament projects with a short `filament_diameter` vector.
- `crates/ares-cli/tests/orca_parity/option_coverage/filament_stats_vectors.rs`
  - Add dual-lane Native vs Ares parity tests for a 2-extruder saved project whose `filament_diameter`, `filament_density`, and `filament_cost` vectors have length 1 (both with `filament_self_index` present and absent).

## Included and Deferred Behavior

- **Included:** Authored `filament_settings_id` slot count preservation during `SelfIndexRule::Refresh` normalization, active numeric-vector export count, and empty-vector guard filament count when `filament_diameter` is shorter than `filament_settings_id`.
- **Deferred:** `PresetBundleLoad` single-preset normalization (`Preset.cpp:568-598`) continues to size standalone presets by `filament_diameter.size()` when no multi-slot project `filament_settings_id` applies.

## Existing Scaffolding

`filament_variants.rs:normalize_preset_filament_config` previously used `decoded_vector_len("filament_diameter")` unconditionally even under `SelfIndexRule::Refresh`, truncating `filament_settings_id` and `filament_self_index` on saved multi-filament projects with a short `filament_diameter` vector. `collector.rs` and `empty_vectors.rs` likewise read only `filament_diameter.0.len()`. This change aligns those three call sites with `OrcaSlicer.cpp:1823,1893,3202-3205,3516-3548,4243-4244`.
