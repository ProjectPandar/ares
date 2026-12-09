# Diagnostic log for all-plates saved-project template failures

## OrcaSlicer behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp:6442–6446` selects all saved-project plates for `--slice 0`. The shared plate loop at `:6514–6530` uses `index + 1` for each plate, independently of the selector. The G-code exporter runs inside the per-plate slice at `:7185–7193`; `GCode::do_export` checks failed placeholders before publishing G-code (`src/libslic3r/GCode.cpp:2963–2968,5040–5049`). A `PlaceholderParserError` reaches the `std::exception` catch at `OrcaSlicer.cpp:7282–7287`. It logs `found slicing or export error for partplate <n>` at error severity, emits template details to stderr, records `CLI_SLICING_ERROR` (`-100`, exit 156 on Linux) for the failing plate, and exits. Already completed plates remain published and recorded (`:7258–7275`); the failing plate is not published.

The default and explicit diagnostic destinations and verbosity are shared with [selected saved-project slicing](cli-saved-template-error-log.md). At default verbosity, all-plates invocations failing at plate 1 or 2 were observed to write exactly the corresponding plate line followed by one LF to `00000.log`.

## Ares boundary and scope

`crates/ares-cli/src/direct_project.rs` dispatches positional saved-3MF `--slice 0` to `slice_plates::run`. Pass that invocation's existing `DiagnosticLog` sink to the adapter only for this positional route. `crates/ares-core/src/project_slice/cli_plates.rs::slice_project_plates_to_sink` already records the current plate when slicing and returns it as `CliPlateFailure::plate`. In `crates/ares-cli/src/slice_plates.rs`, when mapping `CliPlateFailureKind::Slice` and its boxed reason to the existing CLI failure, emit the line through `DiagnosticLog::error` only for the typed `SliceError::CustomGCode` and only when the positional sink is present. Format the failure's one-based plate, not selector `0` or the first report/output path's plate number. Preserve the precedence of publish and sink I/O errors.

Do not change the core error or parser, generic failure mapping, saved-project destinations, preflight order, publication and cleanup, stdout, stderr, process status, or report. Do not add diagnostics to the `slice` subcommand, direct STL, saved-archive export, other failure types, or the already covered positive-plate path. The diagnostic path is independent of `--outputdir`.

## Verification

Extend the public CLI logfile parity cases under `crates/ares-cli/tests/orca_parity/cli_debug_logfile/`. Use a synthetic saved 3MF with an unknown variable in `layer_change_gcode` and invoke `--slice 0 --outputdir out inputs/input.3mf`, with `out` precreated. Compare full raw log bytes, working-directory inventory, input, stdout, stderr, exit status, and the complete Linux result report using only the existing wall-clock normalization. Require matching exit 156 and report code `-100`, no failed-plate G-code, and no log at `--debug 0`. With default verbosity expect `00000.log` in the working directory; with `--debug 1 --logfile logs/slice.log` expect only that diagnostic destination. A successful default-verbosity control must not create a log.

Use the synthetic two-plate cube project with a shorter first instance and a `layer_z` condition that enters the invalid branch only on the second plate. Use an installed filament preset identity so admission produces no unrelated diagnostics. Require a plate-2 log and report while plate 1 remains published and present in the report. Compare the earlier G-code using the existing generator-line-only comparator. Run in Official and Seeded, with no new normalization, comparator relaxation, or committed reference output.
