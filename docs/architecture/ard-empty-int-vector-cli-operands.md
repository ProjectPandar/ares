# ARD: Empty integer-vector CLI operands

## Upstream boundary

`src/libslic3r/Config.hpp:1116-1137` implements `ConfigOptionIntsTempl::deserialize`.
Unless `append` is true it clears `values` (`:1118-1119`), then loops over
`std::getline(is, item_str, ',')` (`:1122`). An empty operand produces no loop iterations,
so a first occurrence leaves an empty vector and an append occurrence contributes no
elements, while `deserialize` still returns true (`:1136`). The same template backs
`coInts` and nullable `coInts` (`:1063-1083`); the `nil` sentinel is added only for the
literal `nil` item (`:1124-1128`).

`src/libslic3r/Config.cpp:1849-1855` consumes the next argv token for non-bool options
when no attached value was supplied, including an empty token. In
`DynamicConfig::read_cli`, vector options clear stored defaults on first use
(`:1873-1876`) and pass every operand to `deserialize(vector_value, true)`
(`:1882-1899`), except empty bool operands which append a bool (`:1879-1880`). An empty
operand for any `coInts` or nullable `coInts` option is therefore valid: alone it yields
an explicit empty vector with stored defaults removed; combined with non-empty operands
it contributes no entries while preserving the other operands.

Footer serialization omits an empty vector option line and emits only contributed
elements for mixed operands.

## Ares boundary

`crates/ares-cli/src/args/print_options/operands.rs::parse_int_operand` parses integer
operands through `parse_nullable_vector_operand`, which splits with
`split_terminator(',')` and rejects an empty item list with `expected a comma-separated
list with at least one element`. `crates/ares-cli/src/args/print_options.rs::resolve`
also rejects any override whose collected operand list is empty with `float-or-percent
vector override must contain at least one element`. Both rejections happen in clap
before project loading, exiting with status 2.

The core override and project-settings paths already carry list-valued integer overrides:
`ConfigOverrides::from_cli_json` accepts an empty array as a zero-token integer sequence,
validates it through the existing integer-vector deserializer, stores an empty raw list,
and replaces stored defaults. The missing behavior is CLI intake and the empty-collection
check.

Measured on both Native execution modes against the same saved project:
`--other-layers-print-sequence "" --other-layers-print-sequence-nums 1` exits 0 with
`Success.` and omits the `other_layers_print_sequence` footer line;
`--first-layer-print-sequence ""` and nullable `--nozzle-flush-dataset ""` likewise exit
0 with `Success.` and omit their option lines. Both
`--other-layers-print-sequence "" --other-layers-print-sequence 2,5` and the reversed
order exit 0 with `other_layers_print_sequence = 2,5` in the footer. Ares exits 2 for
each of these invocations.

## Decision

1. `parse_int_operand` accepts the exact empty operand as contributing zero elements and
   returns an empty normalized operand. Non-empty operands keep the existing strict
   comma-separated signed 32-bit integer parsing, including the existing rejection of
   whitespace-only, empty-element, out-of-range, and `nil` tokens. Scalar integer
   options and other vector kinds are unchanged.
2. `resolve` permits an empty collected value only when the option kind is `Ints` or
   `IntsNullable`. That empty value reaches `ConfigOverrides::from_cli_json` as an empty
   JSON array and becomes a typed empty vector override, removing stored defaults and
   omitting the footer line. Other kinds retain the non-empty requirement.
3. Repeated operands keep the upstream append semantics: the first occurrence replaces
   stored defaults and each operand contributes its comma-separated integer values.
   Empty operands contribute none, so mixed empty and non-empty occurrences serialize
   the same vector as the non-empty operands alone. All `coInts` and nullable `coInts`
   CLI options share this intake because they share `parse_int_operand`.
