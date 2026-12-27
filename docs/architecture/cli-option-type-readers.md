# CLI Option Type Readers

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.hpp:1040-1050` (`ConfigOptionInt::deserialize`): signed decimal prefix extraction; missing/overflowing digits fail.
- `OrcaSlicer/src/libslic3r/Config.cpp:1755-1782, 1900-1906` and `Config.hpp:1927-1948` (`normalize_cli_bool_value`, `ConfigOptionBool::deserialize`): bare/empty means on; comma items trim and case-insensitively map true/false words; leading empty items disappear; the first remaining item must be `1`/`0`.
- `OrcaSlicer/src/libslic3r/Config.cpp:1784-1925` (`DynamicConfig::read_cli`): repeated scalar options keep the last value; vector options append; scalar bool off behaves as not supplied for action/transform ordering.
- `OrcaSlicer/src/libslic3r/Config.hpp:1381-1392` (`ConfigOptionFloat::deserialize`): leading finite numeric prefix.

## Rust Destination Boundary
- `crates/ares-cli/src/args/cli_int_lists.rs`: shared `parse_cli_int`, `parse_cli_bool`, `parse_cli_float`, and integer-vector readers.
- `crates/ares-cli/src/args.rs`, `args/slice_args.rs`, `args/saved_transform.rs`, `args/project_actions.rs`, `args/print_options/operands.rs`, `diagnostics.rs`, `direct_stl/orient.rs`, and `direct_stl/arrange.rs`: every option of each official type uses the shared reader; old boolean/int/float readers are removed.
- `crates/ares-cli/src/args/action_order.rs` and `args/saved_transform.rs`: false boolean flags are ignored for action/transform presence and ordering.

## Included and Deferred Behavior
- **Included:** Scalar int prefix parsing for all single-int options; official boolean parsing for every plain flag and optional boolean option, including attached `=value`, empty values, comma normalization, and off semantics in action/transform order.
- **Deferred:** Leading/middle empty integer-vector items remain typed ARD-0128 refusals.
