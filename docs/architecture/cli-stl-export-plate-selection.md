# Single-STL 3MF export with signed plate selectors

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares the
path-valued `--export-3mf` action (`src/libslic3r/PrintConfig.cpp:12734-12739`),
the signed `--slice` selector (`:12780-12785`), whose values are
`0-all plates, i-plate i, others-invalid`, and `--outputdir` (`:13147-13151`).
`CLI::run` copies the selector into `plate_to_slice` when reading the config
(`src/OrcaSlicer.cpp:1573-1575`). After loading a model that is not a
Bambu-family 3MF project, a positive selector is reset to 0
(`:2042-2046`); negative selectors are not reset.

The signed selector is then checked against the loaded plate list before the
action loop (`:5291-5296`). A negative selector on a single-STL input
therefore fails against the initial one-plate list: `:5293` emits
`invalid plate id <selection>, total <count>`, `:5294` calls
`record_exit_reson(outfile_dir, CLI_INVALID_PARAMS, 0, ...)`, and `:5295`
calls `flush_and_exit(CLI_INVALID_PARAMS)`. `CLI_INVALID_PARAMS` is `-2`
(`src/libslic3r/Utils.hpp:44`) and its message is
`"Invalid parameters to the slicer."` (`src/OrcaSlicer.cpp:193-196`). The
Linux exit macro prints `run found error, return -2, exit...\n` on stdout
(`:486-494`), producing exit status 254. `record_exit_reson` (`:535-586`)
writes `result.json` to `outputdir` when nonempty, otherwise to the working
directory, with `plate_index: 0`, `return_code: -2`, the invalid-parameters
message, zero timing and slicing fields, `warnings: []`, `strict_mode`, and no
`sliced_plates` entries. No archive or G-code is written.

Logging is configured from `--debug` and `--logfile` before model loading
(`:1524-1535`). Error records are admitted at nonzero debug levels and
suppressed at level 0 (`src/libslic3r/utils.cpp:160-200`); the default sink is
`00000.log` in the working directory, while `--logfile` redirects the same
records.

For a positive selector greater than one on a single-STL input, the
`:2042-2046` reset lets the selector pass the pre-action check. The later
`slice` action re-reads the raw config value (`:6441-6445`), and the plate
loop skips every plate whose one-based index differs (`:6522-6527`). A single
STL starts with one plate, so all plates are skipped: no sliced plate data,
G-code, or checksum is produced. The export action still runs
(`:7340-7345,8061,8081-8086`) and writes the ordinary unsliced single-STL
project archive. The final success record (`:8130-8136`) uses the requested
`plate_to_slice` as `plate_index`, reports `Success.`, preserves the initial
zero slicing fields, and omits `sliced_plates`. With `--outputdir`, the
archive and `result.json` are placed in that directory and no loose
`plate_1.gcode` is published because no plate completed.

## Rust boundary and scope

`crates/ares-cli/src/export_3mf.rs:52-62` currently rejects every STL
selector other than 0 or 1 as unsupported `--slice`, and `:63-70` rejects
`--outputdir` for selected STL exports unless the selector is 0 or 1 with
explicit presets (`publish_stl_gcode`). The STL branch passes the selector
to `export_3mf/stl.rs::export_stl`, which only takes the unsliced exporter
when `selection.is_none()` (`:71-83`); otherwise it always slices plate 1
and exports sliced members (`:84-106`). The success writer
(`result_json.rs:207-214`) can omit `sliced_plates` through
`write_report_only`, and `DiagnosticLog::invalid_plate_selection`
(`diagnostics.rs:107-110`) plus `CliFailure::invalid_slice_selection`
(`failure/report.rs:253-263`) already implement the Native signed-selector
log and failure report.

Admit signed selectors for a single STL input:

- A negative selector is validated after model and preset loading, emits
  `invalid plate id <selection>, total 1` through the existing diagnostic
  sink, and returns `CliFailure::invalid_slice_selection` with the
  outputdir-aware `result.json` path. No archive or loose G-code is created.
- A positive selector greater than one routes through the existing unsliced
  STL exporter, with slicing and catalog loading skipped, using the same
  placement and preset composition as an unsliced export. The original
  selector is retained only for `result.json`: `plate_index` is the requested
  value, no `sliced_plates` entry is written, and slicing fields remain zero.
  `--outputdir` is admitted for this single-STL selected route with explicit
  presets; the archive and report are written under it and no loose G-code is
  published.
- Selectors 0 and 1 retain their existing sliced archive and loose-G-code
  behavior. Multi-input STL admission, saved/plain 3MF selector routes, and
  `--min-save` combinations outside those existing routes are unchanged.

## Parity checks

Run pinned Native first in both official and seeded environments before Ares,
using a single synthetic STL and explicit machine, process, and filament
presets. For positive selectors (including 2 and 3, before and after
`--export-3mf`, and with `--outputdir`), require exit 0, empty standard
streams, only the archive and `result.json` in the output directory (no loose
G-code), an elapsed-normalized report equal to Native with the requested
`plate_index`, `Success.`, zero slicing fields, and no `sliced_plates`, and
equal ordered uncompressed archive members with no plate JSON, G-code, or
checksum. For `--slice -1` with and without `--outputdir`, require exit 254,
stdout `run found error, return -2, exit...\n`, empty stderr, an
elapsed-normalized `result.json` equal to Native with `return_code: -2`,
`plate_index: 0`, and `"Invalid parameters to the slicer."`, no archive or
G-code, and exact log bytes (`invalid plate id -1, total 1\n` in `00000.log`
or `--logfile`, suppressed by `--debug 0`). Existing sliced selector 0 and 1
cases remain regression checks.
