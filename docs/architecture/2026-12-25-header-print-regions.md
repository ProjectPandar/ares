# Extrusion-width header blocks use per-object own regions

## Upstream boundary

- `OrcaSlicer/src/libslic3r/PrintApply.cpp:2168-2206` (`Print::apply`): each
  `ModelObject` receives one `PrintObjectRegions` (`m_shared_regions`)
  generated from that object's own volumes and `layer_config_ranges`.
  `Print::m_print_regions` collects each object's own
  `m_shared_regions->all_regions` before `Print::process()` runs toolpath
  sharing (`Print.cpp:3314-3379`, `is_print_object_the_same` /
  `set_shared_object`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:4345-4358` (`GCode::_do_export`):
  emits one extrusion-width comment block per `PrintRegion` in
  `print.num_print_regions()`.

When two distinct `ModelObject`s have identical meshes, transforms, and
object/volume overrides, `is_print_object_the_same` (`Print.cpp:3314-3358`)
does not compare `layer_config_ranges`, so the second object shares sliced
layers with the first. However, `Print::m_print_regions` already recorded
each object's own `PrintObjectRegions::all_regions` (for example, 2 regions
on object 1 with a height range plus 1 region on object 2 without one = 3
blocks total).

## Rust boundary

- `crates/ares-core/src/project/effective_config/candidates.rs:128-143`:
  already snapshots each object's own regions in `ResolvedProjectObject::own_regions`
  before copying the representative's `all_regions` for shared toolpaths
  (already consumed by `project_slice/extruders.rs:26` and
  `project/effective_config/usage.rs:58`).
- `crates/ares-core/src/project_slice/gcode_emit/header.rs`
  (`append_width_block`): iterate `&object.own_regions` instead of
  `&object.all_regions` so the emitted extrusion-width header blocks match
  `Print::m_print_regions` (`GCode.cpp:4346`).

## Included and deferred

- Included: using `ResolvedProjectObject::own_regions` in
  `gcode_emit/header.rs::append_width_block` to match `Print::m_print_regions`
  when shared-toolpath objects have differing `layer_config_ranges`.
- Deferred: changing `ProjectObject::shares_print_toolpaths` (intentionally
  matches upstream `Print.cpp:3314-3358`, which does not compare
  `layer_config_ranges`).
