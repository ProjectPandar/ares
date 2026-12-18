# Top-Level Option Value Errors

## Native contract

`Config.cpp:1837-1856` parses every command-line option through `read_cli`.
An option that expects a value consumes the next argv token verbatim, even
when that token starts with `-`. Only a missing token at the end of argv
produces `Need values for option --X`; the token that follows is passed to the
option deserializer, so `--slice --foo` reports `Invalid value for option --slice`.

Vector, boolean, enum and scalar deserialization failures are all reported
through the same two diagnostics:

- missing value: `Need values for option --X`
- rejected value: `Invalid value for option --X`

`Config.cpp:1864-1896` covers numeric, float-or-percent, point and enum
vectors; `1900-1905` covers booleans; `1909-1916` covers scalar values.
`OrcaSlicer.cpp:8206-8211` writes the diagnostic to stderr, followed by a blank
line, then prints the full command help to stdout. `OrcaSlicer.cpp:1329-1332`
and `Utils.hpp:44` turn the setup failure into `setup params error` on stderr
and exit status `-2` (254 in an unsigned process status). Parser failures
happen before presets or models are opened, so no output artifacts or `.log`
files are created.

## Current Ares boundary

The top-level direct route is built from clap metadata in
`crates/ares-cli/src/args/print_options.rs` and parsed in
`crates/ares-cli/src/args.rs`. Unknown top-level options already use the
Native stderr/help/exit-254 shape. Other parser failures still go through
clap's default exit 2 diagnostic, and most value-taking built-in options do
not set `allow_hyphen_values`, so a hyphen-prefixed value is treated as a new
option instead of being consumed and validated.

Malformed quoted strings are accepted by clap and deferred to
`ConfigOverrides::validate_cli_config`; that path currently prints the generic
`Params in command line error` block and exits 254 with empty stdout.

The existing rejection helpers in `direct_stl_print_strings.rs` and
`direct_stl_print_vectors.rs` encode the old Ares-only diagnostics.

## Required behavior

- Top-level direct clap `InvalidValue` and `ValueValidation` failures map to
  `Need values for option --X` or `Invalid value for option --X`, followed by a
  blank line and `setup params error` on stderr, full help on stdout, and exit
  status 254.
- Non-boolean built-in value options consume a following hyphen-prefixed token
  as their value, matching `read_cli` and the option metadata already used by
  print options.
- Deferred CLI string decode failures report the first offending option with
  the same `Invalid value for option --X` shape.
- Subcommand parsing keeps its existing clap diagnostics.
- The string and vector rejection helpers compare the Native parser-error
  behavior instead of asserting old Ares-only exit codes and messages.
- Native-accepted numeric prefixes for scalar float-or-percent and integer
  vectors remain accepted, matching the live Native parser.
- Documented undefined-behavior and abort-avoidance refusals stay Ares-only
  checks that do not execute Native.

## Verification

Parity rows use a saved project and cover missing values, rejected scalar and
boolean values, malformed quoted strings, and hyphen-as-value consumption on
the direct route, comparing status, stderr, non-empty help stdout, and file
inventory against the live Native binary.
