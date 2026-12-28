# Painted Brim Ear `center_offset` Alignment

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Brim.cpp:395-445` (`make_brim_ears`): builds the painted ear transform from the first model instance's linear matrix and pretranslates by the negative `PrintObject::center_offset()` before evaluating each `BrimPoint` in slice space:
  ```cpp
  const Geometry::Transformation& trsf = object->model_object()->instances[0]->get_transformation();
  Transform3d model_trsf = trsf.get_matrix_no_offset();
  const Point &center_offset = object->center_offset();
  model_trsf = model_trsf.pretranslate(Vec3d(-unscale<double>(center_offset.x()), -unscale<double>(center_offset.y()), 0));
  ```
- `OrcaSlicer/src/libslic3r/PrintApply.cpp:1976-1998`: each `PrintObject` shares `model_object()` (so `model_object()->instances[0]` is shared across groups) while carrying its own `center_offset()` (matching `crates/ares-core/src/project_slice/centering.rs`).

## Ares Destination Boundary

- `crates/ares-core/src/project/brim_ear_points.rs` (`ProjectObject::brim_ear_centers`): accept the unscaled `center_offset: [f64; 2]` and pretranslate `linear` by `(-center_offset[0], -center_offset[1], 0.0)` before projecting each surviving `BrimPoint` (`world[2] <= 0.0`) into slice coordinates.
- `crates/ares-core/src/project_slice/gcode_emit/brim/owner.rs` (`painted_points`): compute `centering::center(object, group, scale)` (the same `PrintObject::center_offset()` already applied by `instance_shifts`), unscale to millimeters, and pass it to `brim_ear_centers`.

## Included & Deferred Behavior

- **Included**: Multi-volume and off-center objects whose assembled `PrintObject` bounding-box center is non-zero (`center_offset != (0, 0)`), including rotated, scaled, EFC-projected (`brim_use_efc_outline`), and multi-instance differently rotated objects. Single-volume centered objects (`center_offset == (0, 0)`) remain unchanged.
- **Deferred**: `Metadata/brim_ear_points.txt` parser format validation (`bbs_3mf.cpp:3128-3158`) is handled in a separate slice.

## Verification

Complete G-code comparison against live Native OrcaSlicer v2.5.0 (`official` and `seeded` lanes) on multi-part 3MFs (`saved-multipart-affine-instances/rotated-duplicate.3mf`, `rotated.3mf`, and multi-volume offset/EFC/multi-instance-rotated variants) plus full `brim_painted*` and `brim_*` parity regressions.
