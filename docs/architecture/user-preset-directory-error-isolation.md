# User Preset Directory Per-File Decode Isolation

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Preset.cpp:1863, 1883-1898, 2076, 2112-2150` (`PresetCollection::resolve_user_preset`, `PresetCollection::load_presets`):
  - Derives `canonical_name` from the JSON filename stem when loading user preset files.
  - When `config.load_from_json(...)` reports an error (for example a non-nullable vector containing `"nil"` or a malformed scalar value), marks `out.discard_file = true` and skips only that file without aborting `load_user_presets` or poisoning unrelated user presets in the same `--datadir`.

## Rust Destination Boundary
- `crates/ares-core/src/profiles/catalog/source_records.rs` (`LoadedPresetSources::add_user_directory`):
  - Skip individual user preset files whose scalar decode or preset option validation (`validate_preset_values`, covering non-nullable `"nil"` vectors and malformed option values) fails instead of returning `Err` from `add_user_directory`.
  - Fall back to `collection_name` (filename stem) when a user preset file omits the JSON `"name"` field instead of aborting the directory scan.

## Included and Deferred Behavior
- **Included:** Isolating invalid option values (non-nullable `"nil"` vectors, invalid scalars) and missing `"name"` fields on unrelated files under `--datadir/user/<folder>/{process,filament,machine}` so valid user presets resolve normally.
- **Deferred:** On-disk quarantine/removal of discarded user files in non-read-only GUI mode (`read_only = false`) is outside CLI read-only loading (`OrcaSlicer.cpp:2097`).
