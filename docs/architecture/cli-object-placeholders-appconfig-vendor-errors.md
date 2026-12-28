# CLI Object Placeholders, Deep AppConfig, Vendor Errors, and Nullable Retract Enum Parity

Source-cited Rust rewrite slice of OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) covering four remaining CLI/configuration parity gaps on top of `12c6d9c711`.

## 1. Object Placeholders in G-code Templates

- **Upstream boundary**: `OrcaSlicer/src/libslic3r/GCode.cpp:3588` (`GCode::do_export` calling `print.update_object_placeholders(m_placeholder_parser_integration.parser.config_writable(), ".gcode")`) and `OrcaSlicer/src/libslic3r/PrintBase.cpp:37-76` (`PrintBase::update_object_placeholders`).
- **Rust destination**: `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs` and `crates/ares-core/src/project_slice/gcode_emit/filename.rs`.
- **Included**: Populate `num_objects`, `num_instances`, `scale`, `first_object_name`, `input_filename`, and `input_filename_base` in the shared base placeholder config via one helper matching `PrintBase::update_object_placeholders` (iterating printable instances per object, using the last printable instance's scaling factors formatted with precision 17, and only overwriting `input_filename`/`input_filename_base` when the resolved object name is non-empty), reused by `filename.rs`.
- **Deferred**: `PlaceholderParser::update_user_name` (`user_name` placeholder).

## 2. Deeply Nested `OrcaSlicer.conf` Parsing

- **Upstream boundary**: `OrcaSlicer/src/libslic3r/AppConfig.cpp:805-995` (`AppConfig::load`, using `nlohmann::json` without a 128-level recursion cap) and `OrcaSlicer/src/OrcaSlicer.cpp:2088-2097`.
- **Rust destination**: `crates/ares-cli/src/preset_sources/app_config.rs` (plus a small iterative JSON scanner/skipper submodule if needed to keep every file `<= 400` LOC).
- **Included**: Accept arbitrary valid JSON nesting depth (beyond `serde_json`'s default 128 limit) for unused or deep subtrees while preserving full JSON syntax validation and section-walk validation (`models`, `filaments`, `presets`, `calis`, `orca_presets`, `local_machines`, and `app.preset_folder` / `filament_*` arrays), without stack-recursive drop or parse overflow.
- **Deferred**: Windows-only `#ifdef WIN32` `.bak` MD5 checksum recovery (`AppConfig.cpp:824-863`).

## 3. Vendor Manifest & Subfile Error Texts

- **Upstream boundary**: `OrcaSlicer/src/libslic3r/PresetBundle.cpp:618-688` (`resolve_preset_config`, `load_source_vendor`), `PresetBundle.cpp:8197-8490` (`PresetBundle::parse_vendor_json`), and `OrcaSlicer/src/OrcaSlicer.cpp:2088-2106`.
- **Rust destination**: `crates/ares-core/src/profiles/catalog/document.rs`, `crates/ares-core/src/profiles/catalog/source_records.rs`, `crates/ares-cli/src/preset_sources/vendor.rs`, and `crates/ares-cli/src/preset_sources.rs` (split if needed to stay `<= 400` LOC).
- **Included**:
  - Direct-escaping nlohmann exceptions on vendor root JSON: non-object root (`[json.exception.invalid_iterator.207] cannot use key() for non-object iterators`) and non-string `version`/`name`/`url` (`[json.exception.type_error.302] type must be string, but is <type>`) propagate directly to `operator(): can not resolve preset <p>: <err>` without `Failed to load presets...` or `Suggest cleaning...`.
  - Non-array `*_list` and invalid list entries increment `m_errors` and surface `Failed to load presets for inheritance resolution: Preset loading reported <N> error(s)` without `Suggest cleaning...`.
  - Broken/missing `machine_model_list` subfiles report `Failed loading configuration file <subfile>: [json.exception.parse_error.101] ...\nSuggest cleaning...`.
  - Broken JSON, empty `"inherits": ""`, or invalid option values inside vendor `machine_list`/`process_list`/`filament_list` subfiles report `rc=251` with `Failed loading configuration file <subfile>\nSuggest cleaning...` (no raw parse tail).
  - `from: "system"` presets propagate `add_vendor` failures (such as invalid vendor `version`) instead of falling through to `Source file is not an instantiated preset in its vendor manifest`.
- **Deferred**: Byte-for-byte nlohmann syntax-error prose after `[json.exception.parse_error.101]` (tests continue normalizing that tail as in `cli_vendor_manifest_errors.rs:86-96`) and `.opc` cache generation.

## 4. Nullable Retract Enum Presets & Warnings (`filament_retract_lift_enforce`, `filament_z_hop_types`)

- **Upstream boundary**: `OrcaSlicer/src/libslic3r/Config.hpp:2270-2290` (`ConfigOptionEnumsGenericTempl::deserialize`), `OrcaSlicer/src/libslic3r/PrintConfig.cpp:8783-8812`, `OrcaSlicer/src/libslic3r/Config.cpp:686-705`, and `OrcaSlicer/src/OrcaSlicer.cpp:1380,1737,2233`.
- **Rust destination**: `crates/ares-core/src/options/filament_options/retract_overrides.rs`, `crates/ares-core/src/options/option_group.rs`, `crates/ares-core/src/profiles/catalog/source_records.rs`, `crates/ares-cli/src/cli_info.rs`, and `crates/ares-cli/src/preset_sources.rs`.
- **Included**:
  - Allow empty nullable retract override vectors (`[]`, `[""]`) during filament profile normalization rather than rejecting with `<key> must not be empty`.
  - Sanitize user preset JSON loaded into `LoadedPresetSources` with the same forward-compatibility substitution pass as direct preset loading (preserving ARD-0128 empty-numeric refusals), so inheriting user presets with invalid enum tokens substitute and succeed (`rc=0`).
  - Emit embedded project substitution warnings to stderr on `--info`.
  - Emit `operator():file <path>'s from  unsupported` on stderr when a preset array contains a non-string JSON element (`[1]`, `[null]`) that prevents `load_from_json` from setting `from`.
- **Deferred**: Non-CLI GUI preset editor diagnostics and foreign-3MF routes owned by other tasks.
