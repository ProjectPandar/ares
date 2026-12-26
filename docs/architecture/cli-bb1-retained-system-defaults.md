# CLI Retained System Printer/Process Defaults With Multiple Positional Inputs

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1740`: resets `is_bbl_3mf = false` on every positional input after the first.
- `OrcaSlicer/src/OrcaSlicer.cpp:1820-1895`: captures `current_printer_system_name`, `current_process_system_name`, `current_filaments_system_name`, and `current_different_settings` when loading the first BBL-family 3MF; subsequent positional inputs do not clear these retained system preset names.
- `OrcaSlicer/src/OrcaSlicer.cpp:2539,2793`: gates `--uptodate` refresh-file loading and unloaded project filament slot refresh on `is_bbl_3mf`, so a second positional input suppresses both.
- `OrcaSlicer/src/OrcaSlicer.cpp:2778,3167-3200`: `load_project_preset` fills retained system printer defaults whenever `new_printer_name.empty() && load_machine_config.empty()` and retained system process defaults whenever `new_process_name.empty() && load_process_config.empty()`, using `refresh_unlisted = up_config_to_date || any_dirty`. Neither call is gated on final `is_bbl_3mf`.

## Ares Destination Boundary

- `crates/ares-cli/src/direct_stl/plates.rs` (`saved_catalog`) and `crates/ares-cli/src/direct_stl.rs`:
  - Load the installed system preset catalog whenever the first positional model is a saved 3MF (`CliModel::Saved(_)`), even when `--load-settings` or `--load-filaments` is supplied.
  - Core (`crates/ares-core/src/project_slice/cli_stl.rs`) already passes `ProjectPresetRefresh::saved_catalog(catalog, cli_bbl_3mf)`, which selects `RefreshScope::ProjectMachineProcess(Some(selected))` when `cli_bbl_3mf == false` so retained printer/process defaults fill without refreshing unloaded filament slots.
- `crates/ares-cli/src/native_refresh/saved.rs` (`load_for_explicit_export`, `load_for_saved_export`), `crates/ares-cli/src/settings_export.rs` (`export_explicit`), and `crates/ares-core/src/profiles/entry/cli_presets/export.rs` (`export_settings_with_load_settings`):
  - Gate `load_for_explicit_saved` on `cli_bbl_3mf` so a followed BBL 3MF (`cli_bbl_3mf == false`) never refreshes unloaded filament slots via `filament_full`.
  - For a followed BBL 3MF (`bbl && !cli_bbl_3mf`) with explicit `--load-settings` and/or `--load-filaments` (with or without `--uptodate`), resolve the installed system catalog and pass it to `export_settings_with_load_settings` via `ProjectPresetRefresh::saved_catalog(catalog, false).with_cli_uptodate(uptodate)` so retained printer/process defaults fill identically to Native while unloaded filaments stay untouched.

## Included and Deferred Behavior

- **Included**:
  - Multi-input `--slice` with a saved BBL 3MF first + second positional input under `--load-settings` (machine-only or process-only), `--load-filaments`, both together, and `--uptodate`.
  - Multi-input `--export-settings` with a saved BBL 3MF first + second positional input under `--load-settings`, `--load-filaments`, and `--uptodate`.
- **Deferred**:
  - Single-input non-BBL 3MF preset refresh (covered by `cli-catalog-placement-and-non-bbl-refresh.md`).
