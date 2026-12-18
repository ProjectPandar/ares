# Saved 3MF clone, filament-id, and skip-object gates

## Upstream behavior

The CLI validates `--clone-objects` and `--load-filament-ids` before reading
input files (`OrcaSlicer.cpp:1677-1706`). Each non-empty vector must have one
entry per input file, and must be paired with a non-empty `--load-filaments`
list:

- `clone_objects size {n} should be the same with input files size {m}`
- `clone_objects should be used with load_filaments together`
- `loaded_filament_ids size {n} should be the same with input files size {m}`
- `loaded_filament_ids should be used with load_filaments together`

These failures log the message at error level, record `CLI_INVALID_PARAMS`
(`-2`, exit `254`), and stop before model loading. `clone_objects` is checked
before `loaded_filament_ids`.

While loading the first input, a `.3mf` file is rejected when either vector is
non-empty (`OrcaSlicer.cpp:1742-1748`):

`can not load 3mf when set loaded_filament_ids or clone_objects`

The same `CLI_INVALID_PARAMS` record and exit apply.

`--skip-objects` builds a skip map keyed by the instance's loaded/identify ID
(`OrcaSlicer.cpp:1650-1666`). For each sliced plate, after the print-volume
state is classified (`OrcaSlicer.cpp:6562-6582`), matching instances are made
non-printable; only matches whose print-volume state is `Inside` increment the
skip count (`:6582-6610`). After the instance loop, if no printable instance
remains, the CLI logs:

`plate {plate}: Nothing to be sliced, after skipping {count} objects.`

and records `CLI_NO_SUITABLE_OBJECTS_AFTER_SKIP` (`-60`, exit `196`,
`OrcaSlicer.cpp:6659-6663`). Unmatched IDs leave the plate unchanged.

## Ares implementation boundary

1. `crates/ares-cli/src/direct_stl/{clone_objects,filament_ids,skip_objects}.rs`
   accept `.3mf` alongside `.stl` in route resolution, so saved 3MF inputs reach
   the CLI admission checks instead of a clap conflict.
2. `direct_stl::run` runs the clone and filament-id admission checks and logging
   before model loading, then applies the saved-3MF gate before entering the
   saved-project slice path. The existing direct-STL behavior is retained.
3. `SlicerContext` carries the CLI skip IDs into `ProjectInput::SavedCliBytes`
   and `ProjectInput::ReplacementCliBytes`; `PlateValidation` propagates them to
   `project_slice::state::apply_plate`.
4. `apply_plate` marks instances whose saved identify ID is in the skip list as
   non-printable, counts matching instances that are inside the build volume,
   and excludes matched instances from the partly-outside and triangle checks.
   When no inside non-skipped instance remains, it returns a
   `NoPrintableObjectsAfterSkip { skipped }` error.
5. `DiagnosticLog::project_slice_error` writes the upstream skip error line, and
   the failure mapping keeps the existing `-60`/plate-index report path. The
   direct-STL fresh-object skip path reports its inside-instance count through
   the same error payload.
6. Admission failures log through the CLI diagnostic log and return the
   existing invalid-parameter report; result reporting follows the output
   directory's existence as upstream `record_exit_reson` does.

## Parity coverage

The saved-project parity cases compare live Native and Ares behavior in both
lanes for:

- clone-object count mismatch and missing loaded filaments;
- clone-objects with loaded filaments reaching the saved-3MF gate;
- filament-id count mismatch, missing loaded filaments, and the saved-3MF gate;
- `--skip-objects` with an unmatched ID (slice continues) and with the saved
  identify ID (plate 1 empty after skipping one object).
