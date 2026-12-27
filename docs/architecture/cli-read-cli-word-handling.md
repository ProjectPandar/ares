# CLI read_cli command-line word handling

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

`libslic3r/Config.cpp:1784-1925` (`DynamicConfig::read_cli`).
`DynamicConfig::read_cli` walks the argument words in order: `--` ends option
parsing, one or two leading dashes are removed, `=` splits the name from an
attached value, and names are looked up in the CLI option table. Booleans never
consume the next word; every other option whose value text is empty fetches the
next word, including an empty word or one beginning with `-`, or reports
`Need values for option --<token>` at the end of the line. The first bad word
stops the pass and its diagnostic wins over later words; earlier invalid values
are reported before a later wrong word. Non-option words are positional inputs.

## Ares boundary

`crates/ares-cli/src/args/words.rs` normalizes top-level words before clap:
subcommands (`slice`, `ares-slice-session`) pass through unchanged; all other
words are emitted as `--key=value` options plus trailing input files after
`--`. clap's existing option table supplies the accepted names and boolean
classification, and clap validates values after normalization. For a wrong word
the normalized prefix is parsed first so an earlier bad value keeps priority,
otherwise the pass reports the unknown option or missing value with exit 254.
Boolean fields and print options no longer carry optional attached-value or
hyphen-value special cases; empty vector operands follow Native's
zero-element `coStrings`/`coInts` results.

Included: all top-level CLI options and print options, single/two-dash forms,
attached and next-word values, empty and hyphen-leading values, `--`, empty
positional words, boolean attached values, the no-word display fallback, and
macOS `-psn_` words. Deferred: option value text decoding beyond the existing
typed parsers, preset loading, and the help page text.

Original `--nozzle-volume-type ""` has a null dereference after the vector was
cleared; Ares ends with the normal typed refusal for an invalid value
(`Invalid value for option --nozzle-volume-type`, exit 254) instead of
reproducing the crash.

## Witnesses

The complete probe covers every top-level CLI option and 40 print options
across all option kinds with nine word forms, plus wrong-word pairs in both
orders, comparing exit status, stderr, `result.json`, and output files in both
official and seeded lanes. Focused E2E tests compare the parsing forms, lone
dash, first wrong word, empty positional word, boolean `--help=0`, and the
no-word display fallback against Native.
