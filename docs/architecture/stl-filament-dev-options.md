# CLI STL `filament_dev_*` options

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

`PrintConfig.cpp:11430-11443` (`set_filament_dev_options`) rebuilds each
`filament_dev_*` option as one vector entry per filament slot whenever any
loaded filament configuration contains that key. A filament without the key
contributes the option's default value, and an empty source option contributes
nothing. `OrcaSlicer.cpp:3815-3834` applies this after CLI filament slots are
merged: when every slot has a configuration, or when a project does not already
own the key, the result is written to the effective config. For fresh STL input
with `--load-filaments`, the eight keys are therefore emitted once per loaded
filament (the string key as one empty token per filament, the float keys as one
default zero per filament), not once for the whole config.

Ares destination:

- `crates/ares-core/src/profiles/catalog/cli_slots.rs` merges the loaded CLI
  filament slots for fresh STL input. `merge_sparse` skips `filament_dev_*` in
  its per-slot merge and `merge_dense_variants` splices only variant options;
  both must call `profiles::set_filament_dev_options` with the loaded slot
  configs (and `None` for absent sparse slots) after the slot merge.
- `crates/ares-core/src/profiles/project_refresh/filament.rs::set_filament_dev_options`
  is the existing port of `PrintConfig.cpp:11430-11443`; it already decodes the
  scalar/vector wire values and appends the default for a missing slot.
- `crates/ares-core/src/project/domain/profile_input/stl_settings.rs` consumes
  the resulting raw config and typed filament settings, so both the G-code
  config block and the settings export see the per-slot values.

## Included and deferred

Included: the eight `filament_dev_*` keys for fresh CLI STL input with loaded
filaments, on both the all-slots-loaded and sparse-slot paths. Deferred: saved
3MF refresh behavior, `filament_ids` handling, and any other filament option.

## Verification

The Native-backed parity test `stl_filament_dev_options_match_native` uses the
fresh STL fixture `tests/parity/stl-filament-dev-options/` with two loaded
filaments and compares the complete config block, including the
`filament_dev_*` lines.
