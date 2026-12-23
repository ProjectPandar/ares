# STL `--load-filament-ids` prime tower and arrangement

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

`OrcaSlicer.cpp:1674,1928-1937` records every positive `loaded_filament_ids`
entry for a fresh model in `used_filament_set`. The CLI global arrange loop
uses that set at `OrcaSlicer.cpp:5729-5812`:

- `from_project` is true when `used_filament_set` is empty. Then each plate's
  filament count comes from `PartPlate::get_extruders_under_cli(true, config)`
  and a tower is allowed only when `enable_prime_tower` is true and the print
  is not by-object (unless smooth timelapse needs it), with more than one
  filament or a smooth timelapse.
- When `used_filament_set` is non-empty (STL input with
  `--load-filament-ids`), every plate's filament count is
  `used_filament_set.size()` and the plate needs a tower whenever that count is
  positive.
- For a non-project input the loop seeds each existing plate's tower position
  from `WIPE_TOWER_DEFAULT_X_POS` / `WIPE_TOWER_DEFAULT_Y_POS` (165, 250), or
  `I3_WIPE_TOWER_DEFAULT_X_POS` / `I3_WIPE_TOWER_DEFAULT_Y_POS` (0, 250) on an
  I3 printer, clamped up to `WIPE_TOWER_MARGIN + tower_brim_width` (auto brim
  uses 8 mm). It writes that seed to `wipe_tower_x` / `wipe_tower_y`, calls
  `PartPlate::estimate_wipe_tower_polygon` with the used filament count, writes
  the fitted position back, and adds the resulting tower polygon to the fixed
  arrange items.
- `ArrangeJob` packs the objects around that fixed tower polygon, so the tower
  position and the object layout both follow the seed and used filament count.

Ares destination:

- `crates/ares-core/src/project/domain.rs` stores the CLI used-filament set on
  `Project`, populated from the positive `cli_filament_slot` of each imported
  STL in `project/domain/multipart/cli_stl.rs` and
  `project/domain/profile_input/stl.rs`, and preserved by
  `project/domain/multipart.rs::copy_stl_model`.
- `crates/ares-core/src/plater/arrange_job.rs` sends a CLI global arrange with
  a non-empty used-filament set, and a saved-project CLI arrange, through the
  CLI tower loop. Plain inputs without `--load-filament-ids` keep the existing
  `shown_towers` / `prepare_wipe_tower` path; GUI arrange uses that path too.
- `crates/ares-core/src/plater/arrange_job/wipe_tower.rs::cli_project_wipe_towers`
  implements the `used_filament_set` counts, tower eligibility, tower seed and
  `Towers::polygon` estimate. The seed reuses `tower_seed_position`.
- `crates/ares-core/src/plater/arrange_job/cli.rs` keeps the fitted tower
  position writeback for a plain input whose CLI used-filament set is non-empty;
  other plain inputs keep the existing slice-time fit path.

## Included and deferred

Included: CLI global arrange for STL inputs with `--load-filament-ids`,
including the used-filament tower size, seed position, fixed tower polygon and
resulting arrangement. Saved project CLI tower counting and positions remain
unchanged.

Deferred: GUI arrange behavior, clone/object-assembly tower rules, D1
`filament_dev_*` config expansion, and any changes to the footprint estimator.
