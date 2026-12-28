# `--load-settings` JSON Array `handle_legacy` Value Migration

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:1008-1058` (`DynamicConfig::load_from_json`):
  - For every JSON array entry, calls `this->handle_legacy(opt_key, value_str)` (`:1010`) in place before resolving `optdef` (`:1017-1031`) to choose the array separator (`;` for `coStrings`, `#` for `coPointsGroups`, `,` otherwise), appends the encoded array via `parse_str_arr` into `value_str` (`:1052`), and passes `(opt_key, value_str)` to `set_deserialize(opt_key, value_str, substitution_context)` (`:1058`).
- `OrcaSlicer/src/libslic3r/Config.cpp:606, 686-711` (`ConfigBase::set_deserialize_nothrow`):
  - Runs `handle_legacy(opt_key, value)` on the serialized array wire string before deserialization and before `ConfigSubstitution` fallback (`:686-711`).
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:9844-9881, 9941-9963` (`PrintConfigDef::handle_legacy`):
  - Migrates legacy values inside array-backed options including `nozzle_volume_type` / `default_nozzle_volume_type` (`"Big Traffic"` -> `"High Flow"`, `"Normal"` -> `"Standard"`), `extruder_type` (`"DirectDrive"` -> `"Direct Drive"`), `filament_type`, `*_extruder_variant*`, and `different_settings_to_system`.

## Rust Destination Boundary

- `crates/ares-core/src/project/raw_settings/legacy.rs`:
  - Expose the existing `Config.cpp:1008-1058` `normalize_legacy_array` helper (parameterized by `migrate_feature_filament: bool`) so preset loading and 3MF loading share the exact same array-wire migration path, preserving the original `RawConfigValue::List` untouched when the wire string is unchanged.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs` (`sanitize_preset_fields`):
  - Route `RawConfigValue::List(items)` through `raw_settings::normalize_legacy_array` before `validate_and_substitute_entry`, instead of passing an empty wire string to `handle_legacy`.

## Included and Deferred Behavior

- **Included**:
  - `--load-settings` and `--load-filaments` JSON preset arrays containing legacy enum or string values handled by `PrintConfigDef::handle_legacy` (such as `default_nozzle_volume_type`, `nozzle_volume_type`, `extruder_type`, `filament_type`, and `different_settings_to_system`), avoiding spurious `config_value_substituted` warnings and value corruption.
- **Deferred**:
  - 3MF `Metadata/project_settings.config` array entries already route through `raw_settings/legacy.rs::normalize_legacy_array`.
- **Compatibility Shells**:
  - None; `sanitize_preset_fields` and `ProjectSettingsRaw::handle_legacy_entries` share the same upstream `Config.cpp:1008-1058` array-migration boundary.
