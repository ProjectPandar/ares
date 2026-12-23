# Renamed and library parents of filament and printer presets

## Scope

Resolve the parent of a loaded user filament or printer preset the way the
OrcaSlicer collection loader does: by its current name, by an old name in a
system preset's `renamed_from`, and, for a missing `Generic` filament name, by
the OrcaFilamentLibrary preset. The resolved parent's current name replaces
the authored `inherits` value, so exported `inherits_group` and
`different_settings_to_system` columns carry that canonical name.

## Upstream contract (v2.5.0)

- `Preset.cpp:1907-1932` (`PresetCollection::load_preset_file`) calls
  `find_preset2` for the authored `inherits` value and
  `Preset::normalize_inherits` (`Preset.hpp:361-372`) rewrites `inherits` to
  the resolved parent's name.
- `Preset.cpp:3912-3932` (`find_preset2`): first `find_preset(name, false,
  true)`, then, only when that misses and `name` contains `Generic`, the
  regex replacement
  `^(?:.*?\b(?:\w+_)?)(Generic)\b\s+([^@]+?)\s*(?:@.*)?$` to
  `Generic $2 @System`, searched once more without auto-matching.
- `Preset.cpp:3888-3910` (`find_preset`): the exact name is tried before the
  rename map, so a preset that exists under both the authored name and an old
  name resolves to the exact one. `Preset.cpp:3858-3864` and
  `Preset.cpp:4460-4480` build the rename map from loaded system presets, first
  entry winning.
- A missing parent is dropped by the collection loader
  (`Preset.cpp:1937-1940`); the CLI then fails resolution for that file.

## Ares destination

- `crates/ares-core/src/profiles/catalog/source_records.rs`:
  `LoadedPresetSources::user_parent_position` resolves user parents through the
  catalog for every preset kind. It tries the exact catalog lookup, then the
  vendor `renamed_from` map, then the `Generic` library fallback. The existing
  process behavior is kept.
- The resolved parent record is kept for all kinds, not only process, so
  `different_settings_to_system` can compare a loaded filament or printer
  preset with its parent.

## Deferred

- Collection loader log lines for a missing parent or removed keys
  (`Preset.cpp:1937,1952`).
- Multi-step rename chains where a preset's current name is itself only known
  through another preset's `renamed_from` entry; the loaded collection keeps
  the first current name per old name as upstream does.

## Verification

Native-backed tests compare exit code, stdout, stderr, file list, `result.json`
and complete G-code for a renamed filament parent (typed and without `type`),
a renamed printer parent, the `Generic` library fallback, and an exact name
that collides with another system preset's `renamed_from`.
