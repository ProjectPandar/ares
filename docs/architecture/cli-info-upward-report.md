# Saved-project `--info` upward-compatible machine report

Native tracks the original printer's upward-compatible machine list while
loading a saved BBL-family 3MF project. The list is read from the original
system printer configuration (`OrcaSlicer.cpp:1894`, `:2557`, `:2643`,
`:2820-2837`) and assigned to `sliced_info.upward_machines` at `:3005`.
`record_exit_reson` writes `"upward_compatible_machine"` to `result.json`
only when that list is non-empty (`:550-551`). The `--info` action itself
(`:6335-6340`) prints model information and lets the normal success report
run.

## Ares boundary

`crates/ares-cli/src/cli_info.rs` `run` opens the saved project and prints
the model info, then calls `result_json::write_action_result` with an empty
upward list (`&[]`). As a result a standalone saved-3MF `--info` run writes a
220-byte report without `upward_compatible_machine`, while Native writes the
original machine's upward list (617 bytes for the stock X1C project).

## Change and verification

- While the `--info` route already opens the saved 3MF project, select the
  original printer's upward-compatible list from its upward source using the
  same installed-resource/machine-full path as other saved-project routes
  (`compatible_machine::export_upward` with no refresh).
- Pass that list to `write_action_result` for the standalone success report.
  An empty list (STL input, non-BBL project, or no upward source) keeps the
  key omitted, matching `record_exit_reson`.
- Leave the `--info` stdout text, exit code, input handling, and export
  combination refusal unchanged.

Verification compares Native and Ares exit code, stdout/stderr, file
inventory, and timing-normalized `result.json` bytes for a saved X1C project
with `--info` in an output directory and in the current directory.
