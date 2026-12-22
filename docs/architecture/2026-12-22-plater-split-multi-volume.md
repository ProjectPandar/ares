# Split to objects on multi-volume and multi-instance objects

This specification ports the model-data behavior of OrcaSlicer’s Split to objects
for objects with multiple volumes or multiple instances. The source boundary is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `ModelObject::split` (`src/libslic3r/Model.cpp:2220-2347`) treats an object as
  multi-volume when `volumes.size() > 1` (`:2226`). In that branch it skips
  non-MODEL_PART volumes and takes each MODEL_PART volume’s mesh and matrix
  (`:2231-2232, 2255-2261`); a single-volume object splits disconnected shells
  through `TriangleMesh::split` (`:2238-2254`).
- For every result, `new_object->name` is the volume name when that volume
  produced one mesh (`:2289-2292`), else the object name plus a per-volume
  counter (`:2294-2297`). The result config starts from the object config,
  applies the volume config with overwrite (`:2299-2300`), and resets the new
  volume config (`:2322-2323`).
- Every original `ModelInstance` is copied to the result (`:2304-2306`). Adding
  the copied volume centers its mesh and adds the local bounding-box centre to
  the volume offset (`ModelObject::add_volume`, `Model.cpp:1432-1441`;
  `ModelVolume::center_geometry_after_creation`, `Model.cpp:2793-2809`).
- For each copied instance, the volume offset is rotated/scaled into the
  instance offset: `shift = instance_matrix_no_offset * volume_offset;
  instance.offset += shift` (`Model.cpp:2325-2329`), and the result volume
  offset is zeroed (`:2341`). Multi-volume facet annotations are copied
  unchanged (`:2309-2316`); single-volume paint remapping stays out of scope.
- `Plater::priv::split_object` (`src/slic3r/GUI/Plater.cpp:10987-11045`)
  removes the source object (`:11030`), loads all results in one call
  (`:11032-11035`), and auto-drops each result (`load_model_objects`,
  `Plater.cpp:10316-10410`). Selection and printability refresh are GUI-only
  (`:11037-11043`).

## Ares destination

- `crates/ares-core/src/project/domain/split.rs` owns `Project::split_object`
  and `Project::split_volume`: volume selection, whole-volume centering for the
  multi-volume branch, instance copying/shifting, result metadata/config,
  fresh object/volume IDs, model object order, and plate identity replacement.
- `crates/ares-core/src/plater/split.rs` owns `PlaterSession::split_to_objects`
  and `split_to_parts`: preserving every source instance’s plate and
  unprintable membership across all results, auto-drop grounding, and carrying
  split-to-parts objects into session slicing.

## Included

- Multi-volume split to objects yields one result per MODEL_PART volume with a
  centered unchanged mesh, the source volume’s linear transform, fresh IDs and
  volume names, and object metadata plus volume region overrides.
- Single-volume split still separates disconnected shells.
- Both branches copy every source instance to every result and shift each
  instance by its own linear matrix times the result volume offset.
- The source object is removed and results are appended, matching Native’s
  remove-then-load order; model object ids and every plate identity are
  rewritten, and all live plate/unprintable instance memberships move to every
  result. Results are grounded by Native `ensure_on_bed(false)` semantics.
- Native-backed parity tests in `crates/ares-cli/tests/orca_parity/plater_split.rs`
  cover multi-volume + multi-instance and single-volume + multi-instance split,
  asserting result count, ids, names, centered meshes, transforms and plate
  membership, and comparing Native slicing of the saved post-split project with
  Ares slicing the session edits.

## Deferred

- GUI selection, snapshots, undo, notifications, and printability refresh.
- Painted facet remapping for single-volume splits (`saved_painting`,
  `restore_painting`), text/SVG volume reset, and source provenance reload.
- Assembly-transform adjustment (`Model.cpp:2330-2338`); no witness fixture
  carries an assembly frame.
- Modifier/negative retention (Native drops non-MODEL_PART volumes from
  results).
- Partial-instance selection and the interactive “disable auto-drop” dialog.
