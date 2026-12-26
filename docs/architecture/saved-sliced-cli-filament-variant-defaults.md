# Saved Sliced 3MF Export: CLI Filament-Variant Default Completion

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:4250-4259`: before executing CLI export/slice actions on FFF projects, `CLI::run` synchronizes `m_print_config` with `FullPrintConfig` defaults (`fff_print_config.apply(m_print_config, true); m_print_config.apply(fff_print_config, true);`) and runs `normalize_filament_values_to_variants(m_print_config)` so newly defaulted per-variant filament vectors match the project's `filament_self_index` layout.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8198-8204`: the GUI/plater `SavedArchiveConfig::Secure` save path writes the loaded project config without running `CLI::run`'s `FullPrintConfig` variant completion.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/archive.rs`:
  - Call `raw.complete_filament_variant_defaults(false)?;` for CLI `ArchiveSource::Saved` exports (`!matches!(config, SavedArchiveConfig::Secure)`), matching the unsliced CLI route (`project/domain/profile_input/three_mf.rs`) and the plain/STL sliced route (`archive.rs:163-166`).
  - Leave `SavedArchiveConfig::Secure` unchanged.

## Included and Deferred Behavior

- **Included**: CLI `--slice N --export-3mf` of saved 3MF projects whose `Metadata/project_settings.config` omits newer per-variant filament keys (e.g. `filament_pre_cooling_temperature*`, `filament_ramming_*`, `filament_retract_length_nc`, `activate_air_filtration`, `during_print_exhaust_fan_speed`) under a multi-filament `filament_self_index`.
- **Deferred**: Non-FFF printer technologies (`OrcaSlicer.cpp:4260`).
