# Retained failure without an output directory and before 3MF export

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) chooses the
plate destination in `src/OrcaSlicer.cpp` lines 7182–7193. When `outfile_dir`
is empty, the destination is `part_plate->get_tmp_gcode_path()` rather than a
working-directory `plate_<n>.gcode`. `src/slic3r/GUI/PartPlate.cpp` lines
5484–5493 place that temporary file under the model backup `Metadata`
directory. When `outfile_dir` is non-empty, the destination is
`<outfile_dir>/plate_<n>.gcode`.

`src/libslic3r/GCode.cpp` still finalizes and checks the retained stream:
lines 3039, 3059–3074 set the printed-mass bit, and the printable-area checks
set the lower bits. `src/OrcaSlicer.cpp` lines 7196–7206 log the measured
error record, call `record_exit_reson(outfile_dir, -102, plate, ...)` at line
7204, and exit at line 7205 before returning to the command flow.

`record_exit_reson` writes `result.json` under `outputdir` when it is
non-empty, and in the working directory otherwise (`OrcaSlicer.cpp` lines
540–543). The failure message is at line 242, return code −102 is
`CLI_GCODE_PATH_IN_UNPRINTABLE_AREA` in `src/libslic3r/Utils.hpp` line 94,
the shell status is 154, and `flush_and_exit` prints the return summary
(`OrcaSlicer.cpp` lines 487–494). With an empty `outfile_dir`, Native
therefore leaves the log and report in the working directory and publishes
no plate G-code there.

For combined slicing and `--export-3mf`, Native prefixes the archive path
with `outfile_dir` by string concatenation at `OrcaSlicer.cpp` lines 7369–7371
and writes the archive
only after the slicing loop, at lines 8061–8086. A retained G-code failure
exits at line 7205 first, so no archive is published. When `outputdir` is
non-empty, the retained G-code and report are still published there; when it
is empty, only the working-directory report and log are produced.

## Ares boundary

`crates/ares-cli/src/direct_project.rs` and `direct_stl.rs` form a bare
`plate_<n>.gcode` output name when `--outputdir` is absent.
`crates/ares-cli/src/failure/mapping.rs` writes the retained G-code through
`fs::write(output, gcode)` before constructing the −102 family failure, so
that path publishes G-code in the working directory and has no report-only
form.

Admission currently rejects the no-outputdir forms that Native accepts.
`crates/ares-cli/src/args/print_options.rs` only admits a selected saved
project with print overrides when `--outputdir` is present, unless export or
settings export is requested. `crates/ares-cli/src/args/saved_transform.rs`
requires `--outputdir` in `supports_single_loaded_stl_slice` and in
`needs_slice_destination`, rejecting loaded-preset direct-STL slicing without
a destination.

`crates/ares-cli/src/export_3mf/saved.rs` handles selected-plate errors
through `selected_failure`, but its handled error list omits
`SliceError::ToolpathOutsidePrintableArea`. That error falls through to
`crates/ares-cli/src/export_3mf.rs`, where `import_error` turns it into the
project-export failure −13 with an export diagnostic instead of the retained
G-code failure −102. The selected branch also passes `version_report` as the
output path and no output directory, so it cannot distinguish the loose
G-code destination from the report destination.

`crates/ares-cli/src/diagnostics.rs` already records the retained G-code
error through `project_slice_error`; with no output directory, the existing
`prepare_parent` policy creates no parent and emits no parent warning, and
the diagnostic log opens as `00000.log` in the working directory.

## Included behavior

- Retained `ToolpathOutsidePrintableArea` failures without `--outputdir`
  publish the Native log with the plate record and error code, the report
  at the working-directory `result.json` with return code −102 and the Native
  message, the Native standard streams, and status 154, but no plate G-code.
- Selected saved-project slicing without `--outputdir` remains admitted for
  successfully sliced plates, and now also admits CLI print overrides on that
  route so a printed-mass failure reports instead of being rejected during
  argument admission.
- Direct-STL slicing with loaded settings and filaments, `--slice 0`,
  `--arrange 0`, and no `--outputdir` is admitted. Its retained printed-mass
  failure publishes the log and report in the working directory without a
  plate G-code. Existing rejections for invalid inputs, missing presets, and
  unsupported flag combinations remain in force.
- A selected saved project combined with `--export-3mf` follows the same
  −102 retained-failure path before archive publication. With an absent or
  existing output directory, the report and retained G-code belong to that
  directory and the parent warning follows the existing absent-parent rule.
  With no output directory, the report and log are in the working directory
  and no G-code or archive is published. In all three cases the archive is
  absent.

## Deferred behavior

- Write-stage obstacles such as a blocked temporary G-code name, a missing
  output grandparent, or a directory at the plate destination remain outside
  this change.
- The legacy `slice` subcommand keeps its existing output mapping and
  diagnostic behavior.

## Verification

Compare live Native CLI runs and Ares in both Official and Seeded reference
lanes. Exercise Native-resaved projects for the saved printed-mass and
printable-area failures, and direct STL input with loaded presets for the
printed-mass failure, all without `--outputdir`. Compare exit status, standard
output and error, the entire working-directory inventory, exact diagnostic
log bytes, the report with only elapsed-time fields normalized, and the
absence of a plate G-code. For the combined `--export-3mf` printed-mass
failure, compare absent-output, existing-output, and no-output cases: check
status, streams, inventory, exact log bytes including the absent-parent
warning, normalized report bytes, retained G-code bytes when an output
directory exists, and absence of the archive. Retain the existing RR1
output-directory cases and core retained-failure checks.
