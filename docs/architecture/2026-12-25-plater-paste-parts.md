# Plater part copy, cut, paste and deletion

TODO 324 chain 6: a source-cited rewrite of the part side of the selection clipboard and of the
part deletion (OrcaSlicer v2.5.0). Chain 2 has the object side (`clipboard_object.rs`,
`plater/clipboard.rs`); this slice adds `Volume` mode to the same clipboard.

## Upstream boundary

| Upstream | Rust |
| --- | --- |
| `Selection::update_type` (`Selection.cpp:2309-2449`) | `selection_type`, `plater/clipboard_parts.rs` |
| `Selection::copy_to_clipboard`, `cut_to_clipboard` (`:2107-2162`) | `copy_parts`, `cut_parts` |
| `Selection::paste_volumes_from_clipboard` (`:3224-3291`) | `paste_parts`, `Project::paste_volumes` |
| `Selection::erase` (`:1893-1996`), `ObjectList::delete_from_model_and_list` (`GUI_ObjectList.cpp:4490-4558`) | `delete_volumes` |
| `ObjectList::remove` (`GUI_ObjectList.cpp:4660-4713`) | `remove_parts` |
| `ObjectList::del_subobject_from_object` (`:2998-3057`) | `delete_part` |
| `ModelObject::delete_volume`, `sort_volumes(true)` (`Model.cpp:1457-1552`) | `project/domain/clipboard_volume.rs` |
| `ModelObject::ensure_on_bed(true)` (`Model.cpp:1896-1921`) | `plater/selection/sync.rs` |
| `ModelObject::input_file` (`Model.hpp:387`) | `ProjectObject::input_file`, `ProjectArchive::input_file` |

## What a selection of parts is

`update_type` decides the mode before any clipboard step:

- **Full**: every part of every instance of the selected objects, or whole instances of one object.
  The mode becomes `Instance`, so copy, cut, paste and erase treat it as objects. The only part of an
  object is therefore always the object.
- **Volumes**: solids alone, or non-solids alone, of one instance.
- **Mixed**: everything else, such as a solid with only some of the modifiers, or parts of several
  objects.

The object list selects a part row in instance 0.

## Paste

The parts of the first clipboard object are added to the selected instance's object, get new ids and
are sorted by type. They keep their offset when the source and the destination have the same
`input_file` and `isApprox` instance matrices without offset (squared norms, relative 1e-24).
Otherwise

    offset = (offset - total_bb.center())
           + dst_matrix.inverse() * ((dst.max.x, dst.min.y, dst.min.z) + 0.5 * total_bb.size() - dst_offset)

- `total_bb` is a transformed box: the corners of each part's own mesh box through the part matrix. It
  is not the box of the transformed mesh, and it leaves out the source instance matrix.
- `dst` (`instance_bounding_box`) is the exact box of the destination's transformed solids.

`input_file` is the path of the loaded file, the same for all its objects (`Model.cpp:567`). It is kept
by copy, paste and clone, and is empty after a split, a cut or an assembly. Two objects without one
match. A session is loaded from bytes without a path, so a 3MF is known by the checksum of its central
directory (which has the name, size and checksum of every entry) and its length:

| Source and destination | Native | Ares |
| --- | --- | --- |
| two objects of one 3MF, also with a mesh file each | same path | same |
| the same 3MF loaded twice | same path | same |
| two different 3MFs | other path | other |
| a copy of a 3MF under another name | other path | same |
| a 3MF saved over itself and loaded again | same path | other |
| two STL, STEP or AMF files | by path | by file name |

## Deletion

What Native does in the cases with no solid left:

- **All parts of an object**: the selection is Full, so a cut or "Delete Selected" removes the object.
  The clipboard then holds an object and a paste adds an object.
- **The last solid alone, with modifiers left**: the copy is made, the deletion is refused with
  "Deleting the last solid part is not allowed." and the model stays as it is.
- **The last solid and some of the modifiers**: Mixed. Parts go from the highest index down until the
  solid is refused, so the selected modifiers behind it are gone.
- **All part rows with the Delete key of the object list**: `ObjectList::remove` goes row by row, past
  a refusal, and stops when one volume is left, which has no row. One solid stays.

| Action | Path |
| --- | --- |
| Delete key in the object list | `dispatch_shortcut` (`GUI_ObjectList.cpp:1882`) to `ObjectList::remove` |
| Delete in the context menu | `append_menu_item_delete` (`GUI_Factories.cpp:584-595`) to `Selection::erase` |
| Delete Selected in the Edit menu | `MainFrame.cpp:3243` to `Selection::erase` |
| Cut | `cut_to_clipboard` to `Selection::erase` |

Further rules:

- A Mixed selection in an object with several instances removes the touched instances, not parts.
- A solid or negative volume of a cut object is refused with the cut correspondence message.
- When one volume is left, its matrix moves into every instance, it gets a new id, and its settings
  replace the object's.
- After every paste and deletion `Plater::changed_object` puts the object on the bed
  (`ensure_on_bed(true)`, `Plater.cpp:22299-22305`) if Auto Drop is on: with one solid from any height
  unless it sinks into the bed, with several only from below the bed, up to z = 0.05.
- `erase` ends in `ensure_not_below_bed` (`Selection.cpp:3159-3193`). It moves the `GLVolume`s, and
  only `do_move` would write them to the model, which `erase` does not call; nothing to port.

## Web

Copy, cut, paste and deletion of parts run through the queue of the object clipboard
(`web/app/src/state/clipboard.ts`), and read the selection inside it. "Delete Selected" and the part
menu's Delete use `delete_volumes`; Delete and Backspace use `remove_parts` and then select the object.
A refusal can follow deletions, so the scene is read again after one.

## Differences and deferred

- Pasted parts and the parts of an edited object get their own mesh key, as after a split to parts, so
  a saved file stores a pasted mesh again, with 0 for a source offset the loaded file did not have.
- "Invalidate cut info" and "Delete all connectors", the other answers for a cut object, are deferred;
  the deletion itself is refused with every answer.
- Copying settings and layer ranges in the object list (`GUI_ObjectList.cpp:1309-1420`, `:1778-1815`).
- A selection of object and part rows together has no clipboard action.

## Tests

`plater_paste_parts` works the offsets out by hand from the formula: for a turned, scaled and mirrored
destination, for a turned part (which separates the two boxes), for a turned copy of the same file,
for a split piece and for two files with equal matrices. `plater_erase_parts` covers the deletion cases above. The `orca_parity` cases slice
the saved project against Native after a paste (the file keeps 9 digits of the offset -19/3), and the
live session as well after a deletion down to one part, one of them against a hand-written project with the part's walls, turn and height. `platePasteParts.spec.ts` covers the web actions.
