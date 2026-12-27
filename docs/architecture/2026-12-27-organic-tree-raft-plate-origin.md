# Organic Tree Raft Bed Area on Multi-Plate Projects (`TreeSupport.cpp:679-701`, `TreeSupport3D.cpp:3675-3677`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Support/TreeSupport.cpp:679-701`:
  - `TreeSupport::TreeSupport` builds `m_machine_border` from `get_bed_shape_with_excluded_area` and translates it by `plate_offset - m_object->instances().front().shift`.
  - `PrintInstance::shift_without_plate_offset()` (`Print.cpp:7135-7140`) subtracts the plate origin, so the object-frame bed polygon is `printable bed + plate_origin - (instance_translation + object_center)`.
- `OrcaSlicer/src/libslic3r/Support/TreeSupport3D.cpp:3675-3677`:
  - After `generate_support_layers`, organic tree support clips every generated support/raft layer against `volumes.m_bed_area` (the translated `m_machine_border`).
- `OrcaSlicer/src/libslic3r/Support/TreeSupport3D.cpp:1064-1081`:
  - A raft-only object (`raft_layers > 0`, `enable_support = 0`) still calls `generate_raft_contact`, which creates the first-layer raft contact before `generate_raft_base`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/support_material/project/bed.rs`:
  - Translate the bed polygon into the object frame with the selected plate origin: subtract `(instance_translation + center - plate_origin)` instead of `(instance_translation + center)`.
- `crates/ares-core/src/project_slice/support_material/project.rs`:
  - Pass `traversal.project.plate_origin()` into `bed::polygon`.

## Included Upstream Behavior

- Organic tree supports and raft-only organic tree objects keep their clipped support/raft layers on plate 2 and later plates.
- The same bed-area translation applies to objects on the first plate, rotated instances, and both raft-only and support-enabled organic tree objects.

## Deferred Upstream Behavior

- Belt-printer support bed/floor clipping is unchanged.
- Bed-exclusion volume parsing remains owned by the existing bed-exclusion module.
