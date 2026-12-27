# Spiral Mode Normalized `filament_retract_when_changing_layer` G-code Config Block

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10348-10423`
  (`DynamicPrintConfig::normalize_fdm`), specifically `:10376-10384`: when
  `spiral_mode` is enabled, `opt<ConfigOptionBoolsNullable>(
  "filament_retract_when_changing_layer", true)` assigns `false` to every
  existing entry, preserving the vector length from the config (or its
  one-value default when absent).
- `OrcaSlicer/src/OrcaSlicer.cpp:4226`: calls `m_print_config.normalize_fdm()`
  after overrides and preset input, before actions; `:4250-4259` then applies
  the full print config and lays per-variant filament options out with
  `normalize_filament_values_to_variants`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8370-8379` (`GCode::append_full_config`):
  emits the serialized value present in that normalized config, so the line
  carries one `0` per config entry (`0,0,0,0` for four variant entries and
  `0` for one).

## Rust Destination Boundary

- `crates/ares-core/src/options/config_export/writer.rs`
  (`write_config_block`): normalize a clone of the project settings raw map
  with the same `normalize_export_settings` normalization used by the settings
  export (`PrintConfig.cpp:10348-10423`, `PrintConfig.cpp:11402-11457`) so
  materialized keys are present; keep every resolved typed entry for the
  final reduction (normalize before the typed materialization reduces the
  config) and let the raw fallback serve only entries absent from the
  resolved list.
- `crates/ares-core/src/options/config_export/full_config.rs` (`write_entries`):
  no one-value `materialized_spiral_retract` special case is added.

## Included and Deferred Behavior

- **Included**:
  - Spiral-mode projects whose normalized `filament_retract_when_changing_layer`
    vector has four entries, one entry, or was absent before normalization;
    the G-code config block matches Native's exact entry count and values.
- **Deferred**:
  - Unrelated config export keys keep their existing typed serialization path.
- **Compatibility Shells**:
  - None; the G-code config block uses the same normalized raw config as the
    settings export.
