# Plater part copy, cut, paste and volume erasure

TODO 324 chain 6, source-cited rewrite of the remaining `libslic3r`/GUI seam for
`Selection.cpp` part clipboard operations and Delete Selected on volume rows.
Chain 2 already implements object copy/cut/paste (`clipboard_object.rs`,
`plater/clipboard.rs`); this slice extends the same clipboard to the upstream
`Volume` mode and adds volume erasure.

## Upstream boundary

- Copy/cut: `Selection::copy_to_clipboard` (`Selection.cpp:2113-2162`) and
  `Selection::cut_to_clipboard` (`:2107-2111`). The selected volume rows of the
  first selected instance are copied into one clipboard `ModelObject` with new
  volume IDs; object metadata is copied as in object mode; `m_clipboard.set_mode(m_mode)`
  records `Volume` (`Selection.hpp:113-140`).
- Paste: `Selection::paste_from_clipboard` (`:2164-2186`) dispatches `Volume`
  mode to `Selection::paste_volumes_from_clipboard` (`:3224-3291`). It requires
  a destination object and instance (`get_object_idx`, `get_instance_idx`),
  takes `m_clipboard.get_object(0)`, and for every source volume calls
  `dst_object->add_volume(*src_volume)` plus `set_new_unique_id()`.
  `from_same_object` is `src_object->input_file == dst_object->input_file` and
  source/destination instance linear matrices without offset are approximately
  equal (`get_matrix_no_offset`). For another object or another linear matrix,
  volumes are shifted by
  `(v->offset - total_bb.center()) + dst_matrix.inverse() * (Vec3d(dst_instance_bb.max.x, dst_instance_bb.min.y, dst_instance_bb.min.z) + 0.5 * total_bb.size() - dst_instance->offset)`.
  `total_bb` is the union over every copied source volume of
  `volume.mesh().bounding_box().transformed(volume.get_matrix())`: the local
  mesh AABB's 8 corners transformed by the volume matrix, not the exact
  transformed mesh (and without the source instance matrix). `dst_instance_bb`
  is `ModelObject::instance_bounding_box(dst_instance)` over model parts using
  `TriangleMesh::transformed_bounding_box(inst_matrix * volume.get_matrix())`,
  which transforms every mesh vertex (exact transformed mesh AABB), including
  the instance offset. The GUI refresh is
  `ObjectList::paste_volumes_into_list` (`GUI_ObjectList.cpp:1465-1486`).
- Erase: `Selection::erase` (`Selection.cpp:1893-1996`) volume-only selections
  take the final `else` branch: build `itVolume` items, call
  `delete_from_model_and_list(items)`, then `ensure_not_below_bed()`.
  `delete_from_model_and_list` takes the "Delete selected" snapshot, walks
  items in reverse, and calls `del_subobject_from_object`. A model part is
  refused when `solid_cnt == 1` (`GUI_ObjectList.cpp:3013-3021`) with the error
  “Deleting the last solid part is not allowed.”; `del_subobject_from_object`
  returns false, and the vector loop returns immediately (already processed
  items remain deleted, later items are skipped). Mixed selections promote a
  sole-volume object to `itObject` (`:1925-1975`).
- Plater/keys/snapshots: `Plater.cpp:22497-22526` copy/cut/paste entry points,
  gate `:24002-24023`, shortcuts `Shortcuts.cpp:81-83`; snapshots
  "Cut Selected Objects" and "Paste From Clipboard" (copy has none).

## Native cut behavior to preserve

- Cutting all parts of an object: copy first fills the clipboard with all
  selected volumes; erase walks `itVolume` items in reverse, deleting non-solid
  parts and all but the lowest-index solid part, then refuses the last solid
  part with “Deleting the last solid part is not allowed.” and leaves that
  solid part in the object (the clipboard still holds the copied volumes).
- Cutting the last solid part while modifiers remain: only that solid is
  selected; copy fills the clipboard with it, erase refuses the deletion with
  the same message, and the model is unchanged. Cutting only modifiers deletes
  them and leaves the solid part.

## Included

- Core clipboard mode `Volume` alongside existing object mode; copy selected
  volume indices of an object (first selected instance), cut copy+erase, paste
  into the selected instance using the exact same-object test and other-object
  offset formula above, fresh volume IDs, plate/session notifications.
- Core volume erase for Delete Selected on volume rows (all-volume selections),
  the last-solid refusal/message and partial reverse-order deletion semantics,
  with `ensure_not_below_bed`.
- WASM protocol/clipboard bindings, web clipboard mode, Ctrl+C/X/V and Edit menu
  for selected volume rows, part context menu/Delete Selected, refresh and undo
  snapshots. Web clipboard actions run through the serialized queue from
  release commit `ffc18fa34d` (`web/app/src/state/clipboard.ts`); part copy, cut,
  paste and delete read the selection inside that queue like object actions.

## Deferred

- Copying object/volume settings and layer ranges through the object list
  (`GUI_ObjectList.cpp:1309-1420`, `:1778-1815`; decision 3).
- Split/assemble paint/facet edge cases already deferred in chain 8c.
- Mixed object/instance and volume row selection promotion in `Selection::erase`
  (`:1925-1975`); the web keeps volume-row and instance-row deletion paths
  separate.
- Object-mode paste behavior changes; it remains the chain 2 path.

## Tests and reference

No new Native probe (decision 1). Core tests cover mode round-trip, new IDs,
same-file/same-matrix paste, same-file/other-rotation paste taking the offset
branch, other-object offset with a rotated, scaled and mirrored destination
instance whose expected offset is worked out by hand from the formula, a
rotated part distinguishing `total_bb`'s transformed box from exact transformed
mesh, and the two cut/erase refusal cases above. Browser E2E compares the core
oracle scene and exercises the new WASM clipboard payload; parity slices the
saved project with Native and Ares.
