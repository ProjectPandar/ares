# Organic tree radius-0 placeable landing-area simplification

## OrcaSlicer boundary

- `OrcaSlicer/src/libslic3r/Support/TreeModelVolumes.cpp:594-620`,
  `TreeModelVolumes::calculateCollision`: when `m_support_rests_on_model` is
  enabled and `radius == 0`, computes radius-0 placeable landing areas
  (`data_placeable[layer_idx]`) for each layer `layer_idx >= z_distance_bottom_layers + 1`
  from `diff(offset(outlines[layer_idx_below], xy_distance), current_or_anti_overhang)`.
  After processing the last mesh outline (`TreeModelVolumes.cpp:610-613`), it
  simplifies the resulting polygons before caching:
  `dst = polygons_simplify(placable, min_resolution);`
  where `min_resolution` is `m_min_resolution` (the mesh resolution in scaled
  coordinates).
- Subsequent calls to `TreeModelVolumes::calculatePlaceables`
  (`TreeModelVolumes.cpp:801-807`) and `TreeModelVolumes::calculateAvoidance`
  (`TreeModelVolumes.cpp:752-754`, `to_model == true`) derive per-radius
  placeable areas and to-model avoidance regions from this cached radius-0
  landing area.

## Rust boundary

- `crates/ares-core/src/project_slice/support_material/tree/model_volumes/collision.rs`,
  `TreeModelVolumes::landing_area`: shared by both `placeable_layers_par` and
  `collision_layers` for the enabled single-mesh `calculateCollision` branch.
  Previously it returned the raw `difference_polygons_paths` output without
  calling `polygons_simplify`. It must simplify the landing polygons with
  `polygons_simplify(placeable, self.settings.mesh.resolution as f64)` before
  returning them to `placeable_areas_cache`, matching `TreeModelVolumes.cpp:613`.

## Included and deferred

Included: applying `polygons_simplify(..., self.settings.mesh.resolution as f64)`
to radius-0 landing areas in `TreeModelVolumes::landing_area`.
Deferred: multi-mesh accumulation (`if (!dst.empty()) placable = union_(placable, dst)`)
from `TreeModelVolumes.cpp:611-612`, as `TreeModelVolumes` currently ports the
single-mesh outline path.

Verification:
`runner/tree_support/tree_landing_area_simplify.rs` slices a 392-triangle
enclosed tray containing a 5-lobed twisted frustum below an internal overhang
under `support_type = tree(auto)` (`support_on_build_plate_only = 0`,
`tree_support_tip_diameter = 1.2`), comparing complete G-code output against
native OrcaSlicer.
