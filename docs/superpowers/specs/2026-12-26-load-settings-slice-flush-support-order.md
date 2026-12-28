# `--load-settings --slice` `filament_is_support` Count vs `FullPrintConfig::validate` Order

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:3925-3934`:
  - After merging presets and computing `project_filament_count`, checks `filament_is_support->size() != project_filament_count` and exits with `CLI_CONFIG_FILE_ERROR` (`-5`, POSIX `251`), writing `result.json` (`return_code: -5`, `error_string: "The input preset file is invalid and can not be parsed."`).
- `OrcaSlicer/src/OrcaSlicer.cpp:4277-4284`:
  - Runs `m_print_config.validate(true)` (`CLI_INVALID_VALUES_IN_3MF` = `-18`, POSIX `238`) strictly after the `filament_is_support` count check.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/preset_stages.rs`:
  - Extract the `flush_matrix::prepare_palette` + `rebuild_matrix` check (`OrcaSlicer.cpp:3925-3934`) into a shared helper `check_flush_support_count(project, overrides)` so both `preset_stages::run` (`--export-settings`) and `profile_entry::load_profile_slice` (`--slice`) share the exact same gate.
- `crates/ares-core/src/project_slice/profile_entry.rs:259-283` (`load_profile_slice`):
  - Run `preset_stages::check_flush_support_count` before `loaded.settings().validate_loaded_config(...)` when `project.validate_config` is enabled on non-embedded `--load-settings` routes, so `filament_is_support` count mismatch (`rc=251` / `-5`) takes precedence over `FullPrintConfig::validate(true)` (`rc=238` / `-18`), matching `--export-settings` and upstream.

## Included and Deferred Behavior

- **Included**:
  - `--load-settings ... --load-filaments f1;f2 --slice 0 <stl>` when `filament_is_support` count mismatches `filament_colour` count alongside an invalid loaded config value (such as `layer_height = "0"` or `filament_flow_ratio = ["0.98", "0"]`).
- **Deferred**:
  - `--export-settings` (`preset_stages::run` + `profiles/entry/load_settings/compose.rs`) and saved 3MF routes already match upstream ordering.
- **Compatibility Shells**:
  - None; `load_profile_slice` directly mirrors the `OrcaSlicer.cpp:3925-3934` -> `:4277-4284` sequence.
