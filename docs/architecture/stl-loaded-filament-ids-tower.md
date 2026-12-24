# STL `--load-filament-ids` prime tower and arrangement

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

`OrcaSlicer.cpp:1674` declares the empty `used_filament_set`; it is filled only
at `OrcaSlicer.cpp:1936` from each positive `loaded_filament_ids` entry for a
non-BBL-3MF input, in the `else` branch of the BBL-3MF test at
`OrcaSlicer.cpp:1925-1937` (STL, OBJ, AMF, DRC and plain 3MF all count). The
CLI global arrange loop uses that set at `OrcaSlicer.cpp:5729-5812`:

- `from_project` is true when `used_filament_set` is empty. Then each plate's
  filament count comes from `PartPlate::get_extruders_under_cli(true, config)`
  and a tower is allowed only when `enable_prime_tower` is true and the print
  is not by-object (unless smooth timelapse needs it), with more than one
  filament or a smooth timelapse.
- When `used_filament_set` is non-empty (STL input with
  `--load-filament-ids`), every plate's filament count is
  `used_filament_set.size()` and the plate needs a tower whenever that count is
  positive.
- For a non-project input the loop creates `wt_x_opt` / `wt_y_opt` once
  before the plate loop from `WIPE_TOWER_DEFAULT_X_POS` /
  `WIPE_TOWER_DEFAULT_Y_POS` (165, 250), or `I3_WIPE_TOWER_DEFAULT_X_POS` /
  `I3_WIPE_TOWER_DEFAULT_Y_POS` (0, 250) on an I3 printer, clamped up to
  `WIPE_TOWER_MARGIN + tower_brim_width` (auto brim uses 8 mm). Inside the
  loop, only for `bedid < plate_count`, it writes the current `wt_x_opt` /
  `wt_y_opt` value to `wipe_tower_x` / `wipe_tower_y` for that plate, calls
  `PartPlate::estimate_wipe_tower_polygon` with the used filament count, writes
  the fitted position back into both `wt_x_opt` / `wt_y_opt` and the config,
  and adds the resulting tower polygon to the fixed arrange items. The next
  plate therefore starts from the fitted position of the previous plate, not
  from the default seed.
- `ArrangeJob` packs the objects around that fixed tower polygon, so the tower
  position and the object layout both follow the seed and used filament count.

Ares destination:

- `crates/ares-core/src/project/domain.rs` stores the CLI used-filament set on
  `Project`, populated from the positive CLI filament slot of every non-BBL-3MF
  input (STL, OBJ, AMF, DRC and plain 3MF) in
  `project/domain/multipart/cli_stl.rs` and
  `project/domain/profile_input/stl.rs`, and preserved by
  `project/domain/multipart.rs::copy_stl_model`.
- `crates/ares-core/src/plater/arrange_job.rs` sends a CLI global arrange with
  a non-empty used-filament set, and a saved-project CLI arrange, through the
  CLI tower loop. Plain inputs without `--load-filament-ids` keep the existing
  `shown_towers` / `prepare_wipe_tower` path; GUI arrange uses that path too.
- `crates/ares-core/src/plater/arrange_job/wipe_tower.rs::cli_project_wipe_towers`
  implements the `used_filament_set` counts, tower eligibility, the per-plate
  seed write before `Towers::polygon` and the fitted position carried to the
  next plate. The initial seed reuses `tower_seed_position`.
- `crates/ares-core/src/plater/arrange_job/cli.rs` keeps the fitted tower
  position writeback for a plain input whose CLI used-filament set is non-empty;
  other plain inputs keep the existing slice-time fit path.

## Included and deferred

Included: CLI global arrange for non-BBL-3MF inputs with
`--load-filament-ids`, including the used-filament tower size, per-plate seed
carry, fixed tower polygon and resulting arrangement. Saved project CLI tower
counting and positions remain unchanged.

Deferred: GUI arrange behavior, clone/object-assembly tower rules, D1
`filament_dev_*` config expansion, and any changes to the footprint estimator.
