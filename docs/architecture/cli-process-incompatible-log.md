# CLI process-incompatible diagnostic log record

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) has one exit
for `CLI_PROCESS_NOT_COMPATIBLE` (-17, `src/libslic3r/Utils.hpp:60`). Every
compatibility adjudication branch in `CLI::run` (`src/OrcaSlicer.cpp:2562-2620`,
plus the loaded-process checks that set `process_compatible`) reaches
`src/OrcaSlicer.cpp:3000-3003`:

```cpp
if (!process_compatible) {
    BOOST_LOG_TRIVIAL(error) <<__FUNCTION__ << boost::format(" %1%: process not compatible with printer.")%__LINE__;
    record_exit_reson(outfile_dir, CLI_PROCESS_NOT_COMPATIBLE, 0, cli_errors[CLI_PROCESS_NOT_COMPATIBLE], sliced_info);
    flush_and_exit(CLI_PROCESS_NOT_COMPATIBLE);
}
```

`__FUNCTION__` is `run` and `__LINE__` is `3001`, so the error-level record is
`run 3001: process not compatible with printer.` It is written through the CLI
log sink set up by `set_logging_level`/`--logfile` (`src/libslic3r/utils.cpp:160-200,
470-500`). The sink accepts error records at every `--debug` level except 0,
writes `00000.log` in the working directory by default, and writes the
`--logfile` path instead when one is given. The record comes before
`record_exit_reson`, after any earlier records of the same run.

## Ares boundary

`ares_core::SliceError::ProcessNotCompatible` comes from
`crates/ares-core/src/project_slice/compatibility.rs`, and the CLI maps it to the
-17 family failure in `crates/ares-cli/src/failure/mapping.rs`. The Native-argv
paths reach that mapping through four functions:

* `crates/ares-cli/src/failure/slicing.rs::selected_failure`, for 3MF slicing.
  It calls `DiagnosticLog::project_slice_error`.
* `crates/ares-cli/src/direct_stl/plates.rs::slice_failure`, for STL slicing with
  loaded presets. It also calls `DiagnosticLog::project_slice_error`.
* `crates/ares-cli/src/export_3mf.rs::run_direct`, for `--export-3mf`. Its
  `ProcessNotCompatible` arm maps the error directly.
* `crates/ares-cli/src/settings_export.rs::export_explicit`, for
  `--export-settings` with loaded presets. It also maps the error directly.

`result.json`, stdout, stderr and the exit status already match Native on all
four paths. No path writes the log record, so `00000.log` is missing, or lacks
its last line when the run already logged something.

## Change

* Add `DiagnosticLog::process_not_compatible`, which writes the upstream record
  at error level.
* Call it from the `SliceError::ProcessNotCompatible` arm of
  `DiagnosticLog::project_slice_error`. That covers the 3MF and STL slice paths.
* Call it from the `ProcessNotCompatible` arm in `export_3mf::run_direct`, and
  from the same arm in `settings_export::export_explicit`, which now takes the
  arguments mutably to reach the log.

The existing `DiagnosticLog` level gate and `--logfile` routing apply unchanged.

## Verification

The parity test is `crates/ares-cli/tests/orca_parity/cli_exit_compat17/diagnostic_log.rs`.
Each case runs Native and Ares with the same argv in a working directory whose
`out/` already exists. It requires exit 239 and the -17 stdout from Native, then
compares Ares's exit status, stdout and stderr, the working-directory inventory,
the complete `result.json` (`result_comparison_bytes`) and every log file byte
for byte. Cases:

* the tracked X1C and MK4 stock projects, sliced with `--slice 1` and
  `--load-settings compat17/process-compatible-excluding.json`;
* the compat17 plain project `process-not-compatible.3mf`. Its embedded process
  is rejected, and the log already holds an earlier vendor record;
* an STL with a loaded machine whose name differs, the excluding process and a
  filament;
* `--export-3mf` on the X1C project with the excluding process;
* `--export-settings` on the X1C project with the excluding process;
* `--logfile custom.log`, where the record moves to that file;
* `--debug 0`, a control in which neither engine writes a log.

The test runs in both the official and seeded lanes.

## Deferred

Records Native writes only at `--debug 2` and above on these paths are out of
scope. One example is `run:2826, can not find system preset file: …machine_full…`
from `src/OrcaSlicer.cpp:2826`.
