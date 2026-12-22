# Belt arrangement and bed-material keepout projection

## Source boundary

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `src/libslic3r/Arrange.hpp:161-166`: `ArrangeParams::is_belt`,
  `belt_axis`, `belt_reversed` and `belt_tilt_slope`.
- `src/libslic3r/Arrange.cpp:371-385,534-584,847-941,1022-1023`: belt fill
  configuration, `corner_packing`, `belt_pos`/`belt_start`/`belt_end`,
  `belt_origin`, `dist_along_belt`, `corner_bindist`, the belt colour-change
  penalty and the preloaded starting point.
- `src/slic3r/GUI/Jobs/ArrangeJob.cpp:149-160,176-235,280,332,363,413,560,598,1011-1019`:
  belt purge prism skip, `prepare_belt_regions` and belt fields in
  `init_arrange_params`.
- `src/libslic3r/PrintConfig.cpp:13940-13971,14060-14087,14111-14148,14182-14243`:
  `parse_exclude_polygon_points` (already present in Ares as
  `parse_exclude_polygon_points`), `project_bed_material_keepouts` and the
  projection call in `get_bed_excluded_regions_by_extruder`.
- `src/libslic3r/BeltTransform.hpp:70-86`: `physical_tilt` selects a tilt about
  X or Y from the slicing rotation axis and absolute angle.

## Rust destination

- `crates/ares-core/src/arrangement/types.rs`: add the four belt fields to
  `ArrangeParams` with upstream defaults (`is_belt = false`, `belt_axis = 1`,
  `belt_reversed = false`, `belt_tilt_slope = 1.0`).
- `crates/ares-core/src/arrangement/arrange.rs`,
  `crates/ares-core/src/arrangement/arranger.rs` and a new belt helper module:
  port `fill_config`'s belt starting corner, `corner_packing`, belt order
  distances (`belt_pos`, `belt_start`, `belt_end`, `dist_along_belt`,
  `corner_bindist`), `belt_origin`, preload starting point and the belt
  colour-change objective.
- `crates/ares-core/src/arrangement/nest/placer.rs` and
  `crates/ares-core/src/arrangement/nest/align.rs`: accept the two upstream
  starting/alignment corners `TOP_LEFT` and `BOTTOM_RIGHT`.
- `crates/ares-core/src/plater/arrange_job/params.rs`: initialize the belt
  fields from `belt_printer`, `belt_slice_rotation` and
  `belt_slice_rotation_angle` as in `init_arrange_params`.
- `crates/ares-core/src/plater/arrange_job.rs`,
  `crates/ares-core/src/plater/arrange_job/prepare.rs` and a new
  `prepare_belt_regions` helper: skip the belt purge prism and append fixed
  belt-prism and brim strip items on every arranged plate.
- `crates/ares-core/src/plater/arrange_job/wipe_tower.rs`: suppress the classic
  wipe tower on a belt.
- `crates/ares-core/src/options/bed_exclusion.rs` and a new submodule: project
  non-collision bed-exclusion regions by the physical belt tilt in
  `get_bed_excluded_regions_by_extruder`, using the same rounded/scaled point
  updates as upstream.

## Included behavior

- Belt arrangement parameter initialization from the applied printer config.
- Belt starting corner selection for normal and reversed belts, belt distance
  objective, corner packing, belt origin preload, and colour-change penalty.
- Belt purge prism skip in `prepare_all` and `prepare_partplate`.
- Fixed belt purge-prism strip and brim strips on every arranged plate.
- Classic wipe tower suppression on belt printers.
- Physical-tilt projection of legacy material keepouts for both extruder
  resolution paths, while collision volumes stay in model coordinates.

## Deferred behavior

- Upstream GUI-only canvas/toolbar interactions and arrange preview painting.
- Belt-specific preview/back-transform state and belt pressure-advance
  calibration, which are separate slices.
- Rendering of the reserved belt strips in the desktop UI.

## Behavior check

The Native-backed parity test slices a belt project with a legacy
`bed_exclude_area` band that overlaps the unprojected object position but not
its 60-degree X-tilt projected position; Native accepts the slice and its
G-code must match Ares. Public `PlaterSession::arrange` tests cover the GUI-only
belt region reservation, purge-prism skip and belt parameter effects that the
Official CLI arrange path does not initialize.
