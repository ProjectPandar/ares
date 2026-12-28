# Saved STL Export Arrange and Plate Errors Match Native

## Upstream Boundary

- `OrcaSlicer.cpp:5544-5550`, `:6029-6031`: a failed plate arrangement records `CLI_OBJECT_ARRANGE_FAILED` (`-21`) and exits before any STL export runs.
- `OrcaSlicer.cpp:5291-5295`: a selected saved plate outside `1..=plate_count`, or a negative selector, records `CLI_INVALID_PARAMS` (`-2`) before arranging or exporting.
- `OrcaSlicer.cpp:6398-6412`, `:8332-8378`: `--export-stl` and `--export-stls` export the current objects; for a non-printable-only plate the arrangement leaves the selected set empty, the export action still succeeds, and a following `--slice 1` reaches the volume gate (`:6560-6573`) which reports `CLI_NO_SUITABLE_OBJECTS` (`-50`) with the arranged-without-rotations reason on stderr.
- `OrcaSlicer.cpp:6030`, `:6572`: the selected-plate arrange failure is `-21` with `An error occurred when auto-arranging object(s).` in `result.json`, not a model-read failure; an empty selected object list is not an arrange failure.
- `OrcaSlicer.cpp:3005`, `:6928-6932`: `sliced_info.upward_machines` is captured after project compatibility, and the report's `layer_height`, `wall_loops` and `sparse_infill_density` are copied from the global print config only after the volume/triangle checks; earlier arrange and volume-gate failures report zeros, while post-apply failures such as the empty-plate check keep the real config values.

## Rust Destination

- `crates/ares-cli/src/export_stl.rs`: saved-project export errors from arrange and plate selection map through `slice_error_to_failure` (`AssemblyArrangeFailed` -> `-21`, `InvalidPlateSelection`/`MissingProjectPlate` -> `-2`, empty/volume/partly-outsider errors -> their `-50` family) and `EmptySelectedPlate` maps through `empty_selected_import` (`-6`), instead of the generic `StlExportFailure::Input` model-read mapping.
- `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs`: an empty selected list on the chosen plate is arranged as a no-op and finalized, leaving the volume gate to reject slicing with the arranged-without-rotations reason and letting `--export-stl` write the model when it precedes `--slice`.
- `crates/ares-cli/src/export_stl/saved.rs`: saved-export arrange and plate failures attach the project's upward-compatible machine report before returning the mapped failure.
- `crates/ares-core/src/project_slice/state/report.rs` / `state/validation.rs` / `profile_entry.rs` / `load_stages.rs`: fill the report config fields at the post-volume-check callback (`OrcaSlicer.cpp:6928-6932`), and remove the CLI's early fill so pre-apply arrange/volume failures keep zero config fields.

## Included Behavior

- `--export-stl` or `--export-stls out` in front of or behind `--slice 1` with `--scale 40 --arrange 1` on the three saved projects exits 235 with `run found error, return -21, exit...`, empty stderr, only the written report, and the native `result.json` error string and `upward_compatible_machine` list.
- `--export-stl` with `--slice 5` or `--slice -1` stays `-2`; `--slice 1` with `--repetitions 3`, `--skip-objects 99999`, `--scale 40`, or `--scale 40 --arrange 1` matches native in both action orders.
- A plate whose only instance has `printable="0"` with `--arrange 1`: export-only succeeds and writes the STL; export in front of `--slice 1` writes the STL and then exits 206 `-50` with the arranged-without-rotations stderr reason; slice in front of export exits 206 `-50` with the same stderr and no STL.

## Deferred Behavior

- `--export-stl --slice 0 --repetitions 3` with the export action in front still leaves the STL written before `--slice 0` rejects with `-2`; withholding artifacts from an action in front of `--slice` belongs to W12 / TODO 622 (`dispatch.rs::run_actions`, intentionally untouched).
