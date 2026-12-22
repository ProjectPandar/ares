# Remaining TimelapsePosPicker cases

## Upstream scope

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/TimelapsePosPicker.cpp` and `.hpp`, implements the
timelapse safe-position picker behind `GCode.cpp:3412,3488,3885,4571,6516-6580`.

- `init`/`reset` (`:29-61`): runtime plate offset, integer nozzle-clearance
  radius, liftable extruder and extruder height gap from the first two
  `extruder_printable_height` values when both it and nozzle count exceed one.
  The gap is the absolute difference of the two doubles truncated into
  `std::optional<int>`; the liftable id is `values[0] < values[1] ? 0 : 1`.
- `construct_printable_area_by_printer` (`:87-138`): scales the bed and
  per-extruder printable-area points with `coord_t(scale_(v))` (truncation),
  derives integer plate height/width with `unscale_`, subtracts
  `get_bed_excluded_area` (`PrintConfig.cpp:14347-14361`) which skips regions
  with `has_z_range && z_min > EPSILON` or `z_max <= EPSILON`, subtracts the
  wipe-tower footprint, then intersects each extruder's configured area.
- Wipe-tower footprint (`:106-121`): `get_fake_wipe_tower().pos` is a
  `Vec2f` cast to `coord_t`; `WipeTowerData::bbx` comes from
  `WipeTower.hpp:258-263`/`WipeTower2.hpp:90-97`, with Type1 rib offset
  applied without rotation and Type2 rib offset rotated
  (`Print.cpp:5491-5495,5613-5622`, `WipeTower2.cpp:2133-2135`). The polygon is
  expanded by `expand_object_projection` according to print sequence.
- Per-instance exclusions (`:144-189,295-370`): `get_real_instance_bbox`
  subtracts the plate offset in XY and adds raft height to maximum Z
  (`:313-333`, including base/interface/contact layers and
  `gap_raft_object`). `collect_object_slices_data` filters Z ranges through
  integer-truncated `range_intersect`; the current object skips the taller
  expansion; `by_object` uses full clearance, otherwise half clearance.
  Camera limits come from each object's first instance inflated by
  `sqrt(2) * (int(clearance_radius) / 2)`, clamped to the first quadrant.
- Rod limits (`:191-270`): only by-object prints consider prior objects whose
  maximum Z reaches `height_to_rod + layer_z`; their half-clearance-expanded
  Y intervals are merged, completed with plate height, and the writer's
  current Y chooses the clear band below/above the rod collision. If no band
  exists, the whole bed is unplaceable.
- Selection (`:385-478`): if the current point is inside any safe polygon it
  wins; an empty safe area yields `DefaultTimelapsePos`; otherwise boundary
  candidates are scored by L1 distance to the farthest point when present, or
  writing distance minus one third of origin distance. Lines use 5 mm
  (`scale_(5)`) steps with the same truncating arithmetic; a libstdc++
  `priority_queue` keeps the best five candidates per line/ring and equal
  scores preserve its heap ordering. By-object prints then reject candidates
  whose segment from the current point intersects any previous-object or rod
  exclusion. Finally `unscale_` values are rounded through `Point`.
- Current-layer picking (`:513-553`): safe area is the picture extruder's
  printable area minus union(current/prior layer slices, camera limits, and
  rod limits), opened by 5 mm. By-object uses the last printed object's
  center and previous printed objects for path collision; by-layer uses the
  average instance center of all objects.
- Smooth all-layer picking (`:585-637`): by-object immediately returns the
  default; otherwise the gap delay is applied, projections/camera limits are
  subtracted from the intersection of the first two extruder printable areas
  (or the sole area), opened by 5 mm, scored from the all-instance average
  center, and cached in `m_all_layer_pos`.
- `get_is_clear_to_x0` (`:641-683`): for by-object prints, non-current objects
  whose Z intersects `[print_z - 0.5, print_z + 0.5]` are expanded using the
  taller-than-current test; if the current plate-relative Y lies inside an
  expanded Y range and the expanded minimum X reaches the current X, the
  position is not clear. By-layer and empty history return true.

## Ares destination and invariants

- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos/scene.rs`
  resolves bed, per-extruder, tower and bed-exclusion printable areas.
- `crates/ares-core/src/options/bed_exclusion.rs` and its
  `api.rs`/`model.rs`/`belt_projection.rs` parse bed exclusions using the
  runtime `CoordinateScale` (`Normal` or `LargeBed`) instead of rescaling
  fixed `1e-6` coordinates; existing normal-scale callers are preserved and
  the accepted belt material-keepout projection
  (`docs/architecture/belt-arrangement-keepouts.md`) uses the same scale.
- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos/object_exclusions.rs`
  owns instance bounds, raft heights, camera limits, centers, rod limits and
  `RealBBox`.
- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos/pick.rs`
  reproduces scoring, sampling, libstdc++ heap ties, and path rejection.
- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos/clear.rs`
  implements `get_is_clear_to_x0`.
- `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos.rs` applies
  the height gap, caches smooth all-layer results, computes the picker output
  in the writer frame, and returns plate-relative pixel coordinates.
- `crates/ares-core/src/project_slice/gcode_emit/timelapse.rs` computes
  `clear_to_x0` independently of snapshot picking and publishes the result;
  `layers.rs`, `layers/drive.inc` and `motion/state.rs` maintain the by-object
  `current_object` and `printed_objects` history appended at
  `GCode.cpp:4714` and consumed at `:6560-6561`.
- `crates/ares-core/src/geometry` adds runtime-scale Clipper variants
  (`*_at`) and raw offset support so `LargeBed` coordinates retain the
  runtime `CoordinateScale::factor()` semantics.

## Verification

Native-backed parity coverage lives in
`crates/ares-cli/tests/orca_parity/timelapse_picker_remainder.rs` (registered
through `case_support.rs`) alongside existing tower-keepout and object
exclusion tests. It compares full generated G-code against live OrcaSlicer for
by-object history and `clear_to_x0`, traditional by-object object-center/path
picking, and smooth raft all-layer exclusions.

Belt-specific bed-material keep-out projection (`PrintConfig.cpp:14089-14109`)
is integrated from the accepted belt slice
(`docs/architecture/belt-arrangement-keepouts.md`) through the runtime
coordinate scale. No other picker entry point is left unported in this chain;
`pick_nearest_object_center` is an unused helper in the upstream picker header
and is not called by the picker lifecycle.
