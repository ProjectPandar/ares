# Mixed-filament CLI validation gates

Upstream boundary: `OrcaSlicer.cpp` only (not `Print::validate`).

## No-own-slot gate

- Upstream: immediately after `m_print_config.normalize_fdm()` (`:4226`) and
  before `resize_mixed_filament_metadata` (`:4243-4244`), the CLI rejects any
  `filament_is_mixed[slot]` true for `slot >= filament_count`:
  `OrcaSlicer.cpp:4229-4240`. It records `CLI_MIXED_FILAMENT_INVALID` (`-69`,
  `Utils.hpp:90`) at plate index `0` with the family message
  `OrcaSlicer.cpp:239`, then exits (`record_exit_reson` writes `result.json`;
  `flush_and_exit` writes `run found error, return -69, exit...`).
- Ares destination: `crates/ares-cli/src/first_3mf.rs` is the single CLI
  admission step for a saved first 3MF, called once from `main` for direct
  actions and the `slice` subcommand and from `resident_slice`. It reads the
  first positional 3MF once and returns an `Admission` holding the opened
  `CliPresetProject` together with its bytes (`CliPresetProject` owns
  `Arc<Vec<u8>>` through `open_3mf`); routes take that project instead of
  reopening the archive (`main`/`slice_command`, `direct_project`,
  `slice_plates/admission`, `cli_info::info_text`, `settings_export`,
  `export_3mf/plain`, `export_stl` without replacement presets, `inspect_load`
  for saved projects, and the resident session's first slice). The step runs
  the version check, the normative `post_process` check
  (`OrcaSlicer.cpp:1800-1809`), emits the `inherits_group` warning from the
  embedded pre-padding lengths (`:1849-1859`), then runs the mixed-slot gate
  (`:4229-4240`) before any transform, preset action or plate selection. On a
  gate error it computes `upward_compatible_machine` (`:3005`) and maps the
  -69 report with the route-independent output-directory `result.json`. The
  resident session maps its refusal without a `result.json`
  (`CliFailure::report_without_result`), matching its pre-admission behavior.
  The per-route warning and gate calls are removed; the direct-STL load-settings
  gate stays separate because that path has no saved first 3MF
  (`project/domain/profile_input/stl_settings.rs`).
- Routes that keep their own loader because their semantics differ from the
  CLI `Reset`-default `LoadedProfileProject::open`: saved `--export-3mf`
  (`CliUnsliced3mf`/`CliSavedSlicedProject` also carry the untouched
  `ProjectArchive` and use `open_for_export` / `Preserve` connection-field
  behavior), multi-input direct slicing (`CliModel::plain_3mf_selected` ->
  `load_project_for_profiles` with no retained defaults), and
  `--export-stl(s)` with replacement presets (`open_for_export`). They reuse
  only where the project config is identical (plain 3MF, no-preset saved STL
  export via `export_saved_stl_project_from_project`).
- Core library CLI slice entry points (`slice_cli_project_plates` and its
  streaming/validated siblings) bypass the CLI binary; `state.rs::load_project_source`
  keeps the same shared `project::check_mixed_load` predicate after the upward
  snapshot and before loaded config validation (`:4277`), using the embedded
  lengths captured before padding (`project::embedded_mixed_metadata`).
  `filament_is_mixed` lists longer than that original count are kept by
  `initialize_cli_loaded_project_config` until the gate reads them. Core
  `slice_project*` APIs keep `cli_mixed_filament_checks=false`.
- Pure predicate: `filament_mixer::first_mixed_slot_without_own_filament`
  (`/index` zero-based, first `is_mixed[i]` for `i >= filament_count`).

## Per-plate component type gate

- Upstream: inside the plate loop after the build-volume/triangle checks and
  the TPU check (`OrcaSlicer.cpp:6680-6721`). The TPU status call is always
  true in this tree (`src/slic3r/GUI/PartPlate.cpp:3702-3706`), so a plate with
  two TPU filaments and a broken mixed slot reaches the mixed gate and exits
  `-69`; Ares adds no TPU gate. The gate builds `physical_types` over
  `num_physical = filament_count - count(is_mixed true)` using
  `DynamicPrintConfig::get_filament_type` (`PrintConfig.cpp:10696-10768`:
  support `PLA`/`PA` remaps to `PLA-S`/`PA-S`; empty becomes `PLA` at
  `OrcaSlicer.cpp:6708-6710`), calls
  `check_mixed_filament_type_consistency(is_mixed, components, physical_types)`
  (`FilamentMixer.cpp:584-613`), and errors on the first zero-based mismatched
  slot present in `part_plate->get_extruders_under_cli(true, config, false)`
  (`OrcaSlicer.cpp:6712-6720`). `false` keeps mixed slots unexpanded in
  `plate_slots`.
- Pure function destination:
  `crates/ares-core/src/filament_mixer/mod.rs::check_mixed_filament_type_consistency`
  returning zero-based slot indices. Details kept from `FilamentMixer.cpp`:
  non-mixed slots skipped; missing/empty component strings skipped; fewer
  than two parsed components skipped; component `0` (deleted sentinel) and
  components out of `filament_types` range skipped; all remaining types must
  equal the first reference type.
- Plate slots destination: `state/manual_filament.rs::used_slots(project)`,
  the unexpanded sibling of the existing `used_filaments` (same
  `PartPlate::get_extruders_under_cli` inputs: printable object volumes,
  layer-range extruders, support/interface, six region selectors, plate
  tool-change custom g-code; sorted and deduplicated before mixed expansion).
  `used_filaments` keeps expanding from `used_slots`.
- Ares check destination: `state/mixed_filament.rs::check_plate` called from
  `state.rs::apply_plate` after the build-volume/triangle checks and before
  `manual_filament::check`, matching the upstream order at
  `OrcaSlicer.cpp:6562-6721` (volume/triangle/nothing-to-slice first, TPU
  check always true, mixed type gate at `:6680-6721`, then automatic/manual
  map checks at `:6724-6907`). It runs before the resolved-config /
  `Print::validate` stage, so the all-plate precheck (`--slice 0`) rejects a
  broken second plate before any `plate_1.gcode` is published, matching Native
  `OrcaSlicer.cpp:7054,7289-7290`.
- Error/CLI mapping: `SliceError::MixedFilamentInvalid { plate_index }`;
  `failure/mapping.rs` maps it to `-69` with the `cli_errors` string from
  `OrcaSlicer.cpp:239` and `plate_index` from the error (0 for the load gate,
  selected plate id for the plate gate). The `inherits_group` size warning
  (`OrcaSlicer.cpp:1854`) is independent of the gate and is emitted once from
  `first_3mf` whenever the embedded group length differs from
  `filament_count + 2`, including successful slices, exports and `--info`;
  the error carries only its code and plate.

## CLI-only boundary

Ares adds `ProjectSource::cli_mixed_filament_checks` / `PlateValidation::cli_mixed_filament_checks`
(default false). It is true only on CLI entry points (`slice_cli_project_plates`,
`slice_saved_archive_plates`/CLI profile assembly routes, CLI loaded-settings
slices); `slice_project`/`slice_project_plate*` core APIs keep slicing these
projects. No rule is added to `print::validate`.

## Included / deferred

- Included: both CLI gates, exact `-69` family fields, stdout/stderr,
  result.json and output-directory inventory; clean and warning no-own-slot,
  type mismatch and matching/unused controls, second-plate failure on
  `--slice 0`, two-TPU-plus-mixed ordering, mixed-before-manual map ordering,
  the independent `inherits_group` warning on successful loads, the shared
  saved-first-3MF CLI admission across direct slice/export-3mf/export-settings/
  export-stl(s)/info/multi-input routes and normative post_process ordering,
  single-open saved-first-3MF CLI admission in the shared `Admission` step,
  no-file resident refusals, and direct-STL load-route gate parity.
- Deferred: `check_mixed_filament_integrity` and delete-remap helpers (separate
  mixed row).
