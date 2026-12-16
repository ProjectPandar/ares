# Saved sliced 3MF export: invalid plate selection

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares the
path-valued `--export-3mf` action (`src/libslic3r/PrintConfig.cpp:12734-12739`)
and the signed `--slice` selector (`:12780-12785`), whose values are
`0-all plates, i-plate i, others-invalid`. `--outputdir` is declared at
`:13147-13151`, and `--debug` at `:13160-13165` with default 1 (error).

`CLI::run` copies the selector into `plate_to_slice` when reading the config
(`src/OrcaSlicer.cpp:1544,1573-1575`). For inputs that are not Bambu-family
3MF projects, a positive selector is reset to 0 after model loading with a
warning (`:2042-2046`); negative selectors are not reset. The signed value is
then checked against the loaded plate list before the action loop
(`:5291-5296`):

- `plate_to_slice < 0 || plate_to_slice > partplate_list.get_plate_count()`
  is rejected.
- `:5293` emits an error record `invalid plate id <selection>, total <count>`.
- `:5294` calls
  `record_exit_reson(outfile_dir, CLI_INVALID_PARAMS, 0, cli_errors[CLI_INVALID_PARAMS], sliced_info)`.
- `:5295` calls `flush_and_exit(CLI_INVALID_PARAMS)`.

`CLI_INVALID_PARAMS` is `-2` (`src/libslic3r/Utils.hpp:44`) and its message is
`"Invalid parameters to the slicer."` (`src/OrcaSlicer.cpp:193-196`). The
Linux `flush_and_exit` macro (`:486-495`) prints
`run found error, return -2, exit...\n` on stdout and returns -2, which
becomes process status 254. `record_exit_reson` (`:535-586`) writes
`result.json` to `outputdir` when nonempty, otherwise to the working
directory, with `plate_index: 0`, `return_code: -2`, the invalid-parameters
`error_string`, zero timing and slicing fields, `warnings: []`,
`strict_mode`, and no `sliced_plates` entries. It writes no archive or
G-code.

CLI logging is configured from `--debug` and `--logfile` before model loading
(`src/OrcaSlicer.cpp:1524-1535`); `utils.cpp:160-200` admits error records at
nonzero levels and suppresses them at level 0. The default sink is
`00000.log` in the working directory, while `--logfile` redirects the same
records. `src/OrcaSlicer.cpp:6423-6425` records the `export_3mf` action,
`6441-6445` reads the slice selector, and `7340-7345,8061,8081-8086`
exports the project after the action loop. The `:5291-5296` rejection occurs
before the action loop, so no slicing or export is attempted.

## Rust boundary and scope

`crates/ares-cli/src/export_3mf.rs` owns top-level export admission, archive
destination resolution, and failure mapping. Its saved-project branch
(`:246-256`) calls `export_3mf/saved.rs`. The unsupported-option table at
`:52-65` should leave negative saved selectors to the signed plate check
instead of rejecting them as an unsupported `--slice`, while preserving the
other combined-option refusals.

`crates/ares-cli/src/export_3mf/saved.rs` admits the saved archive through
`CliSavedSlicedProject`, records preset/vendor diagnostics, and then validates
the signed selector before choosing the single-plate or selection export
route. On an invalid selector it emits the Native diagnostic record through
`DiagnosticLog` and returns the existing
`SliceError::InvalidPlateSelection { selection, total }`.

`crates/ares-core/src/project/export/sliced/selection.rs` owns the saved
project's signed plate-selection validation. Compute the total from the
loaded project's plate count using the same unplated-object fallback as
`CliPresetProject::validate_plate_selection`
(`crates/ares-core/src/profiles/entry/cli_presets.rs:81-96`), and return
`SliceError::InvalidPlateSelection` for selectors below zero, or above the
total for BBL-family projects; non-BBL projects retain their upper-bound
exemption. `SliceError` already displays this variant as
`invalid plate id <selection>, total <total>`
(`crates/ares-core/src/slice_error.rs:36-41,235-238`).

`crates/ares-cli/src/diagnostics.rs` owns the error record output. Add an
invalid-plate helper that records `invalid plate id {selection}, total {total}`
through the existing `error` threshold and `open_file` destination logic
(`:101-106,132-146`), so default `00000.log`, `--logfile`, and `--debug 0`
match Native.

`crates/ares-cli/src/export_3mf.rs` maps `MissingProjectPlate` and
`InvalidPlateSelection` through `slice_error_to_failure`
(`crates/ares-cli/src/failure/mapping.rs:47-61`) instead of the export
failure mapping. That family already writes return code -2, plate index 0,
the invalid-parameters message, empty stderr, the stdout error line, and the
Linux report.

Included: saved 3MF positional `--slice N --export-3mf FILE` with a signed
selector outside `0..=plate count`, on one-plate and multi-plate projects,
with default diagnostics, explicit `--logfile`, and `--debug 0`.

Excluded from this slice: `--outputdir`, `--load-filaments`, `--min-save`,
and explicit preset replacement combinations whose route admission is owned
separately; direct STL or plain 3MF inputs; positive selectors on non-saved
inputs; the non-export slice route's diagnostic output; repeated `--slice`
flags; and GUI selector fallback. Valid saved selectors 0, 1, and 2 retain
their existing behavior.

## Acceptance

Use Native-resaved one-plate and two-plate saved projects, running pinned
Native first in both official and seeded environments before Ares. For an
invalid signed selector, require exit 254, stdout
`run found error, return -2, exit...\n`, empty stderr, an elapsed-normalized
`result.json` equal to Native with `return_code: -2`, `plate_index: 0`, and
`error_string: "Invalid parameters to the slicer."`, no archive or G-code,
and equal output inventories and log bytes.

Cases: one-plate `--slice 2` and two-plate `--slice 3` with default logging,
one-plate `--slice -1`, `--debug 0` creating no log, and
`--logfile diag.log` receiving the invalid-plate record. Existing saved
sliced export cases for selectors 0, 1, and 2 remain regression checks.
