# Legacy Scalar String Placeholder C-Style Escaping Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1064-1077,1120` (`legacy_variable_expansion`, `legacy_variable_expansion2`):
  - Expands scalar options (`opt->is_scalar()`) via `opt->serialize()`, and vector options via `vec->vserialize()[idx]`.
- `OrcaSlicer/src/libslic3r/Config.hpp:1172-1174` (`ConfigOptionString::serialize`) and `OrcaSlicer/src/libslic3r/Config.cpp:76-97` (`escape_string_cstyle`):
  - Escapes `\r` -> `\r`, `\n` -> `\n`, `\` -> `\\`, and `"` -> `\"` when serializing a scalar `ConfigOptionString` (such as `[plate_name]`, set at `GCode.cpp:4043`).
- `OrcaSlicer/src/libslic3r/Config.hpp:1212-1223` (`ConfigOptionStrings::vserialize`):
  - Returns raw `this->values` without C-style escaping for vector string elements.
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1183` (`scalar_variable_to_expr`):
  - Reads `ConfigOptionString::value` directly without escaping inside `{...}` expressions.

## Ares Destination Boundary

- `crates/ares-core/src/options/config_export/value/strings.rs` (`escape_scalar_string`, `unescape_scalar_string`):
  - Single shared pair for `Config.cpp:76-97` and `Config.cpp:150-171`, re-exported through `crate::options`.
- `crates/ares-core/src/project_slice/gcode_emit/value.rs` (`Value::as_legacy_scalar_string`):
  - Delegates to `crate::options::escape_scalar_string` when formatting a scalar `Value::String` for legacy `[var]` expansion while leaving `Value::as_legacy_string` raw for vector elements (`ConfigOptionStrings::vserialize`).
- `crates/ares-core/src/project_slice/gcode_emit/template/legacy.rs` (`Variable::expand`, `Variable::scalar`):
  - Distinguish scalar options (`!matches!(value, Value::List(_))`) from vector elements so scalar `[var]` calls `Value::as_legacy_scalar_string` and vector elements call `Value::as_legacy_string`.
- `crates/ares-core/src/project_slice/gcode_emit/value/parse.rs` (`parse_value`):
  - Uses `crate::options::unescape_scalar_string` when loading scalar string tokens from the G-code config block.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/emit.rs` and `wipe_tower/type1/emit.rs`:
  - Insert raw substitution strings for `[change_filament_gcode]`, `[filament_end_gcode]`, `[restore_layer_z_before_toolchange]`, `[deretraction_from_wipe_tower_generator]`, and `[filament_start_gcode]`, matching `GCode.cpp:1625-1631,1941-1951` (`ConfigOptionString` + one `unescape_scalar_string` after template rendering), so legacy expansion escapes once and the post-render unescape decodes once.

## Included and Deferred Behavior

- **Included**: C-style escaping (`\r`, `\n`, `\`, `"`) on legacy scalar `[var]` string placeholders (e.g. `[plate_name]`), preserving raw output for `{var}` expressions and vector `[vec[idx]]` string elements.
- **Deferred**: `model_name` placeholder source alignment (`GCode.cpp:4041`, `Print.cpp:5683-5688`) is tracked separately.
