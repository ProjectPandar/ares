# nlohmann JSON stream parser compatibility

## Upstream boundary

The CLI reads its JSON inputs with nlohmann::json 3.10.4 (`deps_src/nlohmann/json.hpp`,
`detail::lexer`, `detail::parser`, `detail::parser::parse_event_t` is unused here):

- `--load-custom-gcodes`: `OrcaSlicer.cpp:2062-2079` uses `boost::nowide::ifstream >> jj`,
  then `CustomGCode::Item::from_json` / `Info::from_json` (`CustomGCode.cpp:14-48`) with
  `at()` and `get_to()`.
- `--load-settings` / `--load-filaments`: `OrcaSlicer.cpp:2217-2229` calls
  `ConfigBase::load_from_json`, which at `Config.cpp:875-927` uses `ifstream >> j`.
- `--load-assemble-list`: `Format/AssembleList.cpp:44-56` uses `ifstream >> root_json`
  and the same `at()` / `get_to()` conversions.
- Embedded project settings parse diagnostics in `project/load/settings.rs` mirror the
  same `parse_error.101` format.
- Vendor/model preset JSON validation uses the same diagnostics for malformed files.

All of these upstream readers use the stream operator, not `json::parse`: the lexer
skips a UTF-8 BOM, parses one complete value, and ignores trailing bytes after that
value. A `parse_error.101` carries the lexer line/column and message; `at()` throws
`out_of_range.403` for a missing key and `type_error.304` for a non-object; `get_to`
throws `type_error.302` with nlohmann's `type_name()` (`number`, `string`, ...).
`operator[]` on non-const values inserts null for a missing key and converts null to
object/array (`type_error.305` for other types).

## Ares boundary

New shared `ares-core::nlohmann_json` module:

- `nlohmann_json/mod.rs`: `Value` (`Null`, `Bool`, `UInt`, `Int`, `Float`, `String`,
  `Array`, `Object(BTreeMap)`), stream and strict entry points, and conversions/errors
  (`at_key`, `at_index`, `get_string`, `get_bool`, `get_f64`, `get_f32`, `get_i32`,
  `get_array`, `get_object`, numeric/unsigned casts matching C++ `static_cast`).
- `nlohmann_json/lexer.rs`, `token.rs`, `messages.rs`: token scanning, BOM/whitespace,
  strings/escapes/UTF-8, numbers (unsigned -> signed -> float fallback), literals,
  exact `parse_error.101` token text and `<U+XXXX>` control escaping.
- `nlohmann_json/parser.rs`: recursive value/object/array parse with nlohmann's
  context ("while parsing object key", "unexpected ...; expected ..."), strict EOF
  check, number-overflow `out_of_range.406`, and line/column positions.

Call sites replaced:

- `project/plate_custom_gcodes/json.rs` uses the shared parser and `at_key`/`get_to`
  conversions, preserving upstream field order (`type`, `print_z`, `color`,
  `extruder`, optional `extra`/`mode`).
- `project/domain/assembly/list/parse.rs` keeps its existing assembly diagnostics
  wrapping while using shared parsing/conversion errors.
- `preset_sources/export.rs` and `preset_sources/vendor.rs` use the shared parser for
  malformed settings/vendor JSON.
- `project/load/settings.rs` formats embedded parse errors from the shared lexer.

## Included and deferred

Included: stream parsing (BOM, one value, trailing ignored), strict parsing API,
strings/UTF-8/escapes, numbers, booleans/null, arrays/objects, exact error ids and
messages used by the call sites, conversions used by those call sites.

Deferred: `dump()` serialization (uses existing writers), SAX callbacks, comments,
discarded values, binary formats, and `JSON_DIAGNOSTICS` parent paths (off upstream).

## Verification

`crates/ares-cli/tests/orca_parity/cli_assemble/json_stream.rs` compares custom-gcode,
assemble-list, and settings parser outcomes (exit code, stderr, result and output
archives) with both Native lanes. Existing `cli_load_custom_gcodes` and
`cli_assemble/list_diagnostics` tests remain the regression baseline.
