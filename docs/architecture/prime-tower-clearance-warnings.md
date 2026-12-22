# Prime-tower clearance warnings and exclusion/wrapping guards

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Print.cpp:1587–1737::layered_print_cleareance_valid` (tower
portion `:1664–1737`), called from `Print::validate` at `:2258–2273`.

`print/validate/estimated_tower.rs` already ports the pre-generation
`tower_polys_checked` printable-area rejection (`:1650–1695,1728–1733`) and the
compacted estimate. This slice completes the remaining tower portion of the
same upstream function:

- `tower_polys_estimated`: when `psWipeTower` has not run, build the first
  layer outline with the shared `estimate_wipe_tower_first_layer_outline`
  geometry (Type2 cone uses the configured angle; all other walls use the
  rectangle), rotate with `deg2rad(tower_rotation_angle)`, translate by the
  selected plate tower XY plus plate origin, and offset by the resolved
  `brim_width` using `float(scale_(brim_width))`.
- Raw `convex_hulls_temp` body hulls remain separate from
  `tower_polys_checked` (the explicit-brim-offset hull) and
  `tower_polys_estimated` (estimated first-layer outline plus brim).
- Object-proximity warning: when any transformed model-part instance hull
  intersects `convex_hulls_temp`, append
  `Prime tower is too close to others, and collisions may be caused.\n`.
- Tower exclusion guard: intersect `tower_polys_checked` with the translated
  full-height bed-exclusion polygons (`get_bed_excluded_regions`, excluding
  regions with a Z range). Nonempty intersection returns
  `Prime tower is too close to an exclusion area, and collisions will be
  caused.\n` in the existing layered-collision family.
- Tower wrapping guard: when wrapping detection is enabled and the translated
  `wrapping_exclude_area` polygon intersects `tower_polys_checked`, return
  `Prime tower is too close to the clumping detection area, and collisions
  will be caused.\n` in the layered-collision family.
- Estimated warnings: if `tower_polys_estimated` intersects the full-height
  exclusion polygons append `Prime tower is too close to an exclusion area.
  There may be collisions when printing.\n`; if it intersects the wrapping
  polygon append `Prime tower is too close to the clumping detection area.
  There may be collisions when printing.\n`; if `diff` against the live shared
  printable polygons is nonempty append `Prime tower is partially outside the
  printable area, and it cannot be printed.\n`.
- The hard printable rejection keeps its existing order and message. The
  warning strings remain owned by the validation result and are reported by
  the existing `got warnings:` path before the belt-brim warnings; strings keep
  upstream trailing line feeds.

Ares destination: `crates/ares-core/src/print/validate/estimated_tower.rs`
with input helpers split under `estimated_tower/` to keep files under 400 LOC,
and `validate_applied_project` returns the ordered warning list.

Included: object/tower warning, exclusion and wrapping hard/warning checks,
estimated printable warning, warning reporting order and bytes. Deferred:
post-generation `wipe_tower_mesh_data->bottom` checks (`Print.cpp:5628–5644`,
next slice), the exact generated-footprint retry in `_make_wipe_tower`, object
to object warning aggregation outside the tower slice, plater collision
polygons/height planes, and `--no-check` report details.

Verification: committed Native-backed parity witness with a tower whose body
clears the hard checks but whose generated/estimated footprint produces the
target warning, plus existing estimated/compacted refusal controls. Compare
exit/stdout/stderr/result and validation log warning records in both lanes.
