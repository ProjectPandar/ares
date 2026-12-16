# CLI slicing refusal log records

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) wraps each
saved or raw plate slice in a catch block for slicing failures at
`src/OrcaSlicer.cpp:7274-7286`.

* `Slic3r::SlicingErrors` (`:7274-7279`) obtains the aggregate text from
  `Print::slicing_errors_message` (`src/libslic3r/Print.cpp:1955-1969`). Each
  per-object error is prefixed with its model object name and joined with a
  newline. The catch writes `found slicing or export error for partplate N: `
  followed by that text to the diagnostic log, stderr, and the plate report.
  Sources include empty first layers (`src/libslic3r/GCode.cpp:2401,2503-2526`).
* `std::exception` (`:7280-7285`) writes
  `found slicing or export error for partplate N` with no message suffix to
  the diagnostic log, writes `ex.what()` to stderr, and records
  `CLI_SLICING_ERROR`. Sources include empty print
  (`src/libslic3r/Print.cpp:3625`), no layers
  (`src/libslic3r/PrintObjectSlice.cpp:958-959`), prime tower clearance
  (`src/libslic3r/Print.cpp:5634-5644`), and tool-ordering grouping
  (`src/libslic3r/ToolOrdering.cpp:102-115`).

Nozzle Manual admission at `src/OrcaSlicer.cpp:6825-6836` checks the selected
plate when multi-nozzle support and `fmmNozzleManual` are active. If any of
`filament_volume_map`, `filament_nozzle_map`, or `filament_map` is absent, it
writes `6833, can not find filament_volume_map/filament_nozzle_map/filament_map under Nozzle Manual mode`
at `:6832-6833`, records `CLI_INVALID_PARAMS`, and exits with that code.

## Ares boundary

`crates/ares-cli/src/diagnostics.rs::project_slice_error` is the shared
diagnostic boundary for saved and raw project slicing failures. Its current
match handles validation messages, custom G-code, two vector-size `Slicing`
messages, and the triangle limit, then delegates everything else to
`volume_error`. It has no record for generic `SliceError::Slicing`,
`SliceError::FilamentHeadGrouping`, `SliceError::EmptyFirstLayers`, or
`SliceError::NozzleManualAdmission`.

The saved selected, all-plates, and sliced-export routes call
`project_slice_error` through `crates/ares-cli/src/failure/slicing.rs::selected_failure`,
`crates/ares-cli/src/slice_plates.rs`, and
`crates/ares-cli/src/export_3mf/saved.rs`. The raw STL route duplicates a
smaller match in `crates/ares-cli/src/direct_stl/plates.rs::slice_failure`, so
raw `SliceError::Slicing` failures also lack the caught-slicing record.

The existing `Display` implementations in
`crates/ares-core/src/slice_error.rs` already render the empty-first-layer
object-name prefix and newline joining, the grouping message, and the
Nozzle Manual admission message. Only the diagnostic record is missing.

## Change

In `DiagnosticLog::project_slice_error`:

1. Log `found slicing or export error for partplate {plate}` for all
   `SliceError::Slicing` and `SliceError::FilamentHeadGrouping` values. The
   existing vector-size cases are covered by this arm with unchanged output.
2. Log `found slicing or export error for partplate {plate}: {error}` for
   `SliceError::EmptyFirstLayers`, using the existing `Display` rendering for
   the object-prefixed and multi-line message shapes.
3. Log `6833, can not find filament_volume_map/filament_nozzle_map/filament_map under Nozzle Manual mode`
   for `SliceError::NozzleManualAdmission`.

In `crates/ares-cli/src/direct_stl/plates.rs::slice_failure`, replace the
duplicated logging match with a call to `project_slice_error(None, plate, &error)`
after the existing path-conflict check. Keep the existing failure mapping,
exit codes, report content, stderr text, and warning handling unchanged.

## Scope and deferrals

Included: saved selected, all-plates, and sliced-export caught-slicing
records; raw STL caught-slicing records; Nozzle Manual admission records;
`--debug 0` suppression and `--logfile` redirection through the existing
diagnostic sink.

Deferred: the `Print.cpp:5637` wipe-tower footprint bounding-box record before
the caught-slicing line, and the OBJ loader `load_obj:` records from
`src/libslic3r/Format/OBJ.cpp`.

## Verification

Add parity tests over Native-resaved saved projects for the plain, message-
suffixed, and two-line caught-slicing shapes; the selected, all-plates, and
sliced-export routes; and Nozzle Manual admission with missing maps, partial
maps, all-plates success, `--debug 0`, and `--logfile`. Add raw STL tests for the
empty-print and no-layers caught-slicing shapes plus `--debug 0` and
`--logfile`. Compare log bytes exactly, allowing only the existing Native-only
`NozzleVolumeType=21840` prefix in the first-layer log and the existing Qhull
stderr prefix. Keep exit status, stdout, stderr, report, inventory, and G-code
comparisons unchanged.
