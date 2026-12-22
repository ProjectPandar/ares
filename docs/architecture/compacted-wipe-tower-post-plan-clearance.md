# Post-plan compacted-tower clearance from actual extrusions

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Print.cpp:1499–1584::validate_compacted_wipe_tower_clearance`
(called at `:3639` after `_make_wipe_tower`) and
`src/libslic3r/GCode/WipeTower.cpp:53–57,64–75`
(`wipe_tower_layer_is_sparse`, `compute_compacted_wipe_tower_z`).

The pre-slice estimate check already in `print/validate/compacted_tower.rs`
stays. This slice adds the post-plan lifecycle after tower generation:

- `compute_compacted_wipe_tower_z`: start each layer at `z_offset`; for each
  nonempty, non-sparse layer (sparse means one result whose initial and new
  tool match) add its front result's `layer_height` to the running z and store
  that value for the layer.
- Actual extrusion hull: for each non-sparse layer/result, take each stored
  extrusion point and map it to bed coordinates with the emitter's transform:
  Type2 adds local `rib_offset` before rotating by
  `deg2rad(wipe_tower_rotation_angle)`; Type1 rotates first, then adds
  `rib_offset`. Add the selected tower XY plus plate origin after rotation.
  Keep points whose width is nonzero, or whose zero-width point is followed by
  a nonzero extrusion (the source's travel-endpoint filter), then build the
  convex hull and convert to scaled coordinates.
- Reuse the existing `compacted_wipe_tower_zone` and per-instance clearance
  geometry from `compacted_tower.rs`. For each resolved object/instance,
  compute `max_rise` over non-sparse layers as
  `max(min(object_top, layer_front.print_z) - tower_z[i])`; compare against the
  allowed rise with the existing `1e-4` tolerance. On failure return the
  existing `compacted_wipe_tower_clearance_error()` wording through the
  slicing-error path (no trailing newline), with the applied plate metadata.
- Apply when `wipe_tower_sparse_layers_skipped(settings)` and by-layer print
  sequence hold. Call the new validation in
  `project_slice/gcode_emit/layers/schedule.rs` immediately after the
  generated-bottom validation, before emission.

Ares destination: split shared compacted geometry helpers so
`print/validate/compacted_tower.rs` remains the owner and expose a crate-private
actual-tower entry; add the Data-side extrusion extraction in
`wipe_tower/` and call it from `layers/schedule.rs`. Keep every file <=400 LOC.

Included: `compute_compacted_wipe_tower_z`, actual-extrusion hull, Type1/Type2
rib-offset ordering, per-object maximum rise, tolerance, error wording and
metadata, post-plan call order. Deferred: cached generated bounds on GUI
revalidation, plater overlays, and any change to sparse combination/planning
or emission output.

Verification: public Native-backed witness where the pre-slice estimate
passes but actual generated extrusions/heights fail after planning (exit and
report fields captured from Native), plus a clear actual-layout success and
the existing pre-slice compacted rejection/off controls.
