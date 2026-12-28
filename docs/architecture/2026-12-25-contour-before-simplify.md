# Contour Z runs before path simplification for all layer paths

## Upstream boundary

- `OrcaSlicer/src/libslic3r/Print.cpp:3481-3510, 3917-3927` (`Print::process`):
  runs `PrintObject::infill()` (`PrintObject.cpp:806-838`),
  `PrintObject::ironing()` (`PrintObject.cpp:840-858`),
  `PrintObject::contour_z()` (`PrintObject.cpp:860-915`),
  support generation, curled-extrusion estimation, and only then
  `PrintObject::simplify_extrusion_path()` (`PrintObject.cpp:1058-1080`).
- `OrcaSlicer/src/libslic3r/ContourZ.cpp:36-165, 243-251`
  (`Layer::make_contour_z`, `contour_extrusion_path`): contours eligible
  `erTopSolidInfill`, `erIroning`, `erPerimeter`, and `erExternalPerimeter`
  paths in `region->fills` and `region->perimeters` and marks each contoured
  path with `path.z_contoured = true`. `region->thin_fills` are not contoured.
- `OrcaSlicer/src/libslic3r/LayerRegion.cpp:1071-1125`
  (`LayerRegion::simplify_entity_collection`, `simplify_path`) and
  `OrcaSlicer/src/libslic3r/ExtrusionEntity.cpp:46-60`
  (`ExtrusionPath::simplify`, `ExtrusionPath::simplify_by_fitting_arc`):
  simplifies perimeters, fills, ironing, and thin fills once after
  Z-contouring, and returns early without modifying any path whose
  `z_contoured` flag is set.

## Rust boundary

- `crates/ares-core/src/project_slice.rs:281-300`: already runs
  `fill_entities::prepare`, then `contour_z::prepare`, support generation,
  island ordering, curl estimation, and finally `path_simplification::apply`.
- `crates/ares-core/src/project_slice/path_simplification.rs`: already
  simplifies all four path kinds of each ordered layer (`Perimeter`, `Fill`,
  `FillCollection`, and `Thin`) once after `contour_z::prepare`, skipping
  explicit-Z perimeters (`path.z_kind.is_some()`) and contoured fills/ironing
  (`path.z_contoured`). Perimeters and thin fills had no earlier
  extrusion-path simplification pass.
- `crates/ares-core/src/project_slice/fill_entities/finish.rs`,
  `crates/ares-core/src/project_slice/fill_entities/simplify.rs`, and
  `crates/ares-core/src/project_slice/fill_entities.rs`: still simplified
  fills, ironing, and variable-width fill entities during `fill_entities`
  before `contour_z::prepare` whenever `simplify_before_ordering` held (arc
  fitting disabled or spiral mode). Removing this premature pass (and the
  unused `simplify.rs` / `simplify_before_ordering` helper) leaves all layer
  paths to simplify once in `path_simplification::apply` after
  `contour_z::prepare`, while keeping non-contoured layers byte-identical.

## Included and deferred

- Included: removing premature fill/ironing/gap-fill simplification before
  `contour_z::prepare` so perimeters, fills, ironing, and thin fills all
  contour before single-pass simplification in `path_simplification::apply`.
- Deferred: support-layer and raft-layer simplification
  (`path_simplification::simplify_support_layers`,
  `raft_schedule::simplify_layers`), which are not Z-contoured upstream.
