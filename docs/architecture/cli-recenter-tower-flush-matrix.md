# CLI recenter measures the wipe tower with the prepared flush matrix

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `OrcaSlicer.cpp:3851-4023` prepares `m_print_config`'s
  `flush_volumes_matrix` from the loaded filaments/colors and CLI overrides
  before placement.
- `OrcaSlicer.cpp:4372-4443` decides bed shrink and `:4540-4599`
  (`check_plate_wipe_tower`) measures the tower with that prepared
  `m_print_config`. `PartPlate.cpp` `estimate_wipe_tower_footprint` then
  feeds the matrix into `WipeTowerEstimate.cpp:86-245` (`estimate_wipe_tower_footprint`),
  whose SEM flush volume sizes the tower before the plate's bounding box is
  translated at `OrcaSlicer.cpp:4641-4690`.

## Ares boundary

- `crates/ares-core/src/project_slice/state.rs` (`load_project_source`:
  CLI flush-matrix preparation before `recenter_cli_once`)
- `crates/ares-core/src/project/domain/profile_input/three_mf.rs`
  (`with_3mf_profiles`: CLI flush-matrix preparation before
  `recenter_cli_once`, after preset overlays)
- `crates/ares-core/src/project/domain/profile_input/recenter.rs` and
  `recenter/old_grid.rs` (`cli_shrink_tower_bounds` ->
  `crates/ares-core/src/plater/slice_tower_fit.rs`)

## Included behaviour

- For a saved CLI project whose stored settings lack
  `flush_volumes_matrix`, and which carries `filament_colour`, the flush
  matrix is prepared from the CLI preparation context and overrides before
  bed recentering measures any wipe tower.
- The recentered tower footprint therefore uses the same SEM flush volume as
  the original, so the plate bounding box, recenter offset, stored
  `wipe_tower_x`/`wipe_tower_y`, and placed object positions match.
- The later fit path keeps using the already prepared settings.

## Deferred

- No change to the footprint formula or the recenter offset calculation.

## Failure modes

- Measuring the tower before the flush matrix is prepared uses the default
  matrix (volume `100.8` instead of `113.4` on a two-filament rib tower).
  The resulting footprint is about `1.36 mm` smaller per side, which moves
  the translated plate by part of that difference (for example object Y
  `117.765692` vs `118.4466` and `wipe_tower_y` `187.766` vs `188.447`).
