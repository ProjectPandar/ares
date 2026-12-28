# Machine-Switch Default Process Gate (`OrcaSlicer.cpp:3466-3481`)

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1544-1551` — initializes `current_extruder_count = 1`, `new_extruder_count = 1`, `current_print_variant_count = 1`, `new_printer_variant_count = 1`, and `new_default_process_name = ""`.
- `OrcaSlicer/src/OrcaSlicer.cpp:1820-1827` — captures `current_printer_name`, `current_extruder_count` (from `nozzle_diameter` when present), and `current_print_variant_count` (from `print_extruder_variant`, defaulting to its single-element definition default when absent) for a BBL-family 3MF (`is_bbl_3mf`).
- `OrcaSlicer/src/OrcaSlicer.cpp:2321-2323` — captures `new_default_process_name` from the loaded machine preset's `default_print_profile` option (empty when absent or empty in the loaded machine config).
- `OrcaSlicer/src/OrcaSlicer.cpp:2972-2977` — sets `machine_switch = true` when a BBL-family 3MF loads a different machine preset without a loaded process preset and the retained process is not already compatible with the new machine.
- `OrcaSlicer/src/OrcaSlicer.cpp:3336-3341` — updates `new_extruder_count` and `new_printer_variant_count` after overlaying the loaded machine config onto `m_print_config` (when `nozzle_diameter` is present; `printer_extruder_variant` falls back to its single-element default when absent).
- `OrcaSlicer/src/OrcaSlicer.cpp:3409` — refreshes `current_print_variant_count` when `--uptodate` updates the retained process config.
- `OrcaSlicer/src/OrcaSlicer.cpp:3445-3481` — under `machine_switch`, when `new_process_name.empty()` and `(current_extruder_count != new_extruder_count) || (current_print_variant_count != new_printer_variant_count)`:
  1. If `new_default_process_name` is empty (`:3467-3470`), exit with `CLI_CONFIG_FILE_ERROR` (`-5`, exit code `251`, empty stderr, `result.json` error `"The input preset file is invalid and can not be parsed."`).
  2. Otherwise (`:3472-3481`), load `<resources_dir>/profiles/BBL/process_full/<new_default_process_name>.json` via `load_config_file`. When the file does not exist, emit `operator(): can not find setting file: <path>\n` on stderr and exit with `CLI_FILE_NOT_FOUND` (`-3`, exit code `253`, `result.json` error `"The input files to the slicer are not found."`).

Because `CLI::run` executes this check during shared config composition before dispatching to `--export-3mf`, `--export-settings`, `--slice`, or `--info`, all four CLI actions share the same exit behavior.

## Included vs. Deferred Upstream Behavior

- **Included**:
  - Computing the exact extruder and variant counts and `new_default_process_name` during CLI saved-project profile overlay (`OrcaSlicer.cpp:1544-1551,1820-1827,2321-2323,3336-3341,3409,3445-3481`).
  - Returning `CLI_CONFIG_FILE_ERROR` (`-5` / `251`) on empty `default_print_profile` and `CLI_FILE_NOT_FOUND` (`-3` / `253`) on missing `<resources>/profiles/BBL/process_full/<default_print_profile>.json` across `--export-3mf`, `--export-settings`, `--slice`, and `--info`.
- **Deferred (unreachable in OrcaSlicer 2.5.0)**:
  - `OrcaSlicer/src/OrcaSlicer.cpp:3482-3505` (`DynamicPrintConfig::update_values_from_single_to_multi` and `DynamicPrintConfig::update_values_from_multi_to_multi` in `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10889-10993,11055-11244`) and `OrcaSlicer/src/OrcaSlicer.cpp:4060-4102` (`DynamicPrintConfig::update_values_from_multi_to_multi_2` in `PrintConfig.cpp:11246`).
  - Neither Official OrcaSlicer 2.5.0, Seeded OrcaSlicer 2.5.0, nor upstream `OrcaSlicer/resources/` ships `profiles/BBL/process_full/`, so `:3477` always exits `-3` before `:3482` is reached. If a custom resource tree supplies that file, `ares-cli` refuses with an explicit deferred-feature error rather than silently continuing without the variant rewrite.

## Ares Destination Boundary

- `crates/ares-core` (platform-neutral, no filesystem I/O):
  - `crates/ares-core/src/slice_error.rs` & `slice_error/display.rs`: typed `SliceError::MachineSwitchDefaultProcess { profile: String }`.
  - `crates/ares-core/src/project/domain/profile_input/overlay/machine_switch.rs`: `check_variant_change` implementing `OrcaSlicer.cpp:3466-3474`.
  - `crates/ares-core/src/project/domain/profile_input/three_mf.rs`: calls `check_variant_change` on CLI routes (`load_names.is_some() && full_fff_config.is_none()`) after machine/retained overlay and before CLI overrides, leaving plater `PresetBundle` selection untouched.
  - `crates/ares-core/src/profiles/entry/cli_presets/export.rs`: `CliPresetProject::validate_saved_load_settings` runs the same machine-switch variant check for saved-project `--info` invocations with `--load-settings`.
- `crates/ares-cli` (filesystem & CLI exit adapter):
  - `crates/ares-cli/src/failure/preset_stages.rs` & `failure/mapping.rs`: maps `SliceError::MachineSwitchDefaultProcess { profile }` to `CliFailure::downward_config` (`-5` / `251`) when `profile` is empty, checks `<resources>/profiles/BBL/process_full/<profile>.json` via `installed_resources::resolve(None)`, maps missing files to `CliFailure::downward_missing` (`-3` / `253`), and refuses present files as deferred.
  - `crates/ares-cli/src/export_3mf.rs`, `settings_export.rs`, `cli_info.rs`, and the existing slice error paths forward `SliceError::MachineSwitchDefaultProcess` through `slice_error_to_failure`.
