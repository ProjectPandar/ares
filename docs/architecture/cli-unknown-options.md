# Unknown CLI option parsing errors

Native parses the command line in `DynamicConfig::read_cli`
(`Config.cpp:1784-1837`). Option tokens drop one or two leading dashes
(`:1816-1818`), split a trailing `=value` (`:1819-1826`), and look up the
option name; an unknown option writes `Invalid option --<token>\n` to stderr
and returns false (`:1827`). `--` stops option parsing (`:1807-1810`).
`PrintConfig.cpp:12787-12791` defines only `help|h`; `help_fff` and `help_sla`
are inside a block comment (`:12847-12855`), so both are unknown options.

`OrcaSlicer.cpp:8206-8211` turns a failed `read_cli` into a blank line on
stderr, `print_help()` to stdout (`:8297-8325`), and a false return.
`OrcaSlicer.cpp:1329-1332` prints `setup params error\n` to stderr and returns
`CLI_INVALID_PARAMS` (-2, `Utils.hpp:44`), which is exit 254 on POSIX.

## Ares boundary

`crates/ares-cli/src/args.rs:21-23` calls
`print_options::command().get_matches()`, so clap renders its own diagnostic
and exits 2 for `--help-fff`, `--help-sla`, unknown long options, and unknown
short options. The same parser is called again at `:40-50` for a missing slice
destination. `print_help()` (`:333-336`) writes the existing Ares long help.

## Change and verification

- Intercept only clap `ErrorKind::UnknownArgument` from top-level direct
  parsing (`Cli` has no subcommand). Keep `slice` subcommand parsing on clap's
  existing diagnostics: Native has no subcommand, so mapping that route would
  misstate Native behavior.
- Extract the offending token from clap's invalid-argument context, strip one
  or two leading dashes and any `=value` suffix, emit
  `Invalid option --<token>\n\nsetup params error\n` to stderr, print the
  existing Ares long help to stdout, and exit 254.
- Ares help on stdout must be non-empty, matching the existing `cli_help`
  parity convention; its text is Ares's help rather than Native's help.
- Write no result report or diagnostic log and leave input files untouched.
- Leave missing-value, invalid-value, and hyphen-as-value command-line shapes
  on their existing routes for a separate follow-up.
- Plugin attachment flags (`--ares-wasm-plugin`, `--ares-js-plugin`, and
  `--ares-plugin-declaration`) are Ares extensions (ARD-0112) accepted only by
  the `slice` subcommand. On the direct route they are unknown options like any
  other and receive the `Invalid option --<token>` setup-error shape.

Verification compares Native and Ares exit code, stderr bytes, non-empty
stdout help, file inventory, and input bytes for `--help-fff`, `--help-sla`,
unknown long options before and after a positional input, `--option=value`,
and `-Z` before and after a positional input.
