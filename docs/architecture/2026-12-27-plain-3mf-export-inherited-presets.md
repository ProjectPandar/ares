# Plain and Prusa 3MF Unsliced Export Inherited Preset Resolution

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:2084-2135,2205-2374,3202-3206,3372-3385,4241-4256` (`CLI::run`): resolves inherited system and `--datadir` user presets through `load_config_file` / `PresetBundle` identically for STL, plain/Prusa `.3mf`, and saved BBS `.3mf` inputs before serializing `Metadata/project_settings.config`.

## Rust Destination Boundary

- `crates/ares-core/src/profiles/load_settings.rs`: `export_settings` (invoked via `crates/ares-core/src/project/export/project_settings.rs:write` from `crates/ares-core/src/project/export/saved_presets.rs:365,389`).

## Included

- Remove the legacy `"3MF export requires flattened presets"` rejection in `load_settings::export_settings` so plain and Prusa `.3mf` unsliced `--export-3mf` admits inherited system and `--datadir` user presets already resolved by `compose_with_project`.
- Populate `printer_settings_id`, `print_settings_id`, `print_compatible_printers`, and `different_settings_to_system` from the admitted/resolved presets (`load_settings_preset_names` + `compose_with_project`) rather than reading un-inherited child JSON fields.
- Keep authored `filament_id` and preset `name` semantics from `OrcaSlicer.cpp:2250-2255,3616-3622`.

## Deferred

- Per-slot multi-filament `ConfigOptionVector::set_at` and variant-vector merging in plain/Prusa `.3mf` unsliced export (handled in the follow-up slice).
