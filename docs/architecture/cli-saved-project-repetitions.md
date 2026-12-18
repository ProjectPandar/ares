# Saved 3MF CLI repetitions

## Upstream behavior

`--repetitions` is processed in the CLI action loop (`OrcaSlicer.cpp:4936-4958`
at v2.5.0-beta `345efec64`). Counts `<= 1` emit an info-level
`invalid repetitions value {n}, just skip` and leave single-copy slicing.
For active counts:

- `--slice 0` fails with `Invalid params: can not set repetitions when slice all.`
  and records `CLI_INVALID_PARAMS` (`-2`, exit `254`);
- `plate_to_slice > partplate_list.get_plate_count()` fails with
  `Invalid params:invalid plate {plate} to slice, total {count}` and the same
  exit;
- otherwise `duplicate_count = repetitions_count - 1`, and a selected plate
  with `duplicate_count > 0` forces arrangement (`OrcaSlicer.cpp:5290-5342`).

`PartPlate::duplicate_all_instance` (`PartPlate.cpp:4760-4860`) copies every
instance in the selected plate's `obj_to_instance_set` in sorted
`(object, instance)` order `dup_count` times through `Model::add_object`. Each
clone is named `<source>_<copy>` with the copy index starting at 1. With
`--skip-objects`, a matching instance is made non-printable and is not
duplicated. After duplication, every printable instance on the plate receives a
fresh loaded/identify id, advancing past ids named in the skip map. Arrangement
packs the original and cloned instances together. A successful final
`duplicate_count > 0` writes `"sliced_count": "<duplicate_count+1>"` into
`result.json` (`OrcaSlicer.cpp:8130-8132`).

When a skipped instance was the only printable object, arrangement still runs
with rotations disabled (`arranged_without_rotations`), moves the unprintable
instance off the bed, and the print-volume gate reports the empty-volume
reason (`-50`, exit `206`).

## Ares implementation boundary

1. Route resolution in `direct_stl::repetitions` accepts `.3mf` alongside
   `.stl`; direct-STL admission behavior is unchanged.
2. `SlicerContext` carries the normalized repetition count into
   `ProjectInput::{SavedCliBytes,ReplacementCliBytes}` and `PlateValidation`.
3. The all-plates CLI route rejects active repetitions after vendor diagnostics
   with the upstream log line and invalid-parameter report. The selected-plate
   route uses the repetition-specific invalid-plate diagnostic when the saved
   plate selector exceeds the plate count.
4. `project_slice::state::placement` forces arrangement for active repetitions
   and passes the duplicate count and skip ids into the selected-plate arrange
   path. `Project::duplicate_plate_instances` performs the sorted per-instance
   duplication, skip exclusions, name suffixes, fresh identify ids, and
   selected-plate membership rewrite before the arrange session.
5. `ProjectSliceState` reports `sliced_count` through
   `PlateValidation`/`ReportConfig` into `SlicedPlate`, and `result_json`
   serializes it as a string when present.
6. The existing volume gate, skip check, and `arranged_without_rotations`
   reporting provide the `--skip-objects` interaction without a new exit-code
   family.

## Parity coverage

Both parity lanes compare live Native and Ares behavior for:

- no-op counts `0`, `1`, and `-1` on a saved 3MF;
- active counts `2` and `3` on a single saved plate and `2` on the second plate
  of a two-plate project;
- active repetitions with `--slice 0` and out-of-range plate selectors,
  including exact error logs and result reports;
- active repetitions with unmatched and matching `--skip-objects` ids.
