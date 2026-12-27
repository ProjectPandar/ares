# Slice failure output-parent creation depends on export start

## Upstream boundary

`OrcaSlicer/src/libslic3r/GCode.cpp:2905-2910` creates the missing immediate
G-code output parent inside `GCode::do_export`, after `Print::process()` has
completed and before `_do_export` opens the temporary file. Errors raised in
`Print::process()` therefore leave no output directory and no `result.json`:

- `Print.cpp:5644` prime-tower exclusion clearance;
- `Print.cpp:1581` compacted-tower clearance;
- `Print.cpp:3625` / `BeltPurge.cpp:169` empty print;
- `PrintObjectSlice.cpp:959` no layers detected.

Errors raised inside `GCode::do_export` or later export stages have already
created the parent (and logged the Native parent warning), or, when the parent
is a missing grandparent such as `--outputdir a/b`, fail in
`fs::create_directory` with the Boost filesystem error and leave no directory
or report. Those include the label-ID error (`GCode.cpp:4680-4682`), flush
matrix size (`GCode.cpp:8297`), `GCode: very low z`
(`GCode.cpp:10097,10305`), and template/model checks inside `_do_export`.

## Ares destination boundary

`SliceError::Slicing` carries `export_started: bool`, set by the code that
constructs each error: true for errors whose upstream origin is inside
`GCode::do_export` (`options/config_export/writer.rs`, label-mask encoders,
small-area flow parsing, `orchestration_finish.rs`, retained-G-code/sink write
errors, and tool-ordering errors that only run in export for by-object prints
without a wipe tower); false for errors originating before export
(`load_stages.rs` no-layers, `wipe_tower/geometry/bottom.rs` tower clearance,
`compacted_tower/actual.rs`, `empty_print_error`).

The CLI checks this field, never the error message text. Only an
`export_started` slicing failure calls `gcode_file_sink::prepare_parent`; a
one-level missing parent is created and the Native parent warning recorded,
while a failed `create_directory` (missing grandparent) replaces the error
text with the Native Boost filesystem message and leaves no output directory
or report. A process-stage slicing failure does not touch the output directory
or write `result.json`.

## Included and deferred

Included: label witness and two `process()` witnesses with absent one-level
and two-level output directories; selected saved-project and direct-STL
slicing failure routes; exact Native stderr/log/result comparison.

Deferred: successful export output-directory creation remains the existing
lazy first-write policy; unrelated Boost filesystem wording on successful
export paths is unchanged.
