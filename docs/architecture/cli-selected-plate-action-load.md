# Selected plate limits model actions at load

## Decision

The CLI reads the first saved 3MF with `plate_to_slice` already known
(`OrcaSlicer.cpp:1758`). When `--slice N` is positive, the loader scopes the
model to that plate's objects before settings validation, transforms, or the
action loop. `--slice 0` loads all plates. Model actions therefore observe the
same scoped model.

Ares' `--info` and `--export-settings` actions read the admitted saved project
without `Project::prepare_import_scope`, so `--info --slice 1` printed every
plate and settings export did not validate or scope the selected plate.

The extra row `nozzle-reader-clearance/left.3mf --print-sequence "by object"
--slice 1 --export-stl` is caused by shared preparation: Native's sequential
print clearance check forces arrangement of the selected plate before the
action loop (`OrcaSlicer.cpp:5297-5343`), and the following STL export writes
the already-arranged model. Ares reloads the saved project inside the STL
export action, so it writes the unarranged positions. The STL export route is
already repaired on branch 589 (`export_stl/saved.rs` `prepare_import_scope`);
this slice leaves it untouched and records the shared-state cause.

## Ares boundary

Add `CliPresetProject::prepare_import_scope` (same seam as branch 589) and use
it in `cli_info` and `settings_export` after validating the signed plate
selection and before validation/transforms. Preserve the action selection in
the saved settings export path. Use the existing `Project::prepare_import_scope`
implementation for the loader scope and skipped-object id adjustment.

## Verification

Parity tests compare Native and Ares for `custom-gcode-overview/two-plates.3mf`
with `--info --slice 1`, `--info --slice 2`, `--info --slice 0`, and
`--export-settings` with the same three selections. The extra STL row cause
is documented for the shared-preparation slice.
