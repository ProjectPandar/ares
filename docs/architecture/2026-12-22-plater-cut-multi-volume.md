# Planar cut on multi-volume and multi-instance objects

Native `Cut::perform_with_plane` (`src/libslic3r/CutUtils.cpp:316-367` at OrcaSlicer v2.5.0
`40ecc66f`) clones every source instance into each kept result object and cuts every nonempty
`MODEL_PART` volume. This change ports that multi-volume and multi-instance planar-cut path to
Ares for `Separate` and `KeepAsParts`; single-solid connector/dowel/groove cuts stay on the
existing path.

## Upstream references

- `Cut::perform_with_plane` (`CutUtils.cpp:316-367`): `clone_for_cut` for upper/lower/parts,
  selected instance linear transform (`get_matrix_no_offset`), per-volume dispatch, post-process.
- `process_volume_cut` (`CutUtils.cpp:78-95`) and `process_solid_part_cut` (`:192-214`):
  transform each solid volume into cut space, `cut_mesh`, transform back with `cut_matrix`,
  materialize `_A`/`_B` for `KeepAsParts`, otherwise one volume per kept object.
- `add_cut_volume` (`CutUtils.cpp:59-74`): output volume takes source name/config/type and
  becomes centered in its object's local frame.
- `process_modifier_cut` (`CutUtils.cpp:169-188`): non-`MODEL_PART` volumes are not cut; their
  transform becomes `instance_matrix * volume_matrix` and they are distributed by cut-space
  bounding-box overlap (`KeepAsParts` adds to the single object; otherwise upper/lower based on
  `min_z`/`max_z`/crossing the plane).
- `reset_instance_transformation` (`CutUtils.cpp:217-264`): every cloned instance keeps its
  offset; selected instance loses rotation unless placement/flip requires a rotation, while other
  instances keep Z-rotation composed with the same placement/flip matrix.
- `Cut::post_process` (`CutUtils.cpp:267-313`) applies the placement/flip matrix per side.
- `delete_extra_modifiers` (`CutUtils.cpp:386-402`): after `post_process`, each result object drops
  non-`MODEL_PART`, non-connector volumes whose instance bounding box does not strictly intersect
  the result object's model-part bounding box.
- `Cut::finalize` (`CutUtils.cpp:293-305`) and `ModelVolume::restore_painting`
  (`Model.cpp:2179-2205`): native saves painting before `reset_extra_facets` and remaps it onto
  every cut model part via `restore_painting(saved_painting, true)`.
- `ModelObject::ensure_on_bed` (`Model.cpp:1896-1921`): translated instances land on `z = 0`.
- `Plater::cut_horizontal` / `apply_cut_object_to_model` (`Plater.cpp:17129-17145,19480-19504`):
  source object is removed, replacements are installed, and every source instance belongs to the
  corresponding replacement object on the same plate(s).

## Ares destination

- `crates/ares-core/src/project/domain/cut.rs`: generalized `cut_multi` path used when an object
  has multiple volumes or multiple instances. It cuts all `MODEL_PART` volumes, copies and
  distributes modifiers with the selected instance linear transform, drops non-intersecting
  modifiers from separate results like `delete_extra_modifiers`, resets every result instance
  (`reset_instance_transformation` semantics), and drops result objects to the bed. Painted
  multi-volume/multi-instance inputs are refused with `SliceError::InvalidInput` because the cut
  currently splits meshes without remapping painting.
- `crates/ares-core/src/project/domain/mesh.rs`: exposes whether a mesh has any support, seam,
  MMU-segmentation, or fuzzy-skin facets for the multi-cut refusal.
- `crates/ares-core/src/plater/cut.rs`: plate and unprintable memberships of every source
  instance are extended to each replacement object at the same instance index.
- `crates/ares-core/src/plater/transformation.rs`: exposes the existing
  `without_scaling_factor` decomposition to the cut domain.
- No change to `cut_identity`/connector metadata (TODO 288 coordination).

## Included

- Multi-volume objects with one or more `MODEL_PART` solids plus modifiers, cut with
  `cut`/`cut_with_placement`/`cut_with_frame` and `cut_to_parts`/`cut_to_parts_with_frame`.
- Multi-instance objects cloned across result objects, with plate membership for each instance,
  placement/flip rotation reset, Z-rotation preservation for unselected instances, and
  `ensure_on_bed` drop.
- Native-backed public tests in both parity lanes slicing the saved post-cut project, including
  a modifier wholly outside the result object's bounding box and a painted input refusal.
- Non-intersecting modifiers are dropped from separate cut results per
  `delete_extra_modifiers` (`CutUtils.cpp:386-402`).
- Sources with any support, seam, MMU-segmentation, or fuzzy-skin paint are refused with
  `SliceError::InvalidInput` citing `CutUtils.cpp:293-305` and `Model.cpp:2179-2205` instead of
  silently dropping paint.

## Deferred

- Connectors, dowels, snaps, and dovetail grooves on multi-volume/multi-instance objects remain
  on the existing single-solid single-instance implementation and are rejected otherwise.
- Contour cut and painting remap remain deferred; painted multi-volume/multi-instance inputs are
  refused rather than cut without paint.
