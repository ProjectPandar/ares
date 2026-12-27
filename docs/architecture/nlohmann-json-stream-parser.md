# nlohmann JSON stream parser compatibility

## Upstream boundary

The CLI and project loaders read JSON with nlohmann::json 3.10.4 (`deps_src/nlohmann/json.hpp`,
`detail::lexer`, `detail::parser`):

- `--load-custom-gcodes`: `OrcaSlicer.cpp:2062-2079` uses `boost::nowide::ifstream >> jj`,
  then `CustomGCode::Item::from_json` / `Info::from_json` (`CustomGCode.cpp:14-48`).
- `--load-settings` / `--load-filaments`: `OrcaSlicer.cpp:2217-2229` calls
  `ConfigBase::load_from_json`, which at `Config.cpp:875-927` uses `ifstream >> j`.
- `--load-assemble-list`: `Format/AssembleList.cpp:44-56` uses `ifstream >> root_json`.
- 3MF members: `Metadata/project_settings.config`, embedded
  `Metadata/{process,filament,machine}_settings_*.config`,
  `Metadata/filament_sequence.json`, and `Metadata/plate_*.json` are read through
  nlohmann's stream operator/parser (`bbs_3mf.cpp:2806-2810`, `:3500-3555`, and the
  plate JSON reader); trailing bytes after the first value, a UTF-8 BOM, NUL tail
  bytes, and trailing text/second values are accepted exactly as upstream.
- Vendor/model preset JSON validation uses the same diagnostics for malformed files.

All of these upstream readers use the stream operator, not `json::parse`: the lexer
skips a UTF-8 BOM, parses one complete value, and ignores trailing bytes after that
value. A `parse_error.101` carries the lexer line/column and message; `at()` throws
`out_of_range.403` for a missing key and `type_error.304` for a non-object; `get_to`
throws `type_error.302` with nlohmann's `type_name()` (`number`, `string`, ...).
Objects keep the last duplicate key, as nlohmann's default `std::map` assignment does.

## Ares boundary

`ares-core::nlohmann_json`:

- `nlohmann_json/mod.rs`: `Value` (`Null`, `Bool`, `UInt`, `Int`, `Float`, `String`,
  `Array`, `Object(BTreeMap)`), stream entry point, formatting, and conversions/errors
  used by callers (`at_key`, `get_string`, `get_f32`, `get_i32`, `get_array`).
  `Value` has an iterative `Drop` so deeply nested accepted values (100,000 arrays)
  are destroyed without consuming the thread stack.
- `nlohmann_json/lexer.rs`, `token.rs`, `messages.rs`: token scanning, BOM/whitespace,
  strings/escapes/UTF-8, numbers (unsigned -> signed -> float fallback), literals,
  exact `parse_error.101` token text and `<U+XXXX>` control escaping.
- `nlohmann_json/parser.rs`: an explicit frame stack (`Array`/`Object` states) ports
  nlohmann's `sax_parse_internal` state machine. It keeps nlohmann's context
  ("while parsing object key", "while parsing object separator", etc.), strict EOF
  check, `out_of_range.406` number overflow, and line/column positions. Nesting depth
  is bounded only by the input size, matching the original; open 100,000/3,000,000
  bracket inputs produce nlohmann's `parse_error.101`, while closed deeply nested
  unknown keys load successfully.

3MF JSON members use `parse_stream` before typed conversion:

- `project/raw_settings/deserialize.rs::ProjectSettingsRaw::from_embedded` converts the
  shared `Value` into the raw config tree, preserving nlohmann's duplicate-key and
  stream acceptance rules for `Metadata/project_settings.config` and embedded preset
  `.config` files. `project/load/archive/cli_config.rs` uses the same stream reader.
- `project/filament_sequence.rs::FilamentSequences::read` reads the shared `Value`
  directly; malformed or type-invalid entries still have the non-fatal `bbs_3mf.cpp`
  behavior.
- `project/xml.rs::deserialize_json` and `Metadata/plate_*.json` validation parse with
  the shared stream reader before deserializing into `PlateJson`.
- Call sites replaced earlier (`plate_custom_gcodes/json.rs`,
  `assembly/list/parse.rs`, `preset_sources/export.rs`,
  `preset_sources/vendor.rs`) stay on the shared reader.

## Included and deferred

Included: stream parsing (BOM, one value, trailing ignored), strings/UTF-8/escapes,
numbers, booleans/null, arrays/objects, exact error ids/messages used by the call
sites, deep-nesting safety, conversions used by those call sites.

Deferred: `dump()` serialization (uses existing writers), SAX callbacks, comments,
discarded values, binary formats, and `JSON_DIAGNOSTICS` parent paths (off upstream).

## Verification

The review witness set (`trail`, `trail2`, `bom`, `nul`, `deep200`, `deep100k`,
`open100k`, `open3m`, `big`, `bignum`, `surr`, `dup`, `ctrl`, `badutf`, `cut`) must
match Native exit status and G-code; existing CLI JSON and custom-gcode tests remain
the regression baseline.
