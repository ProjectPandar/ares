# Duplicate Object Ordinals in Layer Config Ranges XML

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3053-3106`: `_BBS_3MF_Importer::_extract_layer_config_ranges_from_archive` returns `void` and records non-fatal errors via `add_error(...)` (`bbs_3mf.cpp:816`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3075-3079`: When `m_layer_config_ranges.find(obj_idx)` already exists, upstream calls `add_error("Found duplicated layer config range")` and `continue`s before parsing that element's `<range>` children or recording `config_substitutions` (`:3099`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3104-3105`: `obj_idx` is inserted into `m_layer_config_ranges` only when `!config_ranges.empty()`, so an earlier empty `<object id="N"/>` does not shadow a subsequent populated `<object id="N">` block.

## Rust Boundary

- `crates/ares-core/src/project/layer_config_ranges.rs:212-227` (`read_substitutions`) and `:256-282` (`associate`): Skip duplicate positive object ordinals already present in `ordinals` instead of returning `SliceError::InvalidInput`, inserting into `ordinals` only when the parsed range list is non-empty.

## Included

- Retain the first non-empty `<object id="N">` entry and skip subsequent duplicates without failing project load or recording substitutions from ignored duplicates.
- Match sibling metadata importers (`layer_height_profiles.rs`, `brim_ear_points.rs`) and upstream `bbs_3mf.cpp:3075-3105`.

## Deferred

- Malformed XML syntax, non-numeric `min_z`/`max_z` bounds, and duplicate archive member path handling remain unchanged.
