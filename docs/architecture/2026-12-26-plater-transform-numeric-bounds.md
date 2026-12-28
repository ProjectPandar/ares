# Plater Transform and Scale Numeric Boundary Guards

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:317-490` (`change_position_value`, `change_scale_value`, `change_size_value`, `do_scale`, `limit_scaling_ratio`): GUI numeric inputs reject non-finite values and non-positive scales before passing edits into `Selection::scale_and_translate` (`Selection.cpp:1627-1706`) or `Selection::translate` (`:1758-1772`).
- `OrcaSlicer/src/libslic3r/Geometry.cpp:550-554` (`Transformation::get_mirror`): returns sign `±1` per axis without dividing zero by zero.
- `OrcaSlicer/src/slic3r/GUI/Selection.cpp:1445-1470` (`Selection::flattening_rotate`): requires a finite non-zero face normal.

## Destination Boundary

- `crates/ares-core/src/plater/scale.rs`: reject non-finite values in `set_scale`/`set_size`, reject zero or non-finite factors in `scale_instance`/`scale_instance_in`, and guard zero-extent axes in `set_size`.
- `crates/ares-core/src/plater/coordinates.rs` & `crates/ares-core/src/plater/selection.rs`: reject non-finite `PositionEdit::value`, guard zero-extent axis ratios in `field_values`/`scale_object`/`selection::scale`, and avoid panicking on `.expect("instance matrix is invertible")` in `scale_object`.
- `crates/ares-core/src/plater/session/transform.rs` & `crates/ares-core/src/plater/session.rs`: reject non-finite displacement/rotation/absolute-rotation values and zero/non-finite `lay_on_face` normals at the public `PlaterSession` boundary.
- `crates/ares-core/src/plater/transformation.rs`: compute `mirror` sign without `0.0 / 0.0`.

## Included vs Deferred

- Included: public `PlaterSession` numeric validation for translate, rotate, absolute rotation, scale, size, position, lay-on-face normal, and flat-mesh axis scaling.
- Deferred: none. Empty-mesh `drop_parts` guard is omitted because 3MF loading skips empty-mesh volumes (`project/load/assemble/volumes.rs:67`).
