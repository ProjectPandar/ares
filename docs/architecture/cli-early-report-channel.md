# Early admission failure report destination and diagnostic log channel

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) separates the
diagnostic log from the Linux `result.json` report. Early admission failures
write their message to the diagnostic log, record the report under
`--outputdir` when that directory exists, and do not fall back to a
working-directory report.

## Native behavior

`src/OrcaSlicer.cpp:1372` reads `outputdir` into `outfile_dir`. Logging is
configured at `:1524-1538` from the `debug` and `logfile` options; without
`--logfile`, `src/libslic3r/utils.cpp:197-200` installs the file sink that
materializes `00000.log` in the working directory on the first recorded error.
The default debug level is 1, so errors are recorded and warnings are
suppressed.

`record_exit_reson` (`:535-586`) selects `result.json` in the working directory
when `outfile_dir` is empty and `<outputdir>/result.json` otherwise. It opens
the report directly without creating the directory, so a missing `out/`
produces no report and no working-directory fallback; write failures are
swallowed.

The early checks use the diagnostic log for their message and record the
report before exiting:

- `:1561-1568` rejects mismatched `metadata_name` and `metadata_value` sizes
  with `BOOST_LOG_TRIVIAL(error) << "metadata_name should be the same size with metadata_value"`,
  no stderr text, and `CLI_INVALID_PARAMS` (`-2`, POSIX status `254`).
- `:1717-1721` rejects `load_assemble_list` with input models or transforms
  with the logged line
  `load_assemble_list should not be used with input model files to load and should not be sued with transforms`,
  no stderr text, and `CLI_INVALID_PARAMS`.
- `:6563-6572` and `:7049` record the no-suitable-volume refusal with
  `BOOST_LOG_TRIVIAL(error) << "plate N: Nothing to be sliced, Either the print is empty or no object is fully inside the print volume before apply."`,
  no stderr text for the saved-project `--assemble --arrange 0` path, and
  `CLI_NO_SUITABLE_OBJECTS` (`-50`, POSIX status `206`).

The inspect-mesh and inspect-paint admission checks (`:1407-1447`) run before
logging setup. Their conflict and missing-input refusals write the flag
conflict to stderr, record the report at `<outputdir>/result.json` when the
directory exists, and exit with `CLI_INVALID_PARAMS`; no `00000.log` is
created. Successful inspect actions (`:6341-6386`) print their JSON summary,
record a success report at `<outputdir>/result.json` when the directory exists,
and also create no log.

## Ares boundary

`crates/ares-cli/src/result_json.rs` derives the report directory from
`output.parent()`. Passing a bare output directory such as `out` resolves its
parent to the working directory, so reports land in `result.json` beside the
process instead of `out/result.json`. Passing a path whose parent is the
output directory, such as `<outputdir>/plate_1.gcode` or
`<outputdir>/result.json`, writes `<outputdir>/result.json` and silently skips
the write when the directory is absent.

The callers that pass a bare output directory or ignore `--outputdir` are:

- `crates/ares-cli/src/args/saved_transform.rs` `reject_metadata_mismatch`
  passes the bare `outputdir` (or `.`) to `CliFailure::invalid_parameters` and
  emits no diagnostic log.
- `crates/ares-cli/src/assembly.rs` falls back to `args.output()` for the
  failure destination, ignoring `--outputdir` on the slice subcommand and on
  the shared assembly path. `CliFailure::assembly` also formats the error to
  stderr and emits no diagnostic log, and the assembly slice route has no
  diagnostic log for the `-50` volume refusal.
- `crates/ares-cli/src/mesh_inspect.rs` and
  `crates/ares-cli/src/paint_inspect.rs` pass the bare `outputdir` to
  `CliFailure::invalid_parameters` and `write_action_result`, so both failure
  and success reports resolve to the working directory.

The `--info --export-3mf` combination refusal remains outside this behavior,
as does the top-level action admission for `--assemble` and
`--load-assemble-list`.

## Included behavior

The report destination for metadata mismatch, assembly failures,
inspect-mesh, and inspect-paint derives from `--outputdir`:

- when `--outputdir out` is non-empty and `out/` exists, the report is
  written to `out/result.json`;
- when `out/` is absent, the report write is skipped and no working-directory
  `result.json` is created;
- without `--outputdir`, the report remains a working-directory `result.json`.

Metadata size mismatches emit the exact upstream error line through
`DiagnosticLog::error` before reporting `-2` with empty stderr. The
`load_assemble_list` conflict emits its exact upstream line (including the
upstream spelling) through `DiagnosticLog::error`, reports `-2`, and clears
stderr. The assembly slice `-50` refusal records the selected plate's
`volume_error` line through `DiagnosticLog::error` and reports `-50` to the
outputdir-qualified destination with empty stderr. Other assembly validation
messages keep their existing stderr text and report destination rules.

Inspect-mesh and inspect-paint conflict failures and successful summaries use
the resolved `--outputdir` report path. Their stderr text, stdout JSON, and
absence of a diagnostic log stay unchanged.

## Verification

Compare live Native and Ares runs in both Official and Seeded reference lanes
with identical argv for:

- `--metadata-name` and `--metadata-value` size mismatches with `--outputdir`
  absent and present, checking status, streams, inventory, `00000.log`, and
  `out/result.json`;
- `load_assemble_list` misuse with input models, with `--outputdir` absent and
  present, on both the top-level route and the Ares `slice` subcommand route;
- saved-project `--assemble --arrange 0` with `--slice 1`, with `--outputdir`
  absent and present, on both routes, checking the `-50` log line and report;
- `--inspect-mesh` and `--inspect-paint` conflict failures and successful
  summaries with `--outputdir` absent and present, checking inventory and
  reports;
- existing metadata, assembly, inspect, and diagnostic-logfile tests.
