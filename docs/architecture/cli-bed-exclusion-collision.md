# CLI bed-exclusion collision (layered `Print::validate`)

Source-cited Rust port of the ByLayer branch of
`layered_print_cleareance_valid` exclusion admission in OrcaSlicer
v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Rust destination:
`crates/ares-core/src/print/validate/layered_exclusion.rs`, called from
`validate_applied_project` in `crates/ares-core/src/print/validate.rs`
alongside the existing wrapping check. This spec is the slice boundary;
no code in this commit.

## Upstream boundary

- `Print::validate` (`src/libslic3r/Print.cpp:1972`) dispatches at
  `:2247-2272`: ByObject with multiple instances runs
  `sequential_print_clearance_valid` (`:895`); otherwise the layered
  path runs `layered_print_cleareance_valid` (`:1587`) and a non-empty
  return becomes `STRING_EXCEPT_OBJECT_COLLISION_IN_LAYER_PRINT`.
- `colliding_bed_exclusion` (`Print.cpp:170-216`), called layered-side
  at `:1625` and sequential-side at `:951`:
  1. Legacy material keep-outs: any non-collision region of the first
     extruder group intersecting the instance collides for every
     nozzle (`:181-182`).
  2. Auto filament-map mode on a BBL printer (`:186-201`): blocked only
     when the instance intersects a collision volume on every extruder.
  3. Otherwise per printing filament with mixed filaments expanded
     (`:205-216`), resolved through `bed_exclusion_extruder_for_filament`
     (`PrintConfig.cpp:14160-14180`, `automatic_map_resolved=true`).
  Regions are `translated_bed_exclusion_volumes_by_extruder`
  (`Print.cpp:143-152`): `get_bed_excluded_regions_by_extruder`
  (`PrintConfig.cpp:14182-14261`) translated by the plate origin.
  Intersection is the exact prism test
  `ModelInstance::intersects_bed_exclude_region`
  (`src/libslic3r/Model.cpp:3753-3836`).
- Layered order (`Print.cpp:1587-1745`): instances in model order; per
  instance wrapping-detection hull hit returns an error, then the
  exclusion hit returns immediately (`message + "\n"` at `:1638`);
  object-object proximity is warning-only; prime-tower checks follow.
  Messages: `"{name} is too close to exclusion area. There may be
  collisions when printing."`; `"{name} intersects collision volumes
  for every available extruder."`; `"{name} intersects a collision
  volume for extruder {id}."` (1-based).
- CLI (`src/OrcaSlicer.cpp:7009-7045`): non-empty validate error prints
  to stderr, maps layer-print type to
  `CLI_OBJECT_COLLISION_IN_LAYER_PRINT` = -64 (`Utils.hpp:85`), records
  `result.json` `return_code` (`:553`) with `cli_errors[-64]` text
  (`:234`), exits (192 as a process status). No G-code is written.

## Ares boundary

- `validate_applied_project` already runs the layered wrapping slice
  (`layered_wrapping.rs`, ByLayer + `enable_wrapping_detection`) and
  the sequential slice (`sequential_clearance.rs`, ByObject only);
  nothing tests bed exclusion on the ByLayer path.
- Already ported and reused: `options/bed_exclusion.rs`
  (`get_bed_excluded_regions_by_extruder`, `BedExcludeRegion` purposes),
  `bed_exclusion/intersection.rs::model_part_intersects_region` (exact
  prism), `bed_exclusion/filament_map.rs`
  (`bed_exclusion_extruder_for_filament`, `is_auto_filament_map_mode`),
  `SliceError::LayeredPrintCollision` and its CLI -64 mapping in
  `crates/ares-cli/src/failure/mapping.rs`, and the
  `validate_applied_project` call site in `project_slice/state.rs`
  (after apply, before slicing).

## Included behaviour

- ByLayer only (ByObject returns to the existing sequential port).
- Per instance in model order: wrapping check first, then exclusion;
  first hit returns `SliceError::LayeredPrintCollision` with the
  upstream message plus trailing `"\n"`.
- Legacy keep-out branch (any instance, first group, non-collision
  regions) and both collision-volume branches (auto+BBL
  every-extruder; per-filament resolved extruder), using the prism
  intersection over model-part volumes with instance*volume matrices
  and plate-origin-translated regions.
- Every ported message branch has a Native witness on both lanes
  (premise evidence `exclusion-collision-exit-premise-1212r`):
  legacy (X1C presets, STL and plain 3MF inside/partial, near-miss
  control); every-extruder (synthetic machine overlay with
  `bed_exclude_area=[]`, `bed_exclude_volumes` rect, BBL X1C);
  per-extruder-1 (same overlay with a non-BBL `printer_model`);
  two-object ordering (only the second object collides; stderr names
  it). No pinned resources printer carries non-empty
  `bed_exclude_volumes`, hence the synthetic overlays.

## Deferred behaviour

- Mixed-filament expansion in the per-filament branch: no Native
  witness in this slice. When that branch is reached with configured
  collision volumes and a printing filament flagged mixed, validation
  returns the named refusal
  `SliceError::UnsupportedProjectFeature` instead of guessing the
  expansion — reached only on that input.
- Sequential-port alignment (hull-vs-prism simplification, comma
  message variant, hardcoded extruder) — untouched.
- Prime-tower-vs-exclusion return (`Print.cpp:1718-1731`) and the
  object-object layered warning — untouched.
- GUI intersection-preview meshes — untouched.

Existing Ares scaffolding named above is the destination boundary; the
new module replaces the missing layered slice only.
