# CLI write-stage slicing failure log record

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) writes the
caught-exception record once per failed plate in the catch blocks at
`src/OrcaSlicer.cpp:7274-7286`. `Slic3r::SlicingErrors` logs
`found slicing or export error for partplate N: <message>` and
`std::exception` logs `found slicing or export error for partplate N`,
followed by `ex.what()` on stderr and the `CLI_SLICING_ERROR` (`-100`)
report. Export-stage exceptions thrown by `GCode::do_export`
(`src/libslic3r/GCode.cpp:2901-2965`, `3084-3101`) propagate through
`Print::export_gcode` (`src/libslic3r/Print.cpp:3980-4017`) to that same
catch block. The write stage does not add another catch-line record.

## Ares boundary

`crates/ares-cli/src/diagnostics.rs::project_slice_error` is the shared
boundary that writes the per-plate catch line for `SliceError::Slicing`
and `SliceError::FilamentHeadGrouping` (`src/OrcaSlicer.cpp:7280-7285`).
`crates/ares-cli/src/gcode_file_sink.rs::export_error` converts an
`io::Error` from G-code writing into `SliceError::Slicing`; it does not
write the catch line itself.

Selected saved routes (`crates/ares-cli/src/direct_project.rs` and the
selected single-plate branch in `crates/ares-cli/src/export_3mf/saved.rs`)
already pass the returned error through
`crates/ares-cli/src/failure/slicing.rs::selected_failure`, which calls
`project_slice_error`. Loose G-code export paths that map the write error
without calling `selected_failure` (`crates/ares-cli/src/export_3mf/plain.rs`,
`crates/ares-cli/src/export_3mf/stl.rs`, and the all-plates loose callback in
`crates/ares-cli/src/export_3mf/saved.rs`) call
`project_slice_error(None, plate, &error)` before returning the error.

## Verification

Compare the successful-slice write obstacles
(`out/plate_1.gcode.tmp` directory, missing output grandfather, and
`out/plate_1.gcode` directory) against Native in both lanes, checking exact
`00000.log` bytes: the blocked temporary case records the
`GCode.cpp:2919` export detail followed by a single catch line, while the
other two record only the single catch line. Keep the slicing refusal
records from `project_slice_error` unchanged.
