# Hilbert curve sparse infill uses the first instance bounding box

Status: accepted fix slice for TODO 632 sweep 7.

## Source boundary

- Upstream `OrcaSlicer/src/libslic3r/Model.cpp:1761-1775` `ModelObject::raw_bounding_box()` takes the no-offset transform of `this->instances.front()` and merges every model part transformed by it. `PrintObject.cpp:143-162` derives `m_size` from that raw box, deliberately assuming all instances share the transformation matrix except translation/Z rotation.
- `PrintObject::bounding_box()` (`Print.hpp:403`) returns the symmetric box `[-m_size/2, +m_size/2]`. `FillPlanePath::fill_surface_by_lines()` (`FillBase.cpp` / `FillPlanePath.cpp:96-116`) uses `this->bounding_box` for `align = params.extrusion_role == erInternalInfill` (`sparse infill`) and translates/rotates the expolygon and generation grid from it. `FillHilbertCurve::generate()` (`FillPlanePath.cpp:285-375`) sizes the Hilbert power-of-two grid from the resulting integer `min_x/min_y/max_x/max_y` bounds.
- Rust currently mirrors `PrintObject::bounding_box` in `crates/ares-core/src/project_slice/fill_entities/object_bounds.rs:7-36`, but callers pass the current transform group (`resolved.print_objects[plan.transform_index].transform`): `fill_entities/finish.rs:28-32`, `fill_entities.rs:149-153`, `fill_entities/generate.rs:76-80`, `prepare_infill/bridge_over_infill/sparse_anchoring/mod.rs:51-55`, and `.../transaction/candidate_expansion/layers/anchor.rs:45-49`. `effective_config/grouping.rs:30-76` separates affine-different instances into distinct transform groups. For `saved-affine-instances/scaled-duplicate.3mf` the first instance has scale 1 and the duplicate has scale 1.5; Native uses the first instance box for both, while Ares uses the 1.5-scaled box for the duplicate's sparse infill grid.

## Witness

`saved-affine-instances/scaled-duplicate.3mf` with only `sparse_infill_pattern=hilbertcurve` (original `crosshatch`, `infill_combination=0`). After the identical outer wall/wipe, first differing line is the travel into sparse infill: Native `G1 X132.818 Y116.541 Z1.6` vs Ares `G1 X132.993 Y103.459 Z1.6`; the sparse infill path has 36 extrusion points starting top-right in Native vs 37 starting bottom-right in Ares (filtered 7441 vs 7427 lines).

## Fix boundary

Keep the existing float vertex cast, first-instance no-offset transform, and scaled truncation in `object_bounds::object`. Apply the instance Z-rotation difference with the existing `project_slice/centering/rotation.rs::rotation_diff_z` and skip the rotation when `|angle| <= 1e-4`, matching `PrintObject.cpp:133-162` and `centering.rs::center`. No Hilbert generator, grid or clipping change is needed.
