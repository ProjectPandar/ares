# STL Export Repetition, Plate Arrangement, Failure Report and Empty Options

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:4938-4958`: `--repetitions` sets `duplicate_count = repetitions_count - 1` for a selected plate.
- `OrcaSlicer/src/OrcaSlicer.cpp:5313-5326`: any `duplicate_count > 0` forces arrangement of the selected plate; `:5676-5677` duplicates that plate's instances with `PartPlate::duplicate_all_instance` (`PartPlate.cpp:4785-4849`).
- `OrcaSlicer/src/OrcaSlicer.cpp:5332-5341,5640-5688`: a selected plate (`--slice N`) is arranged in its own plate frame, including forced `--arrange 1`; `:6398-6411` exports every object in the resulting model.
- `OrcaSlicer/src/OrcaSlicer.cpp:535-569`: `record_exit_reson` writes `layer_height`, `wall_loops`, `sparse_infill_density`, `sliced_plates`, `warnings` from the accumulated `sliced_info` even when a later export action fails.
- `OrcaSlicer/src/OrcaSlicer.cpp:8480-8496,8353-8356`: selected-plate export names follow the duplicated object names (`name_1`, ...); an empty `--outputdir` or `--export-stls` value is a present empty value, not a missing argument (`:8221-8226`).

## Rust Destination

- `crates/ares-core/src/project/export_stl.rs`: add plate/repetition/skip fields to `SavedStlExportOptions`; keep defaults for existing callers.
- `crates/ares-core/src/project/export_stl/geometry/saved.rs`: for a selected saved plate use `plater::arrange_cli_project_plate` with the selected plate, repetition copies and force flag, matching the slice path; keep whole-project arrange for unselected exports.
- `crates/ares-cli/src/export_stl.rs`, `crates/ares-cli/src/export_stl/validate.rs`, `crates/ares-cli/src/export_stl/saved.rs`: carry `repetitions` and `skip_objects` into saved export options and pass the validated selected plate.
- `crates/ares-cli/src/failure/slicedata.rs`, `crates/ares-cli/src/dispatch.rs`: attach the successful slice outcome (`SliceOutcome`) to an STL export failure that follows a slice, preserving its metrics and completed plates in `result.json`.
- `crates/ares-cli/src/args.rs`, `crates/ares-cli/src/args/slice_args.rs`: accept empty values for `--outputdir` and `--export-stls` with `OsStringValueParser::new().map(PathBuf::from)`, as already done for `--datadir`.

## Included Behavior

- `--repetitions 2 --slice N --export-stl` (either action order) writes the original and duplicated object STLs at the selected plate's arranged positions with Native's `obj_2_<name>_1.stl` filenames.
- `--arrange 1 --slice 2 --export-stl` and `--export-stls` arrange the selected plate in its own plate frame.
- A failed STL export after a successful slice keeps the slice's `layer_height`, `wall_loops`, `sparse_infill_density`, `sliced_plates` and `warnings` in `result.json`.
- `--outputdir ""` and `--export-stls ""` are accepted and resolve output paths like Native.

## Deferred Behavior

- Non-selected (whole-project) exported arrangement keeps its existing path.
- Unsupported options and output folder permission failures keep their existing behavior.
