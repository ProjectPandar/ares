# `spiral_mode` Materialized `filament_retract_when_changing_layer` G-code Config Block Echo

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10454-10462` (`DynamicPrintConfig::normalize_fdm_1`):
  - When `spiral_mode` is enabled, calls `this->opt<ConfigOptionBoolsNullable>("filament_retract_when_changing_layer", true)->values.assign(opt_n->values.size(), false)`.
  - Because `create = true`, this materializes `filament_retract_when_changing_layer` inside `Print::m_full_print_config` with non-nil `false` (`0`) entries even when the key was absent from `Metadata/project_settings.config`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8370-8379` (`GCode::append_full_config`):
  - Serializes every non-banned, non-nil key present in `cfg`, emitting `; filament_retract_when_changing_layer = 0` inside `; CONFIG_BLOCK_START`.

## Rust Destination Boundary

- `crates/ares-core/src/options/config_export/full_config.rs` (`write_entries`):
  - Treat `filament_retract_when_changing_layer` as a known applied config member when `settings.process.print.spiral_mode.0` is true (mirroring `crates/ares-core/src/options/project_config_views/retract.rs:138-140`), even when `filament_retract_when_changing_layer` was absent from `raw_settings` and has `full_config_default == false`.

## Included and Deferred Behavior

- **Included**:
  - Slicing projects with `spiral_mode = 1` (both `arachne` and `classic` wall generators) when `filament_retract_when_changing_layer` is absent from `Metadata/project_settings.config`, matching Native's `; filament_retract_when_changing_layer = 0` line in `; CONFIG_BLOCK_START`.
- **Deferred**:
  - All other keys written by `normalize_fdm_1` already have `full_config_default == true`, and runtime retraction application already handles `spiral_mode` in `options/project_config_views/retract.rs:138-140`.
- **Compatibility Shells**:
  - None; `full_config.rs::write_entries` directly reflects `PrintConfig.cpp:10460` materialization into `GCode.cpp:8370-8379`.
