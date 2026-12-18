# Saved-project `--info` upward-compatible machine report

Native tracks the original printer's upward-compatible machine list while
loading a saved BBL-family 3MF project. The list is read from the original
system printer configuration (`OrcaSlicer.cpp:1894`, `:2557`, `:2643`,
`:2820-2837`) and assigned to `sliced_info.upward_machines` at `:3005`.
`record_exit_reson` writes `"upward_compatible_machine"` to `result.json`
only when that list is non-empty (`:550-551`). The `--info` action itself
(`:6335-6340`) prints model information and lets the normal success report
run. This applies to saved-project `--info` both standalone and combined
with `--export-3mf`: Native writes the upward list in the success report in
both cases.

## Ares boundary

`crates/ares-cli/src/cli_info.rs` extracts `--info` text in `info_text` so
the standalone route (`run`) and export combinations (`print_info_only`) can
share it. `info_text` does not retain an upward report, and `run` calls
`result_json::write_action_result` with an empty upward list (`&[]`), so a
standalone saved-3MF `--info` run writes a 220-byte report without
`upward_compatible_machine`, while Native writes the original machine's
upward list (617 bytes for the stock X1C project). The accepted export
combinations delegate their result report to the export route, which already
computes its own upward list.

## Change and verification

- Have `info_text` compute and return the saved project's upward report
  alongside the text: select the original printer's upward-compatible list
  from the project's upward source through the existing installed-resource
  machine-full helper (`compatible_machine::export_upward` with no refresh).
- Pass that list to `write_action_result` in standalone `run`. An empty list
  (STL input, non-BBL project, or no upward source) keeps the key omitted,
  matching `record_exit_reson`. `print_info_only` discards the list for
  combinations because the export route owns their report.
- Leave the `--info` stdout text, exit code, input handling, and export
  combination behavior unchanged.

Verification compares Native and Ares exit code, stdout/stderr, file
inventory, and timing-normalized `result.json` bytes for a saved X1C project
with `--info` in an output directory, `--info` in the current directory, and
`--info --export-3mf` in an output directory (including exported archive
members). Diagnostic `.log` files are excluded from file inventories because
existing CLI parity tests ignore that channel (`cli_help.rs`,
`cli_top_level_slice_actions.rs`, `cli_info_export_combinations.rs`).
