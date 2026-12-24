# CLI embedded post_process admission on export routes

## Owning upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `PrintConfig.cpp` defines `post_process` as a `ConfigOptionStrings`
  (`coStrings`) option with an empty default list.
- `OrcaSlicer.cpp:1438,1466-1468` enables `normative_check` by default and
  reads the CLI option.
- `OrcaSlicer.cpp:1740-1810` loads every positional model before the action
  option loop. Only the **first** positional input may be a saved project:
  if a later input is a Bambu/Orca-family 3MF, `:1759-1766` records
  `CLI_FILELIST_INVALID_ORDER` (`Utils.hpp:60`, `-4`, POSIX 252) before
  attempting to read that project's configuration or `post_process`.
  A damaged first 3MF fails model reading (`:1999-2002`, `-6`) before any
  embedded-option check.
- Inside the BBL-family 3MF branch, `:1800-1809` checks the imported
  `post_process` option's vector length. Any non-empty vector, including
  `[""]`, records `CLI_POSTPROCESS_NOT_SUPPORTED` (`Utils.hpp:62`, `-19`),
  writes the `:535-586` result and exits through the `:487-503` platform
  exit macro (POSIX shell `256 - 19 = 237`). The check precedes external
  preset composition (`:1953-3495`), plate selection, every export action
  and all later failures of that action. Non-Bambu/Orca archives (for
  example Cura-exported 3MF) do not pass through this BBL-family check and
  keep their stored `post_process` values while slicing/exporting normally.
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

The CLI reuses the existing load-stage admission in the loader that already
opened the archive, so each route parses the input archive once. The check
is `validate_post_process` (`crates/ares-core/src/project_slice/validated/post_process.rs`),
which only rejects when `documents.embedded_post_process_nonempty` and
`documents.bbl_family_3mf` are both true. The typed
`SliceError::PostProcessNotSupported` maps once through
`crates/ares-cli/src/failure/mapping.rs` to `-19`, plate index 0, empty
stderr, exact stdout and Linux result JSON.

- `crates/ares-core/src/project/export/saved_presets.rs`: `CliUnsliced3mf::admit`
  loads the archive and applies the check when `normative_check` is true;
  the loaded project is handed directly to `export`, which uses
  `project_for_3mf_export` with its hardcoded validation removed.
- `crates/ares-core/src/project/export/sliced.rs`: `CliSavedSlicedProject::admit`
  loads and checks the saved project before CLI presets; the loaded value is
  handed to `export_3mf/saved.rs`, whose late duplicate check and redundant
  inner validation are removed. The route context carries
  `with_normative_check(false)` after the load-time check; multi-plate
  selection uses the same loaded project.
- `crates/ares-cli/src/settings_export.rs`: the load-stage check maps
  through `slice_error_to_failure` instead of `io::Error::other` or being
  skipped on the non-explicit branch; preset-backed project/settings export
  no longer hardcodes a second validation.
- `crates/ares-cli/src/export_stl.rs` and
  `crates/ares-core/src/project/export_stl/geometry/saved.rs`: saved STL
  export loads once, passes the request's normative value through
  `SavedStlExportOptions`, and checks inside that loader; plain/legacy
  routes use the same `validate_post_process` filter.
- First-input ordering: `crates/ares-core/src/project.rs` exposes
  `is_bbl_family_3mf_input`. `export_3mf.rs` and `export_stl.rs` return
  `FileListInvalidOrder` (`-4`) when a later positional 3MF is a
  Bambu/Orca-family archive, before reading that project configuration or loading
  presets. The first input still goes through the version/load checks;
  `CliSavedSlicedProject::admit` / `CliUnsliced3mf::admit` only run for the
  first input, and a damaged first 3MF maps `ModelRead` (`-6`) with the
  Native `<path>: Loading of a model file failed.` stderr.

## Included and deferred

Included: exact Native channels, `-19` status, output inventory and result
JSON for embedded non-empty `post_process` (including `[""]`) and supported
script strings on `--slice`, sliced/unsliced `--export-3mf`,
`--export-settings` and `--export-stl`; `--normative-check=0` success with
preserved raw `post_process` in exported G-code/3MF/settings; precedence
over a later invalid export target on every affected route; single archive
load on every export route; first-input-only configuration loading for
STL-first + project-second (`--export-stl`, `--export-3mf`); damaged 3MF
read error precedence; non-Bambu/Orca archive acceptance with stored
`post_process`; CLI `--post-process` override remains admitted and
unexecuted.

Deferred: script execution, process environment, `.pp`/rename/upload
handling, chain 3 invalid saved thumbnails, `orient_for_cooling`, and the
unrelated `--export-3mf` route refusals owned by their existing slices.
