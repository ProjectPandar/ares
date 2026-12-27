# Preset `load_from_json` Array Stop Controls Metadata Visibility

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:939-1058`: `load_from_json` walks the
  JSON object keys in sorted order and breaks out of the loop at the first
  invalid JSON array (`parse_str_arr` returns false at `:1052-1056`).
- Keys that sort after that stop are never processed, so metadata and type
  keys in the tail are absent from the loaded preset. `OrcaSlicer.cpp:2205-2260`
  then reports `from ... unsupported` or `Preset type could not be resolved`
  from the keys actually visited before the stop.
- `Config.cpp:1147-1173`: the post-load composite conversion and thumbnail
  check run only on the keys that were kept.

## Rust Destination Boundary

- `crates/ares-core/src/profiles/load_settings.rs` (`parse_file`): parse the
  preset JSON fields and run the `load_from_json` field pass first, stopping
  at the first invalid array, then derive the preset metadata (`from`, `type`,
  `name`, `inherits`) from what remains instead of the original JSON.
- `crates/ares-core/src/profiles/load_settings/metadata.rs`: accept metadata
  whose later keys were dropped by the stop, preserving Native's error order
  (`from` check, then resolved preset type, then document fields).
- Propagate the sanitizing pass's error instead of dropping it in
  `parse_file`.

## Included and Deferred Behavior

- **Included**:
  - `--load-settings` and `--load-filaments` preset files with a non-string
    item in an array (for example `"filament_z_hop": [1]`) match Native's
    exit code, stderr, and exported settings in machine, process, and filament
    presets.
- **Deferred**:
  - Unrelated malformed JSON scalar cases keep their existing diagnostics.
- **Compatibility Shells**:
  - None.
