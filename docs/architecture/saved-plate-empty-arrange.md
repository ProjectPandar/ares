# Empty Selected-Plate Arrange Provenance

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:5815-5850`: The selected-plate arrange loop classifies every loaded instance into `selected`, `unselected`, or `unprintable`; an empty `selected` list is not an error and the loop still completes.
- `OrcaSlicer/src/OrcaSlicer.cpp:6009-6013`: Runs `arrangement::arrange` for `selected` and `unprintable`, then records `arranged_without_rotations |= !arrange_cfg.allow_rotations` unconditionally.
- `OrcaSlicer/src/OrcaSlicer.cpp:6560-6573`: Only when `model.update_print_volume_state(build_volume)` returns zero does slicing reject the plate with `CLI_NO_SUITABLE_OBJECTS`; `arranged_without_rotations` selects the unrotated reason and its `plate N:` stderr line, otherwise the generic reason is used without stderr.

## Rust Destination Boundary

- `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs:51-57`: Remove the early `NoSuitableObjects` return for an empty non-duplicate `selected` list so the selected-plate arrange still runs its unprintable/tower/exclusion passes and finalizes.
- `crates/ares-core/src/plater/arrange_job/prepare.rs:132-140`: The existing empty-plate guard leaves `Prepared` empty; `arrange_cli_project_plate` continues to report `arranged = true`.
- `crates/ares-core/src/project_slice/state/placement.rs:105-125`: `arranged && !allow_rotations` carries the provenance into `PlateValidation::arranged_without_rotations`.
- `crates/ares-core/src/project_slice/state/print_volume.rs:257-270`: The volume gate chooses `EmptyVolumeAfterUnrotatedArrange` versus `EmptyVolumeBeforeApply`; `crates/ares-cli/src/failure/mapping.rs:176-195` and `failure/slicing.rs:42-55` emit the matching result reason and stderr prefix.

## Included Behavior

- Empty-selected saved-plate arrange completes; `--allow-rotations=0` or omitted reports the unrotated reason and `plate N:` stderr, while `--allow-rotations=1`/bare and `--arrange 0` keep the generic reason and empty stderr.
- By-object/plate-sequence settings, repetitions, and the existing empty imported-model error for an empty plate record keep their upstream outcomes; `--repetitions` on an empty imported plate still fails at the import boundary.

## Deferred Adjacent Behavior

- Report metadata values on empty or later-refused prints are handled in `empty-print-result-settings.md`.
