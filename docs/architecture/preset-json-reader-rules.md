# Preset JSON Reader Rules

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.cpp:875-918`: `ConfigBase::load_from_json` reads one JSON value from the stream (`ifs >> j`), so a UTF-8 BOM is accepted and trailing text after the closing value is ignored; a non-object root yields no keys/`from`.
- `OrcaSlicer/src/libslic3r/Config.cpp:920-1070`: iterates keys in sorted order; only JSON strings and string/nested-string arrays are applied to options. Numbers, booleans, objects, and `null` are logged as invalid JSON types and skipped. An array with a non-string or mixed element logs an invalid-array error and `break`s the loop, leaving later keys unread.
- `OrcaSlicer/src/libslic3r/Preset.cpp:1863, 1883-1898, 2032-2150`: user-directory files use the same reader; malformed files are skipped individually.

## Rust Destination Boundary
- `crates/ares-core/src/profiles/load_settings/sanitize.rs` (`sanitize_preset_document`): single preset JSON reader/normalizer for direct CLI files and user-directory files; strips BOM, parses first JSON value, skips non-string/non-array values, breaks on invalid arrays in sorted key order, and exposes a non-object-root outcome.
- `crates/ares-core/src/profiles/catalog/source_records.rs` (`add_user_directory`): consumes the shared reader output for `--datadir/user` files.
- `crates/ares-core/src/profiles/load_settings/metadata.rs` and `crates/ares-cli/src/preset_sources/export.rs`: consume the same first-value/BOM/trailing rules for direct metadata and pre-checks.

## Included and Deferred Behavior
- **Included:** BOM, trailing text, skipped non-string/scalar JSON option values, and sorted-order break on mixed/non-string arrays on both direct and user-directory routes.
- **Deferred:** Non-nullable numeric `nil` direct-load reporting remains with the separate sanitize-before-resolve slice.
