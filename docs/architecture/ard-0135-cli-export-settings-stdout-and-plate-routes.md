# ARD-0135: CLI stdout settings conflicts and out-of-range plate selectors

## Decision

`--export-settings -` refuses every transform in argv order, including
`--orient`, `--ensure-on-bed`, `--assemble`, and the saved-project transforms;
the first transform present decides the error name. Scale validation for
direct STL runs happens before actions, so non-positive or non-finite
`--scale` exits with `CLI_INVALID_PARAMS` (254) and writes the standard
failure result instead of leaking a core error.

A `--slice N` selection above the plate count is validated only by the saved
project path when it is the single input. With several inputs, `--export-stl`
exports the merged models without rejecting the selector, and the slice
action skips the non-existent plate while still reporting the selected index.
`--skip-objects` has no upfront clap route rejection; missing or swallowed
inputs reach the normal missing-input failure (253).

## Upstream

- `OrcaSlicer.cpp:1453-1467`: action conflicts with `--export-settings -` are
  checked in command-line order.
- `OrcaSlicer.cpp:5143-5148`: non-positive `--scale` is `CLI_INVALID_PARAMS`.
- `OrcaSlicer.cpp:6380-6510`: export actions run before the slice loop and the
  loop only processes matching plates.

## Scope

`dispatch/preflight.rs` checks all transform flags with their argv positions;
`ActionOrder` records option positions. `export_stl/saved.rs` and
`project_slice/cli_stl.rs` skip saved-plate selector validation when another
input follows. `direct_stl/skip_objects.rs` drops the clap conflict.
