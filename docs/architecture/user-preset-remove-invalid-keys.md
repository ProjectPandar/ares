# User Preset Remove Invalid Keys

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Preset.cpp:604-620` (`Preset::remove_invalid_keys`): erases every option key from the resolved preset config whose key is absent from the collection default preset config.
- `OrcaSlicer/src/libslic3r/Preset.cpp:1949-1955` (`PresetCollection::resolve_user_preset`): runs `Preset::remove_invalid_keys(preset.config, default_preset.config)` after preset normalization; misplaced keys such as `filament_colour` are removed from user filament presets and their children instead of overriding the resolved config.

## Rust Destination Boundary
- `crates/ares-core/src/profiles/catalog/source_records.rs` (`resolved_fields`): after resolving user preset layers, normalization and variant extension, drop option keys that are defined in the option registry but absent from `project_refresh::default_preset_fields_ref(kind)`. Metadata keys outside the option registry remain intact for preset admission and compatibility checks.

## Included and Deferred Behavior
- **Included:** Removing misplaced option keys from user-scope presets loaded under `--datadir/user/<folder>/{machine,process,filament}`, including multi-level user inheritance and `--export-settings` output.
- **Deferred:** Error diagnostics for discarded preset files remain owned by the per-file decode isolation boundary.
