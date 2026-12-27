# Preset File Resolution Messages

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.cpp:875-918, 939-1060`: a non-object root (`[]`, `null`) yields no `key_values`, so `OrcaSlicer.cpp:2226-2231` reports `operator():file <path>'s from  unsupported` for direct files.
- `OrcaSlicer.cpp:2226-2245, 2428-2439`: a typed `from: User` file whose JSON `type` names a collection different from the directory that loaded it fails `PresetBundle::resolve_preset_config` with `Preset was not found in the loaded bundle` before the `--load-filaments` type check.

## Rust Destination Boundary
- `crates/ares-core/src/profiles/load_settings/metadata.rs`: non-object roots map to `ParsedPreset::UnsupportedFrom(Some(""))` so direct load emits the upstream unsupported-source line.
- `crates/ares-cli/src/preset_sources.rs`, `export.rs`, and `resolve.rs`: typed User files with nonempty `inherits` and non-filament type report the resolution failure with the upstream `operator(): can not resolve preset ...` stderr line instead of a silent type log.

## Included and Deferred Behavior
- **Included:** Direct root array/null unsupported-source diagnostics and direct filament-route User type-mismatch resolution diagnostics.
- **Deferred:** Direct non-nullable numeric `nil` reporting remains with the separate sanitize-before-resolve slice.
