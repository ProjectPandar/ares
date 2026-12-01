# Diagnostic log for saved-project G-code template failures

## OrcaSlicer behavior

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `GCode::do_export` checks for failed placeholders before publishing G-code (`src/libslic3r/GCode.cpp:2963–2968`). `GCode::check_placeholder_parser_failed` throws `PlaceholderParserError` with the failing templates and their parser messages (`:5040–5049`).

For a selected saved-project plate, `src/OrcaSlicer.cpp:7185–7193` calls the G-code exporter; the `std::exception` catch at `:7282–7287` emits `found slicing or export error for partplate <n>` at error severity, using the one-based plate index. The template details go to stderr, not into this log record. The catch reports `CLI_SLICING_ERROR` (`-100`, exit status `156` on Linux) and does not publish G-code. This is distinct from the preceding `SlicingErrors` catch, which embeds its detailed message in the log and report (`:7276–7281`).

`src/libslic3r/PrintConfig.cpp:13160–13171` supplies default verbosity 1 and an empty logfile destination; `src/OrcaSlicer.cpp:1524–1538` installs the severity filter and file sink. `src/libslic3r/utils.cpp:160–200` admits errors at level 1 but not at level 0. At default verbosity the demonstrated template failure creates `00000.log` in the working directory with exactly one LF-terminated record. `--logfile` uses the existing destination rules.

## Ares boundary and scope

For positional CLI slicing of a saved 3MF with a positive plate selector, handle the typed `SliceError::CustomGCode` from the selected-plate slice in `crates/ares-cli/src/direct_project.rs`, before the existing `slice_error_to_failure` mapping. Write the one-based selected plate's error record through `diagnostics.rs::DiagnosticLog::error`, using the same invocation's sink as the startup warning and other direct CLI diagnostics. Do not use the error text, input filename, or exit code alone to identify the case. Preserve the existing stderr, stdout, exit status, report and temporary G-code cleanup; the log destination remains independent of `--outputdir`.

Do not add a second sink, change template parsing or generic failure mapping, or extend this record to all-plate slicing, direct STL, the `slice` subcommand, saved-archive export, or other exception types. The destination requirement and other diagnostic records are unchanged.

## Verification

Use a public CLI parity case beside `crates/ares-cli/tests/orca_parity/cli_debug_logfile.rs`. Generate a saved synthetic project with an undefined variable in `layer_change_gcode`; invoke the same `--slice 1 --outputdir out inputs/input.3mf` on both engines, with `out/` precreated. Compare the full working-directory inventory, log bytes, stdout, stderr and exit status in Official and Seeded, plus the whole Linux result report using only the existing elapsed-time normalization. Require exit 156, report code -100 for plate 1, no published G-code, and an unchanged input. The default log contains exactly the line above, not a copy of stderr. The same failure with `--debug 1 --logfile logs/slice.log` writes that record only at the explicit path; `--debug 0` writes no diagnostic file and leaves the other failure channels unchanged. A successful default-verbosity slice with the repaired template must not create this log. Do not commit reference output or relax any comparator.
