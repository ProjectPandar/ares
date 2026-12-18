# Shared extruder bed recentering

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) sizes the
current bed from the resolved configuration and reads the per-extruder
printable regions (`src/OrcaSlicer.cpp:4349-4382`): `current_printable_width`
and `current_printable_depth` are the integer-truncated bounding-box extents of
`printable_area` (`:4377-4379`), and `current_printable_height` comes from
`printable_height` (`:4381-4382`).

At `:4383-4413`, when `extruder_printable_area` has at least one polygon and
its polygon count equals the `extruder_printable_height` count, the shared
printable box starts as the bed box `[0, 0]` to `[width, depth]` and is
intersected with each polygon's point bounding box. An empty polygon
contributes the default point box `[0, 0]` to `[0, 0]`
(`src/libslic3r/BoundingBox.cpp:75-83`). `shared_center_x` and
`shared_center_y` are the integer-truncated center of that intersection
(`:4408-4409`); each stays zero when the count check does not hold.

At `:4414-4443`, `shrink_to_new_bed` is 1 for XY growth and 2 for a reduced
width, depth, or height. When the saved and current XY sizes match, shrink 2
is set only when the loaded `bed_exclude_area` (`:4351`) is non-empty and
differs from the saved `bed_exclude_area` (`:1900`) (`:4432-4437`); an empty
loaded area is left unchanged even when the saved area is non-empty.

At `:4640-4698`, shrink 1 translates around the bed center and does not use the
shared center. Shrink 2 starts from the exclusion/bed center (`:4656-4663`) and
replaces each axis with `shared_center_x` or `shared_center_y` when that value
is non-zero (`:4659-4660`, `:4665-4666`), then translates the plate objects
and the wipe tower anchor.

## Ares boundary

- `crates/ares-core/src/project/domain/profile_input/recenter/direct.rs:102-106`
  returns early whenever `extruder_printable_area` is non-empty on the direct
  CLI override route.
- `crates/ares-core/src/project/domain/profile_input/recenter.rs:155-165`
  (`exclusion_center`) implements only the exclusion/bed center. Its callers
  at `:103` (`SavedCliBed::recenter`), `:193` (`recenter_shrunk_bed`), and
  `:220` (`recenter_selected_exclusion`) do not apply shared centers.
- `recenter.rs:36-40` (`rectangle_at_origin`, used by
  `capture_cli_refresh_bed`) requires `extruder_printable_area` to be empty,
  and `recenter.rs:63-67` (`SavedCliBed::recenter`) returns early when the
  current printer has extruder printable areas. The loaded-preset route
  (`project/three_mf.rs:232-243`) and the refresh route
  (`profiles/project_refresh.rs:218-233`) therefore skip H2D recentering.

## Change

Add `crates/ares-core/src/project/domain/profile_input/recenter/shared.rs`
for the `:4383-4413` shared center. It applies only when the polygon count is
non-zero and matches the `extruder_printable_height` entry count, intersects
the bed box with each polygon's point box, and keeps the per-axis
integer-truncated center.

`exclusion_center` takes the shared center and uses a non-zero axis value in
place of the exclusion/bed center.

Remove the early return in `direct.rs:102-106`. Remove the
`extruder_printable_area` term from `rectangle_at_origin` and the early return
in `SavedCliBed::recenter`. The equal-size exclusion route still requires a
non-empty loaded exclusion that differs from the saved one, matching
`:4432-4437`. A non-rectangular or offset saved `printable_area` still keeps
`rectangle_at_origin` false.

## Scope

The single-polygon extruder layout on a multi-nozzle printer stays outside this
change; the downstream single-area selection in
`project_slice/gcode_emit/brim/bed_area.rs` is not touched. Legacy grid
migration, active tower estimation, and general polygon placement remain
outside this slice.

## Verification

Native `00000.log` on H2D runs starts with
`get_extruder_variant_string, unsupported NozzleVolumeType=21840\n`. Following
`docs/architecture/cli-slicing-refusal-log.md`, the tests assert that Native's
log bytes equal that prefix followed by Ares's log bytes, and that Ares has no
`00000.log` when the prefix is Native's only line. Ares does not write the
prefix.

Add direct-override parity tests on a Native-resaved H2D project for exclusion
recentering, printable-area reduction, height reduction, a height-count
mismatch that falls back to the exclusion center, asymmetric extruder regions,
and growth and empty-area controls. Add loaded-preset parity tests over
flattened H2D machine, process, and filament presets for exclusion, reduction,
and growth.
