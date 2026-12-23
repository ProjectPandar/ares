# CLI embedded post_process admission on export routes

## Owning upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `PrintConfig.cpp` defines `post_process` as a `ConfigOptionStrings`
  (`coStrings`) option with an empty default list.
- `OrcaSlicer.cpp:1438,1466-1468` enables `normative_check` by default and
  reads the CLI option.
- `OrcaSlicer.cpp:1740-1810` loads every positional model before the action
  option loop. Inside the BBL-family 3MF branch, `:1800-1809` checks the
  imported `post_process` option's vector length. Any non-empty vector,
  including `[""]`, records `CLI_POSTPROCESS_NOT_SUPPORTED` (`Utils.hpp:62`,
  `-19`), writes the `:535-586` result and exits through the `:487-503`
  platform exit macro (POSIX shell `256 - 19 = 237`). The check precedes
  external preset composition (`:1953-3495`), plate selection, every export
  action and all later failures of that action.
- `--normative-check=0` disables only this import refusal. The exported call
  to `run_post_process_scripts` remains commented out (`:7236`); scripts are
  never executed, copied to `.pp`, renamed through `.output_name`, or read
  through post-process environment variables in CLI mode.
- `--post-process=...` overrides and `--load-settings` / `--load-filaments`
  process values are not rechecked by this import guard; they are serialized
  into G-code, settings output or an exported 3MF and never run.

Native therefore observes the same import-stage `-19` for `--export-3mf`
(sliced and unsliced), `--export-settings`, and `--export-stl`, and admits
the same routes with `--normative-check=0`. A later failure of an export
target (for example a missing parent directory for the archive or settings
destination) cannot replace the earlier `-19`.

## Ares destination

The CLI reuses the existing load-stage admission
`CliPresetProject::check_post_process(&SlicerContext)` with the
`ProjectActionArgs` normative setting. The typed failure maps once through
`crates/ares-cli/src/failure/mapping.rs` (`SliceError::PostProcessNotSupported`
to `-19`, plate index 0, empty stderr, exact stdout and Linux result JSON).

- `crates/ares-cli/src/export_3mf.rs`: after reading the positional 3MF and
  checking its project version, run the load-stage check once before loading
  presets or dispatching the sliced or unsliced export. Map the typed error
  through the existing failure family with the report path, not the archive
  destination.
- `crates/ares-cli/src/export_3mf/saved.rs`: remove the late unconditional
  `CliSavedSlicedProject::check_post_process()` call; the route context must
  carry `with_normative_check(args.project_actions.normative_check)` so the
  sliced path and its multi-plate selection honor the option.
- `crates/ares-cli/src/settings_export.rs`: map the existing load-stage
  check's failure through the same family instead of `io::Error::other` or
  ignoring it for the non-explicit branch, and pass the normative setting
  into settings export so `--normative-check=0` is not rejected again.
- `crates/ares-cli/src/export_stl.rs`: run the same load-stage check after
  reading the positional inputs and before preset loading, technology
  reporting or output directory creation.
- Core loaders avoid a second hardcoded rejection: `CliUnsliced3mf` no longer
  validates during admission and carries the normative value into
  `project_for_3mf_export`; `CliSavedSlicedProject::check_post_process` and
  its late caller are removed; `project_for_3mf_export` takes
  `validate_post_process`; the saved-settings and preset-backed saved STL
  paths pass it through; the multi-plate sliced selection takes the flag
  from `SlicerContext::normative_check`. `--normative-check=1` keeps the
  existing rejection everywhere; `--normative-check=0` admits everywhere.

## Included and deferred

Included: exact Native channels, `-19` status, output inventory and result
JSON for embedded non-empty `post_process` (including `[""]`) and supported
script strings on `--slice`, sliced/unsliced `--export-3mf`,
`--export-settings` and `--export-stl`; `--normative-check=0` success with
preserved raw `post_process` in exported G-code/3MF/settings; precedence over
a later invalid export target on every affected route; CLI `--post-process`
override remains admitted and unexecuted.

Deferred: script execution, process environment, `.pp`/rename/upload
handling, chain 3 invalid saved thumbnails, `orient_for_cooling`, and the
unrelated `--export-3mf` route refusals owned by their existing slices.
