# Layered clearance: instance loop, tower checks and warnings

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Print.cpp:1587-1741::layered_print_cleareance_valid`, called
from `Print::validate` (`:2238-2276`) whenever the print sequence is not
ByObject with multiple objects or multiple instances. The validation result
maps through `STRING_EXCEPT_OBJECT_COLLISION_IN_LAYER_PRINT` (`:2261`,
`:1648`) to CLI `-64` (`src/OrcaSlicer.cpp:7029`). Warnings returned in the
optional `warning` argument are logged by `OrcaSlicer.cpp:7043-7045` as
`got warnings: <string>` and do not change the exit code.

Included source behavior:

1. Per printable instance in model order (`sort_object_instances_by_model_order`,
   `GCode.cpp:3313-3345`): each model-part volume's transformed XY convex
   hull; intersection with the wrapping polygon when wrapping detection is
   enabled returns `%name% is too close to the clumping detection area. There
   may be collisions when printing.` plus newline (`Print.cpp:1605-1624`).
   `colliding_bed_exclusion` follows for the same instance (`:1625-1633`).
   Hull intersection against previously visited instances accumulates the
   warning `%name% is too close to others, and collisions may be caused.`
   joined with newlines (`:1635-1651`), then the instance hulls join the
   previous set.
2. Tower estimate (`:1654-1691`): `extruders(true)` count, selected-plate
   tower X/Y plus plate origin narrowed to f32, rotation angle narrowed to
   f32; `wipe_tower_data` footprint width/depth/brim from the shared existing
   estimator. With `has_wipe_tower()`, pre-generation body hull built from
   f32 `x + width` / `y + depth` corners, scaled by `scale_`, rotated about
   the scaled anchor by `Geometry::deg2rad` (`Geometry.hpp:312-316`).
3. Checked and estimated hulls (`:1692-1709`): the checked hull offsets the
   body by `float(scale_(brim_width))` only when `prime_tower_brim_width >= 0`.
   The estimated hull is the first-layer outline (`WipeTowerEstimate.cpp:75-84`
   through `WipeTower2::cone_base_polygon`, `WipeTower2.cpp:2173-2188`) at the
   maximum print-object height, rotated about the origin, translated to the
   rounded scaled tower anchor and offset by the resolved brim.
4. Tower warnings and hard rejections (`:1712-1739`): body intersection with
   prior instance hulls appends `Prime tower is too close to others, and
   collisions may be caused.` plus newline. Checked-hull intersection with
   full-height bed exclusion regions returns `Prime tower is too close to an
   exclusion area, and collisions will be caused.`; with the wrapping polygon
   when wrapping detection is enabled returns `Prime tower is too close to the
   clumping detection area, and collisions will be caused.`. Estimated-hull
   intersections append the corresponding `There may be collisions when
   printing.` warnings. A checked hull not contained in the shared printable
   polygons returns the partially-outside rejection; the estimated hull then
   appends its warning.

## Rust destination

- `crates/ares-core/src/print/validate/layered_clearance.rs` owns the
  per-instance loop, shared XY hull construction, wrapping polygon, exclusion
  polygon translation and warning accumulation. Existing
  `layered_wrapping.rs`/`layered_exclusion.rs` become helpers for that loop;
  wrapping is checked before exclusion for each instance as upstream.
- `crates/ares-core/src/print/validate/estimated_tower.rs` own the tower
  geometry/comparison loop and appends tower warnings to the layered warning
  string. Its estimator-bound helpers move to
  `estimated_tower/geometry.rs` to keep the module under 400 lines.
- `print/validate.rs::validate_applied_project` returns `Vec<String>`
  warnings; the layered warning is placed before the existing belt-brim and
  adaptive-PA warnings, matching the upstream validate order. The warning
  plumbing through `project_slice` carries owned strings.
- Validation warnings reach the CLI diagnostic callback
  (`SlicerContext::with_validation_warning`) and are logged as
  `got warnings: <string>` at debug level 2.

## Included / deferred

Included: the per-instance wrapping/exclusion/object-proximity loop, tower
body/checked/estimated geometry and all tower hard rejections/warnings,
layered-path dispatch (not ByObject multi), and CLI warning logging.

Deferred: post-generation `psWipeTower` mesh-bottom tower geometry and
generated-footprint rechecks (`Print.cpp:1682-1690`), compacted-tower
generation checks already owned by `compacted_tower.rs`, auto-brim/cone
hard-rejection geometry beyond the existing checked-hull rule, and
`label_object` GUI warning selection.

## Verification

Both-lane Native-backed tests in
`crates/ares-cli/tests/orca_parity/cli_layered_tower_clearance.rs` compare
exit code, stdout, stderr, `result.json`, working-directory inventory and
complete generator-normalized G-code for:

- `tower_wrap.3mf`: Native rejects `-64`/192 with the clumping tower
  diagnostic and no G-code; Ares must match.
- `tower_exclude.3mf`: Native rejects `-64`/192 at validation with the
  exclusion tower diagnostic; Ares must match instead of reaching the
  generation-time `-100` error.
- `tower_estimated_wrap.3mf` and `tower_others.3mf`: success with the
  exact Native `got warnings:` diagnostic record; G-code/result/streams
  unchanged.
- `object_warning.3mf` (a concave U part with a smaller block inside its
  recess, no path overlap): success with `in-recess.stl is too close to
  others, and collisions may be caused.` in both diagnostic logs.
- `tower_control.3mf`: success with no warning and whole-output parity.
