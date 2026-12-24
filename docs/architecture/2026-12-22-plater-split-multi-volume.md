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
- Split to parts accepts every volume type; each result keeps the source type,
  config, region overrides, linear transform/offset and `name_N` suffix, sets
  the resolved source extruder, clears facet annotations, and leaves the other
  object volumes in place.
- Split-to-objects exposes `would_split_leave_floating_parts` (early false
  when the source object Auto Drop is off; otherwise `get_instance_min_z(0) >=
  0.05` on any result) and takes `keep_z` for the Yes answer. Yes disables
  Auto Drop on all results and lifts only below-bed results; No follows
  `load_model_objects` `ensure_on_bed(false)`. The web shows the upstream
  title/message Yes/No dialog (close/Escape counts No) and surfaces split
  refusals instead of swallowing them.
- Native-backed parity tests in `crates/ares-cli/tests/orca_parity/plater_split.rs`
  cover multi-volume + multi-instance, single-volume + multi-instance,
  non-model split-to-parts and both split-to-objects answers; probe
  `split.cpp` adds `objects-keep-z` and non-model `parts` fixtures.

## Deferred

- GUI selection, snapshots, undo, notifications, and printability refresh.
- Painted facet remapping for single-volume splits with keeping painting on
  (`saved_painting`, `restore_painting`; the current split path clears facet
  annotations), text/SVG volume reset, and source provenance reload.
- Assembly-transform adjustment (`Model.cpp:2330-2338`); no witness fixture
  carries an assembly frame.
- Modifier/negative retention (Native drops non-MODEL_PART volumes from
  results).
- Partial-instance selection.

## Chain 5: non-model split-to-parts and split-to-objects Auto Drop

### Source boundaries

- `ModelVolume::is_splittable` (`Model.cpp:2703-2710`): cached
  `its_is_splittable(this->mesh().its)` (`MeshSplitImpl.hpp:203`), a
  disconnected-patch test on the mesh independent of `ModelVolumeType`.
- `ModelVolume::split` (`Model.cpp:2965-3027`) and `ObjectList::split`
  (`GUI_ObjectList.cpp:3075-3130`).
- `Plater::priv::split_object` (`Plater.cpp:10987-11045`),
  `load_model_objects` (`Plater.cpp:10316-10400`), and
  `ModelObject::ensure_on_bed` (`Model.cpp:1896-1921`); prompt threshold
  `SINKING_MIN_Z_THRESHOLD = 0.05` (`Model.hpp:1968`).

### Per-type split-to-parts behavior

`ModelVolume::is_splittable` has no volume-type gate: every type is gated only
by the mesh's disconnected-patch test. `ModelVolume::split` also has no
volume-type gate; when the mesh has fewer than two non-empty parts with a
non-empty 3D convex hull it returns `1` without changing the object.

For every split part, `ModelVolume(object, *this, mesh)` copies the source
`ModelVolumeType` (`MODEL_PART`, `NEGATIVE_VOLUME`, `PARAMETER_MODIFIER`,
`SUPPORT_BLOCKER`, `SUPPORT_ENFORCER`), `config` (with a fresh config id),
linear `m_transformation`, `material_id`, `cut_info`, `emboss_shape`, and the
`name` base. The loop then sets `source = Source()`, zeros the volume offset,
recenters the new mesh with `center_geometry_after_creation()` and translates
it back by the original `get_offset()`, names it `name + "_" + (idx + 1)`,
sets `config["extruder"] = this->extruder_id()` (the volume's own nonzero
extruder, else the object's extruder, else 1) for every part without
incrementing, clears `m_is_splittable`, and resets the object volume's unique
id for the first part. `text_configuration` is reset. Paint annotations are not
copied by the new-mesh constructor: `save_painting()` returns data only when
`remap_paint`/`keep_painting` is true, the source `is_model_part()` and the
source is painted, and `restore_painting` remaps it for single-volume splits;
non-model volumes are never saved, so their paint annotations are cleared even
with keeping painting on. `max_extruders` is unused.

Chain 5 removes the former non-MODEL_PART refusal in `Project::split_volume`
and follows the source behavior for
`ParameterModifier`, `NegativeVolume`, `SupportEnforcer`, and `SupportBlocker`
(the existing model-part path stays unchanged).

`ModelVolume::split` drops split pieces whose convex hull has no vertices or
indices (flat sheets), then returns without changing the volume when no solid
piece remains. `is_splittable` remains the GUI refusal gate for “The target
object contains only one part and can not be split.”; it is not the count of
kept solid pieces, so one solid plus a flat sheet still splits to one named
`<name>_1` part, and two flat sheets leave the volume unchanged.

`ModelObject::split` keeps every piece with at least 3 triangles, so a flat
sheet with 4+ triangles becomes its own object. One resulting object only warns
and leaves the source object unchanged; zero resulting objects takes the
`Plater::priv::split_object` else branch and removes the source object.

### Split-to-objects Auto Drop answer

`Plater::priv::split_object` asks the GUI question only when the source object's
`auto_drop` is true and any result of `ModelObject::split` has
`get_instance_min_z(0) >= 0.05`. The message is “Disable Auto-Drop to preserve
Z positioning?\n”, caption “Object with floating parts was detected”, buttons
Yes/No; only `wxID_YES` sets `split_auto_drop = false` (No and closing the
dialog leave it true).

- Yes (`split_auto_drop = false`): `load_model_objects` sets `auto_drop = false`
  on every result and translates every instance by `-min(min_z(), 0)`, lifting
  only results below the bed; floating Z is kept.
- No/default (`split_auto_drop = true`): `load_model_objects` calls
  `ensure_on_bed(false)` on every result, translating all instances by
  `-min_z()` (the first instance's model-part minimum), grounding it.
- `ModelObject::split` creates each result through `Model::add_object()`, whose
  `auto_drop` default is true (`Model.hpp:405`), and `split_object` sets
  `auto_drop = true` on every result; No therefore always grounds every result.
- Core exposes a query that returns false without splitting when the source
  object's `auto_drop` is off, otherwise answers whether any result instance 0
  has `get_instance_min_z(0) >= 0.05`; the web app owns the Yes/No dialog and
  passes the answer to `split_to_objects`.
