# Preset JSON Array Legacy Migration and Vector Decoding

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:886-928` (`parse_str_arr`) and `:1008-1058`
  (`ConfigBase::load_from_json` array branch): an array entry first runs
  `handle_legacy(opt_key, value_str)` with an empty value, selects the separator
  from the resolved option type (`;` with C-style quoting for `coStrings`, `#`
  for `coPointsGroups`, `,` otherwise), joins the elements into `value_str`,
  and passes the joined wire to `set_deserialize`.
- `OrcaSlicer/src/libslic3r/Config.cpp:600-616` (`set_deserialize_nothrow`):
  `set_deserialize` runs `handle_legacy(opt_key, value)` again on that joined
  wire before `set_deserialize_raw` decodes the option value.
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:9748-10035` (`PrintConfigDef::handle_legacy`):
  the second pass renames and value-rewrites legacy keys. Feature-filament
  selectors (`:9771-9798`, including `wall_filament`) rename to their `*_id`
  target and only rewrite the legacy value `"1"` to `"0"` during the pass that
  still sees the legacy key. Vector options such as `printable_area`
  (`coPoints`) and `retraction_speed` (`coFloats`) decode the joined comma wire
  into individual vector elements.

## Rust Destination Boundary

- `crates/ares-core/src/project/raw_settings/legacy.rs`
  (`normalize_legacy_array`): run the shared `handle_legacy_scalar` migration on
  both the empty-wire key pass and the joined-wire second pass, and decode
  every non-enum vector kind from the joined wire instead of keeping the
  original single-element `RawConfigValue::List` when the wire text is
  unchanged.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs`
  (`sanitize_preset_fields`): route array preset values through that shared
  migration so typed preset fragments and raw preset settings both carry the
  rewritten legacy target and decoded vector elements.

## Included and Deferred Behavior

- **Included**:
  - `--load-settings`, `--load-filaments`, and saved 3MF `project_settings.config`
    array values using legacy feature-filament keys, joined `coPoints` /
    `coFloats` strings, or other array-backed legacy migrations; exported
    settings and G-code config lines match Native.
- **Deferred**:
  - Scalar preset legacy values outside the array branch keep their existing
    path.
- **Compatibility Shells**:
  - None; both 3MF raw loading and CLI preset loading share the single
    `Config.cpp:1008-1058` array-wire boundary.
