# Estimated prime-tower validation expands mixed filament slots

## Upstream boundary

- `OrcaSlicer/src/libslic3r/Print.cpp:1667` (`layered_print_cleareance_valid`):
  calls `print.wipe_tower_data(filaments_count)` to size the pre-generation
  prime tower before validating that it fits inside the printable area.
- `OrcaSlicer/src/libslic3r/Print.cpp:5211-5234` (`Print::wipe_tower_data`):
  passes `m_config` (the full `PrintConfig`, including `filament_is_mixed` and
  `filament_mixed_components`) and `this->extruders(true)` to
  `estimate_wipe_tower_footprint` (`GCode/WipeTowerEstimate.cpp:86-245`), which
  expands virtual mixed slots to their underlying physical filament slots before
  counting `filaments_cnt`.
- `OrcaSlicer/src/OrcaSlicer.cpp:6497` (`CLI::run`): clamps `wipe_tower_x/y`
  with `PartPlate::estimate_wipe_tower_polygon` using the same expanded
  physical filament count.

## Rust boundary

- `crates/ares-core/src/print/validate/estimated_tower.rs` (`validate`): builds
  `DynamicPrintConfig::new(settings)` without injecting the raw-only keys
  `filament_is_mixed` and `filament_mixed_components` from
  `project.documents().project_settings_raw`. Unlike
  `plater/slice_tower_fit.rs:112-120`, `estimate_footprint` therefore sees
  `has_any_mixed_filament == false`, counts unexpanded logical slots (e.g.
  `{0, 1, 2}` = 3 instead of `{0, 1}` = 2), overestimates the tower depth, and
  falsely rejects a valid position that `fit_slice_wipe_tower` just accepted
  with `Prime tower is partially outside the printable area`.
- Fix: inject `filament_is_mixed` and `filament_mixed_components` from
  `project.documents().project_settings_raw` into `config` inside
  `print/validate/estimated_tower.rs` before calling `estimate_footprint`.

## Included and deferred

- Included: injecting `filament_is_mixed` and `filament_mixed_components` into
  the `DynamicPrintConfig` built in `print/validate/estimated_tower.rs` so
  validation sizes the estimated prime tower identically to
  `Print::wipe_tower_data` and `fit_slice_wipe_tower`.
- Deferred: sharing the helper with `plater/slice_tower_fit.rs` (owned by
  another active change); no changes to `plater/slice_tower_fit.rs`.
