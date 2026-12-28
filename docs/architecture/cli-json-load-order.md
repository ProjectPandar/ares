# CLI JSON load order and settings composition

## Upstream boundary

- Input model loading and selected-plate import (`OrcaSlicer.cpp:1657-2024`,
  `Model.cpp:500-501`, `bbs_3mf.cpp:2202-2222,2503-2516`) runs before custom
  G-code and preset files. A selected plate whose object list is empty fails as
  `The supplied file couldn't be read because it's empty.` before
  `--load-settings` is opened (`2217-2264`).
- `--load-custom-gcodes` is parsed at `OrcaSlicer.cpp:2049-2080` (`ifs >> jj`,
  `CustomGCode::Info::from_json`) before preset files are read and before the
  slicing plate selector is validated (`:4945`, `:5291-5299`). A malformed
  custom-gcode file therefore wins over an invalid `--slice N` selection.
- `--load-settings` reads machine/process files at `OrcaSlicer.cpp:2205-2264`
  and applies only those kinds in the preset loop (`:2280-2335`); a
  `type:"filament"` file in that list is read/validated but its values are not
  applied (only `--load-filaments` fills filament slots).
- Project 3MF preset replacement keeps the process preset's variant metadata
  (`filament_self_index`, `filament_extruder_variant`) in the merged raw config
  when no filament slot is loaded; Load-settings does not run the final
  `filament_self_index` rebuild (`OrcaSlicer.cpp:3500-3850` only when filaments
  are loaded/refreshed). The typed `Print::apply` variant materialization then
  selects the filament variant columns from that merged layout.

## Ares changes

- `first_3mf::admit_direct` checks the selected plate import immediately after
  opening a saved 3MF, before preset preflight reads `--load-settings`.
- `direct_project::run` loads `--load-custom-gcodes` before `presets::load` and
  before `validate_plate_selection`, keyed by the requested plate selector.
- `project/domain/profile_input/overlay.rs` keeps a process-provided
  `filament_self_index` unless filament slots were actually loaded, instead of
  rebuilding it from the embedded filament layout.

## Included and deferred

Included: selected-import, custom-gcode and settings error precedence; process
variant metadata retention for `--load-settings` replacement; the
`type:"filament"` file in `--load-settings` remains validated/unused.

Deferred: the `print_extruder_variant` machine-switch precedence paths owned by
other slices; malformed settings root-list channel diagnostics.

## Verification

`crates/ares-cli/tests/orca_parity/cli_assemble/json_order.rs` compares the two
error-precedence cases and the process-variant G-code through both Native lanes.
