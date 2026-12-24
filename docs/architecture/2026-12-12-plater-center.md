# Native plater Center action

This specification ports the model-data behavior behind OrcaSlicer's Center
object menu action for one object in instance mode. The source boundary is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

The Center menu item enters `Plater::center_selection` at `Plater.cpp:22405`,
then `Plater::priv::center_selection` at `Plater.cpp:10931-10934`,
`View3D::center_selected` at `GUI_Preview.cpp:190-195`, and
`GLCanvas3D::do_center` at `GLCanvas3D.cpp:6025-6031`, which calls
`Selection::center`.

1. `Selection::center` (`Selection.cpp:539-552`) takes the selected plate from
   `PartPlateList::get_selected_plate`, computes
   `distance = (plate_center.x - bbox_center.x, plate_center.y - bbox_center.y, 0)`
   and calls `move_to_center(distance)`. The Z shift is always zero.
2. The plate centre is `PartPlate::get_center_origin` (`PartPlate.cpp:4258-4268`):
   the centre of the plate bounding box. The plate bounding box carries the
   plate's own offset, so on later plates the centre is offset by that plate's
   origin; `PartPlateList::get_selected_plate` (`PartPlate.cpp:6906`) selects
   the current plate.
3. `move_to_center` (`Selection.cpp:1246-1275`) in Instance mode adds the
   displacement to the instance offset of every fully selected instance
   (`set_instance_offset(position + displacement)`, `:1265-1268`); a partially
   selected instance moves its volume offset instead (`:1270-1271`). The
   model write-back is `ModelObject::translate_instances` /
   `translate_instance` (`Model.cpp:1923-1935`):
   `instance->set_offset(instance->get_offset() + vector)`.
4. `GLCanvas3D::do_move` after the move writes the offsets to the model and
   grounds every floating Auto-Drop instance in the scene
   (`GLCanvas3D.cpp:5674-5688, 5762-5777`), selected or not.
5. The menu item's enable predicate (`GUI_Factories.cpp:2401-2420`) is exact:
   the item is enabled only when the selection bounding-box centre differs
   from the plate centre in X or Y. `append_menu_item_center` is added to the
   object menu (`GUI_Factories.cpp:1761`), the part menu (`:1872`) and the
   multipart selection menu (`:2224`).

The selection bounding box is `Selection::get_bounding_box`
(`Selection.cpp:994-1006`): for every selected GLVolume it merges
`GLVolume::transformed_convex_hull_bounding_box()` (`3DScene.cpp:479-493`).
For a model-part volume that box is the volume's convex hull mesh through
the world matrix (`m_convex_hull->transformed_bounding_box(trafo)`, hull
shared from `ModelVolume::get_convex_hull_shared_ptr` at `3DScene.cpp:925`);
when no hull exists it falls back to the volume's local bounding box corners
through the same matrix. The local hull corners are mesh vertices, so the
merged box is the axis-aligned box over every hull vertex in world
coordinates (`Model.cpp:2811` calculates the hull).

## Rust destination

`PlaterSession::center_object(object)` centers one object in instance mode:

- The source box is the object's selection bounding box: every model-part
  volume's mesh vertices through its instance × volume matrix, merged over
  all instances of the object. This is the same per-volume hull box upstream
  merges: a hull vertex set transformed gives the same extremes as the mesh
  vertices for the translation this action applies, and the box is taken
  before the shift.
- The target is the centre origin of the object's own plate
  (`PlateList::center_origin`, the `PartPlate::get_center_origin`
  counterpart), including that plate's origin offset. An object on no plate
  or on the unprintable plate is refused.
- Every instance of the object receives the same XY displacement
  (`target - bbox centre`, z = 0) as an instance-offset translation, so the
  whole object moves and its relative placement is preserved. The live
  instance and its imported copy move together through the existing
  instance-transform setter.
- When the bounding-box centre already equals the plate centre in X and Y,
  no instance offset changes, matching the upstream enable predicate, and
  the follow-up `drop_after_alignment` still grounds every floating
  Auto-Drop instance in the scene. The web menu item is enabled for a
  selected object on a plate; the exact-equality check lives in core.

The WASM `PlaterSession` binding adds a `centerObject` method beside the
existing split bindings. The worker protocol carries the action, the public
TypeScript declaration exposes it, and the web object menu's Center item
calls it through the session state layer, which refreshes the scene from
the returned layout like the other instance edits.

## Oracle and tests

The standalone oracle is `tools/chain-probe/center.cpp`. It loads a 3MF
through `Model::read_from_archive`, applies the displacement above to the
first object, stores the result with `store_bbs_3mf`, reloads it, and slices
the whole model through `Print`. The fixture is the split fixture with the
build-item instance translation moved off centre. The parity tests drive
the public web session, center the object, and compare the instance matrix
and the whole G-code against the probe in both official and seeded lanes.

## Deferred scope

- Multi-object and multi-instance selections, `Selection::center_plate` for
  a chosen plate, and volume-mode centering of a partially selected
  instance (`Selection.cpp:1270-1271`).
- The Align/Distribute submenu.
- Merge to multipart object and Fill bed.
- GUI snapshots, selection and notification work around the action.
