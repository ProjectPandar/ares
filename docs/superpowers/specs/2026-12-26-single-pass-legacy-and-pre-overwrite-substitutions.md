# Single-Pass `handle_legacy` and Pre-Overwrite `ConfigSubstitution` Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:9828-9834, 9923-9928` (`PrintConfigDef::handle_legacy`):
  - Uses a single `if / else if` chain per `(opt_key, value)` entry inside `ConfigBase::set_deserialize_nothrow` (`Config.cpp:600-616`).
  - `"timelapse_no_toolhead"` renames to `"timelapse_type"` without executing the `"timelapse_type" && value == "2"` branch on the same load.
  - `"ironing_direction"` renames to `"ironing_angle"` without executing the `"ironing_angle" && starts_with(value, "-")` branch on the same load.
  - Subsequent config merges, composition, override application, and validation operate on already-bound `ConfigOption` values and never rerun `handle_legacy` on previously loaded entries.
- `OrcaSlicer/src/libslic3r/Config.cpp:600-713, 985-1059` (`ConfigBase::set_deserialize`, `set_deserialize_raw`, `DynamicPrintConfig::load_from_json`):
  - Iterates JSON entries in sorted key order and calls `set_deserialize` immediately on each entry.
  - When a legacy key (e.g. `"counterbole_hole_bridging": "bridges"` or `"timelapse_no_toolhead": "2"`) precedes its modern target key (`"counterbore_hole_bridging": "none"` or `"timelapse_type": "0"`) in JSON key order, `set_deserialize_raw` records the forward-compatibility `ConfigSubstitution` on the legacy entry before the later modern key overwrites the option value.

## Rust Destination Boundary

- `crates/ares-core/src/options/json_deserialize/substitutions.rs`: expose a per-entry substitution helper used during the single load loop.
- `crates/ares-core/src/project/raw_settings/legacy.rs` & `crates/ares-core/src/project/load/settings.rs`:
  - Record per-entry `ConfigSubstitution` values inside `handle_legacy_load` before later keys overwrite the target key in the normalized map.
  - Restrict `handle_legacy_after_overrides` / `handle_legacy_after_merge` to keys supplied by `overrides` (skipping already-normalized project entries).
- `crates/ares-core/src/options/legacy.rs`: stop rerunning `normalize_legacy_options` inside `SliceOptions::deserialize_loaded` on already-normalized `ProjectSettingsRaw`.
- `crates/ares-core/src/profiles/load_settings/sanitize.rs`, `crates/ares-core/src/profiles/load_settings.rs`, `crates/ares-core/src/profiles/catalog/{compose.rs, document/child.rs, source_records/resolved.rs}`, `crates/ares-cli/src/{preset_sources/export.rs, load_settings.rs}`:
  - Record per-entry `ConfigSubstitution` values inside `sanitize_preset_document` before later keys overwrite the target key.
  - Keep preset loading single-pass across `sanitize_preset_document`, `parse_file`, `binding_document`, and `Catalog::compose` (no second-pass `handle_legacy` on already-normalized preset documents or merged raw maps).

## Included and Deferred Behavior

- **Included**:
  - Single-pass `handle_legacy` for embedded `project_settings.config`, CLI overrides, and `--load-settings` / `--load-filaments` preset JSON documents.
  - Pre-overwrite `ConfigSubstitution` capture when a legacy key precedes its modern target key in `project_settings.config` or preset JSON.
- **Deferred**:
  - Non-region `DynamicPrintConfig` option retention in `Metadata/layer_config_ranges.xml` and `model_settings.config` / `layer_config_ranges.xml` CLI parse failure parity (handled in separate follow-up slices).
- **Compatibility Shells**:
  - `ProjectSettingsRaw` remains an intermediate wire map carrying post-`handle_legacy` tokens until full typed `DynamicPrintConfig` storage replaces raw map merges; single-pass boundaries on load/override/preset layers preserve exact upstream semantics without modifying `project/load/archive.rs`.
