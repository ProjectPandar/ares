# Repetitions follow the loaded plate, and mixed-config load errors precede them

## Decision

`repetitions` is a transform option (`OrcaSlicer.cpp:4936-4959`). Native
rejects `--repetitions > 1` only when the loaded model has no selected plate:
`plate_to_slice == 0` (missing or `--slice 0`) or a selected plate beyond the
loaded plate count. A saved BBL-family 3MF keeps a positive `--slice N`;
fresh non-BBL models reset `plate_to_slice` to zero before the transform loop
(`OrcaSlicer.cpp:2042-2045`). The mixed-filament component range error is
raised while the project config is read, before the transform loop, so it
precedes the repetitions refusal.

Ares masked `args.selection` inside `--info` and `--export-settings`, so
`repetitions::admit` saw no selected plate and returned 254 on a valid saved
plate. Its all-plates slicing path also rejected repetitions before the
loaded mixed-filament validation, turning Native's 238 load error into 254.

## Ares boundary

Record the loader's effective `plate_to_slice` on `DirectSliceArgs` after the
shared admission step: a positive selection only survives for a loaded
BBL-family saved project; direct and plain inputs resolve to zero. Make
`direct_stl/repetitions.rs::admit` refuse only when `repetitions > 1` and that
effective plate is zero. Keep the selected-plate export/slice paths using the
same effective plate, so `--slice 1 --repetitions 3` with info, settings, or
STL export on a saved project runs, while `--slice 0` or a direct STL still
refuses.

`--slice 0 --repetitions 2` is refused inside the core load
(`ProjectInput::admit_repetitions`), after the preset, compatibility, mixed-
filament and value checks and the downward check and before the transforms, as
in `OrcaSlicer.cpp:2280-4283,4723-4949`. Every earlier refusal of `--slice 0`
therefore keeps its own code, log lines and compatible-machine lists.

## Verification

Parity tests cover `custom-gcode-overview/two-plates.3mf` with
`--slice 1 --repetitions 3` for `--info`, `--export-settings`, and
`--export-stl`, `--slice 0 --repetitions 3` controls, direct STL and plain
3MF refusal controls, and
`belt-placement/mixed-range-standard.3mf --slice 0 --repetitions 2` (238).
