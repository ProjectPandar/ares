# Nested JSON arrays use Native's joined wire and substitution path

## Boundary and authority

`ConfigBase::load_from_json` (`Config.cpp:886-928`, `:1004-1058`) decodes JSON
arrays with `parse_str_arr`. Every array level joins string elements with
`semicolon` for `coStrings`, comma otherwise, and joins nested arrays with
`#`; empty arrays produce no characters and still return success. The joined
wire is handed to `set_deserialize` (`Config.cpp:577-712`):

- `coBool` and enum kinds retry a failed deserialize as a substitution: a
  boolean becomes `enum_looks_like_true_value(value)` (`0` for empty text) and
  an enum takes its default; a `ConfigSubstitution` is recorded and the load
  continues.
- Other scalar kinds fail their deserializer, `set_deserialize` throws; the
  option created at `Config.cpp:664` keeps its definition default and the load
  stops (`sparse_infill_density: [[]]` becomes its 20% default and later keys
  stay absent).
- `ConfigOptionStrings::deserialize` (`Config.hpp:1225-1230`) clears its
  vector, fills the entries decoded before the first invalid separator
  (`Config.cpp:173-248`), then returns false and the load stops. Before that
  call `Config.cpp:1010` already ran `handle_legacy` and `set_deserialize`
  runs it again on the full wire (`:606`). For `different_settings_to_system`
  the legacy normalizer (`PrintConfig.cpp:9844-9854`) removes unknown quoted
  names from the joined wire; on `[["1","2"],["3"]]` the quoted `"2"` is not
  adjacent to `#` so it survives, leaving the partial values `["", "2"]`.
- In preset files a malformed nested string wire such as
  `compatible_printers: [["1","2"],["3"]]` makes `set_deserialize` throw in
  the same catch path, so the CLI returns the silent preset config error.

## Ares boundary and rule

`substitutions.rs::load_embedded_values` passes every nested array through
`nested.rs::nested_array_outcome`. When the joined wire cannot be decoded:

- `Strings` applies `handle_legacy_scalar` to the full wire, takes Native's
  partial unescape prefix, records the load interruption, and the deferred
  `handle_legacy_load` leaves that already-normalized interrupted column alone.
- Every other kind keeps the joined wire as `Text`, so the ordinary scalar and
  vector checks run: numeric/vector failures take their definition default and
  stop, while boolean/enum/value substitution records the substitution and
  continues. An invalid scalar string still flows through the normal wire
  substitution pass.

`profiles/load_settings/sanitize.rs` rejects a `coStrings` array whose joined
wire cannot be decoded instead of storing the raw wire; `parse_file` maps the
sanitize failure to a silent CLI_CONFIG_FILE_ERROR.

## Failure model

Deleting nested values that fail their decoders, leaving empty inner arrays
unhandled, skipping the substitution record for an empty/nested boolean or
enum wire, taking the partial string prefix before legacy normalization,
renormalizing an interrupted column into empty entries, or returning a Rust
error instead of the preset config error all diverge.
