# CLI `--uptodate` Refresh on Unmarked 3MF Projects

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1740-1895` (`CLI::run`): only a BambuStudio/OrcaSlicer-marked archive (`is_bbl_3mf == true`) populates `filament_count` (`current_filaments_name.size()`) and `current_print_compatible_printers` from the embedded `Metadata/project_settings.config`. An unmarked 3MF still loads its embedded `Metadata/project_settings.config` via `LoadStrategy::LoadConfig` (`:1749`), leaving `filament_count == 0` and `current_print_compatible_printers` empty when no `--load-filaments` are given (`:2528-2529`).
- `OrcaSlicer/src/OrcaSlicer.cpp:2539`: `is_bbl_3mf && up_config_to_date` gates loading system refresh presets (`load_filaments_config` remains empty for unmarked archives).
- `OrcaSlicer/src/OrcaSlicer.cpp:3344-3367`: `!new_process_name.empty() || up_config_to_date` is **not** gated by `is_bbl_3mf`. When no replacement process preset is loaded under `--uptodate`, `:3366` assigns `print_compatible_printers = std::move(current_print_compatible_printers)` (empty).
- `OrcaSlicer/src/OrcaSlicer.cpp:3510-3548, 3836-3846`: `(load_filament_count > 0) || up_config_to_date || !load_filaments_config.empty()` is **not** gated by `is_bbl_3mf`. With `filament_count == 0` and `up_config_to_date == true`:
  1. `:3516-3546` detects that an embedded `filament_self_index` (e.g. `[1, 2]`) exceeds `filament_count == 0` (or is absent) and resizes `filament_self_index` to `[]`.
  2. `:3836-3846` checks whether `filament_extruder_variant` is present in `m_print_config`; if present with length `N`, it resizes `filament_self_index` to `N` filled with `1` (the `for (i < filament_count)` loop runs zero times). If `filament_extruder_variant` is absent, `filament_self_index` remains `[]`.
- `OrcaSlicer/src/OrcaSlicer.cpp:4250-4259` and `OrcaSlicer/src/libslic3r/PrintConfig.cpp:11402-11428` (`normalize_filament_values_to_variants`): after applying `FullPrintConfig` defaults, a `filament_self_index` of `[1, 1]` has `max == 1 < size == 2`, so every single-element `filament_options_with_variant` option (e.g. `activate_air_filtration`, `complete_print_exhaust_fan_speed`, `pressure_advance`, etc.) expands to length `N`. Without `--uptodate`, `[1, 2]` has `max == 2 >= size == 2` and leaves single-element vectors untouched.

## Rust Destination Boundary

- `crates/ares-core/src/project/raw_settings/filament_variants.rs`: `ProjectSettingsRaw::resize_refreshed_self_index` ports `:3516-3548` together with the `:3836-3846` `filament_extruder_variant`-length fill when `count == 0` and `filament_extruder_variant` is present.
- `crates/ares-core/src/project/load/profile_project.rs`: `LoadedProfileProject::apply_unmarked_uptodate` applies the unmarked `--uptodate` mutations (`print_compatible_printers = []` when no process preset was loaded; `resize_refreshed_self_index(0)` when no filament preset was loaded) to both `embedded_raw` and `sparse_settings` before `settings::resolve`, so both slicing (`materialize_with_overrides` -> `complete_filament_variant_defaults`) and settings/3MF export (`normalize_export_settings`) observe the refreshed `filament_self_index` and expanded variant defaults.
- `crates/ares-core/src/profiles/entry/cli_presets.rs`, `crates/ares-core/src/profiles/entry/cli_presets/export.rs`, and `crates/ares-core/src/project/export/saved_presets.rs`: forward independent `(load_settings_supplied, load_filaments_supplied)` gates for unmarked `--uptodate` archives.
- `crates/ares-cli/src/slice_plates/admission.rs`, `crates/ares-cli/src/settings_export.rs`, and `crates/ares-cli/src/direct_project.rs`: apply the unmarked `--uptodate` transition on `--slice 0`, selected-plate `--slice N`, `--export-settings`, and `--export-3mf` routes.

## Scope

- **Included**: Unmarked 3MF archives carrying `Metadata/project_settings.config` (and bare unmarked 3MFs without `Metadata/project_settings.config`) under `--uptodate` across `--export-settings`, `--slice 0`, `--load-settings ... --export-settings`, and `--export-3mf`.
- **Deferred**: Multi-input positional routing (`3mf + stl` / `3mf + 3mf` `--export-settings`) is owned by the positional-input routing layer and inherits this behavior through `settings_export::run`.
