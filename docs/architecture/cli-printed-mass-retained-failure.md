# Retain G-code and report a printable-area failure on CLI slice

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exports
plate G-code before reporting a printable-area or printed-mass failure.
`src/libslic3r/GCode.cpp` lines 2901–2909 remove an old destination, derive
`folder = file_path.parent_path()`, and call one
`boost::filesystem::create_directory(folder)` when the immediate parent is
absent. A successful creation logs

    [WARNING]: the parent path <parent> is not there, create it!

before the temporary file at lines 2911–2937 is opened. An existing parent
does not log this record.

After finalizing the stream at `GCode.cpp` line 3039, the printed-mass check
at lines 3059–3074 sets bit 11 (`1 << 11`) in
`gcode_result->gcode_check_result.error_code`. The printable-area checks use
the lower bits, including bit 2 (`4`) for G-code outside the printable area.
The stream is still renamed to the requested plate path at lines 3084–3101.

For the selected-plate and direct-STL CLI paths, `OrcaSlicer.cpp` lines
7184–7207 select the output path and inspect the result. Lines 7196–7205 log

    plate <n>: found gcode in unprintable area of <label> gcode_result->gcode_check_result.error_code = <code>

where `<label>` is `the printers!` when `(error_code & 0b11100) > 0` and
`multi extruder printers!` otherwise. The CLI then records
`CLI_GCODE_PATH_IN_UNPRINTABLE_AREA` and exits through `Utils.hpp` line 94
with return code −102, shell status 154. `OrcaSlicer.cpp` lines 487–494
print the error summary, lines 535–586 write the report in the output
directory with return code −102 and the message at line 242, and lines
6294 and 8127 supply the timing fields.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/processor/estimated_stats.rs`
lines 36–52 decide whether the estimated mass exceeds the limit.
`crates/ares-core/src/project_slice/gcode_emit/processor.rs` lines 254–267
combine the area and mass bits and return
`SliceError::ToolpathOutsidePrintableArea` with the retained G-code and
plate settings through
`crates/ares-core/src/project_slice/gcode_emit/retained_output.rs` lines
6–20.

`crates/ares-cli/src/failure/mapping.rs` lines 341–370 writes the retained
G-code directly with `fs::write` and then produces the return code −102
family report. On a write error it returns the legacy error instead of the
report. `crates/ares-cli/src/diagnostics.rs` has no
`ToolpathOutsidePrintableArea` arm in `project_slice_error`.

`crates/ares-cli/src/gcode_file_sink.rs` lines 44–62 already implement the
single-level creation and parent warning through `prepare_parent`.
`selected_failure` in `crates/ares-cli/src/failure/slicing.rs` passes the
output directory and diagnostic log to `project_slice_error`. The selected
saved-project route reaches that helper from `direct_project.rs`; the
all-plates route reaches `project_slice_error` from `slice_plates.rs`; and
direct STL currently calls it from `direct_stl/plates.rs` without the output
parent.

## Included behavior

- Positional saved-project slicing with `--slice 1 --outputdir out` and
  direct STL slicing with loaded presets, for a plate rejected with
  `ToolpathOutsidePrintableArea`.
- Create one missing immediate output parent before publishing the retained
  G-code, using the existing `prepare_parent` policy and parent warning
  through the invocation's `DiagnosticLog`. An existing parent produces no
  warning.
- Log the Native gcode-check record through the same `DiagnosticLog`, using
  the plate number, the bitmask-selected label, and the decimal error code.
  The parent warning, when present, precedes this record.
- Publish the complete retained `plate_<n>.gcode`, the report with return
  code −102 and the Native failure message, standard streams, and shell
  status 154 in the same output location as Native. An existing stale
  G-code or report is replaced.
- Keep the legacy `slice` subcommand path unchanged: it does not supply an
  invocation diagnostic log or output directory on this failure path.

## Deferred behavior

- Slicing without `--outputdir`, where Native emits the report and log in
  the working directory without publishing a plate G-code file.
- Combined `--slice ... --export-3mf ...`, including the failure status
  after a retained G-code error and the absence of an archive.
- Write-stage obstacles such as a blocked temporary name, missing
  grandparent, or a directory at the plate destination.

## Verification

Compare live Native CLI runs and Ares in both Official and Seeded reference
lanes. Use Native-resaved projects for a multi-extruder printed-mass failure
and a circular printable-area failure (`error_code = 4`), plus direct STL
input with loaded presets for the printed-mass failure. Run each case both
with an absent output directory and with an existing directory. Compare
exit status, standard output and error, the entire working-directory
inventory, exact log bytes, the report with only elapsed-time fields
normalized, and complete G-code with only the generator line normalized.
Retain the existing core printed-mass and retained-exit checks.
