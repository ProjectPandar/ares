# CLI `coString`, `coStrings`, and `coPointsGroups` Single-Decode Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Config.cpp:1873-1918` (`DynamicConfig::read_cli`):
  - Decodes CLI `coStrings` options once via `unescape_strings_cstyle` (`Config.hpp:1322-1450`), stores scalar `coString` operands raw (`:1907-1909`), and stores `coPointsGroups` as `#`-delimited point groups (`Config.hpp:1725-1773`).
  - Downstream `FullPrintConfig::validate(true)` (`OrcaSlicer.cpp:8244-8248`) inspects the already-decoded `ConfigOption` values directly without re-parsing wire delimiters or C-style escape sequences.

## Rust Destination Boundary

- `crates/ares-core/src/options/model_config_deserialize.rs`:
  - Add `validate_decoded_model_config_value(key, decoded)` to validate already-decoded `WireValue` entries directly against `ProjectSettingsBuilder::validate_known_value` and registry-only lexical checks (joining `PointsGroups` with `#` and skipping redundant wire re-decoding on `String`/`Strings`).
- `crates/ares-core/src/options/overrides.rs:238-256` (`validate_entry`):
  - Call `validate_decoded_model_config_value(key, &decoded)` instead of joining `WireValue::Sequence` with `","` and passing the unescaped string through `validate_model_config_value` (which ran `wire::decode` a second time and rejected valid escaped quotes/backslashes/semicolons such as `--filament-start-gcode '"M104 S200 ; \"hi\" \\path"'`, `--filament-start-gcode '"\"hello\" world"'`, and `--post-process '"/usr/bin/a; \"b\" c"'`).
- `crates/ares-core/src/options/validation.rs:44-82` (`cli_slice_options` & `raw_serialized`):
  - Construct `serde_json::Value::String` directly for `OptionValueKind::String` and `serde_json::Value::Array` directly for `OptionValueKind::Strings` (both single-element `RawConfigValue::Text` and multi-element `RawConfigValue::List`), and join `OptionValueKind::PointsGroups` with `#`, eliminating the lossy `raw_serialized` `,`-join followed by `decode_config_value_by_key` `;`-split/unescape round-trip (preserving elements containing `;`, such as `"0..25;10x10,20x10,20x20,10x20"` in `extruder_bed_exclude_volumes`).

## Included and Deferred Behavior

- **Included**:
  - Single-pass validation of decoded CLI overrides for `coStrings` containing `;`, `"`, and `\` (both `ProjectSettings`-owned keys such as `filament_start_gcode` and registry-only keys such as `post_process`).
  - Lossless construction of `SliceOptions` inside `cli_slice_options` for `String`, `Strings` (single and multi-element), and `PointsGroups`.
- **Deferred**:
  - `validate_model_config_value` remains unchanged for XML/document string callers (`model_config_deserialize.rs:107`) that pass raw serialized wire tokens.
- **Compatibility Shells**:
  - None; `validate_decoded_model_config_value` and `cli_slice_options` operate directly on decoded option tokens matching `DynamicConfig::read_cli` and `FullPrintConfig::validate`.
