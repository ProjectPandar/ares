# Malformed single 3MF model-load failure at selector 0

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the
positional input loop reads a `.3mf` inside the try block at
`src/OrcaSlicer.cpp:1734-1758`; a first-file 3MF uses
`LoadModel | LoadConfig | AddDefaultInstances | LoadAuxiliary`
(`:1742-1750`). `Model::read_from_file` throws
`"Loading of a model file failed."` (`src/libslic3r/Model.cpp:495`) for a
truncated or incomplete archive/model; the catch at
`src/OrcaSlicer.cpp:1999-2002` prints `<input>: <what>` to stderr, records
`CLI_DATA_FILE_ERROR` with the message at `:200`, and exits with
`CLI_DATA_FILE_ERROR` (`-6`, `src/libslic3r/Utils.hpp:48`). The selector does
not change this load step: `--slice 0` and `--slice 1` both report exit 250,
report `return_code=-6`, `plate_index=0`, and the model-file message
`"The input model file to the slicer can not be parsed."`.

## Rust boundary

On the positional route, `crates/ares-cli/src/direct_project.rs:91-133`
routes selector 0 to `slice_plates::run`; positive selectors use
`CliFailure::positional_project_load_error` at `:135-143`. In
`crates/ares-cli/src/slice_plates.rs:34-43`, selector 0 currently maps
`CliPresetProject::open` errors through `slice_error_to_failure`, whose
`SliceError::ModelRead` arm in `crates/ares-cli/src/failure/mapping.rs:375-379`
falls through to `CliFailure::Legacy` (exit 1, Rust `Error:` stderr, no
report). Route selector-0 model-read load errors through the same
`CliFailure::positional_project_load_error` / `invalid_model_input` path as
selector 1, producing the `-6` report and stderr; other `slice_plates` errors
stay on `slice_error_to_failure`. Positive-selector malformed 3MF controls,
valid selector-0 stock presets, and malformed multi-file/OBJ inputs remain
unchanged.

## Checks

Use live Native and Ares slices with tracked Native-resaved 3MF inputs and
E3 stock profile files from the pinned OrcaSlicer resources. Cover
`model-load/truncated.3mf` and `model-load/incomplete-model.3mf` at selector
0 (exit 250, report −6, `plate_index` 0, exact stderr and no G-code), plus
`truncated.3mf` at selector 1 as a control. Compare exit status, streams,
output inventory, the Linux report with elapsed times normalized, and ordered
G-code with the generator line normalized in both official and seeded
profiles, plus the extended selector census in both profiles.
