# Plater cut info: invalidate it or delete the connectors

A source-cited rewrite of the answers Native gives for a solid, negative volume or connector of a cut
object (OrcaSlicer v2.5.0). The deletion of parts itself is in `2026-12-25-plater-paste-parts.md`.

## Upstream boundary

| Upstream | Rust and web |
| --- | --- |
| `ObjectList::del_from_cut_object` (`GUI_ObjectList.cpp:2969-2996`) | `SliceError::CutCorrespondence`, `CutPartDialog.tsx` |
| `ObjectList::invalidate_cut_info_for_object` (`:3690-3708`), `ModelObject::invalidate_cut` (`Model.cpp:2102-2107`) | `invalidate_cut_info`, `plater/cut_info.rs` |
| `ObjectList::delete_all_connectors_for_object` (`:3720-3754`), `ModelObject::delete_connectors` (`Model.cpp:2109-2115`) | `delete_all_connectors`, `plater/cut_info.rs` |
| `can_add_volumes_to_object` (`:4362-4379`), the connector filter (`:4408-4410`), the "Cut connectors" item (`:4134-4142`) | `ObjectCut.tsx` |
| `MenuFactory::append_menu_item_invalidate_cut_info` (`GUI_Factories.cpp:1660-1682`) | `ObjectCut.tsx` |

## The question

The part is not deleted by any answer; after "Invalidate cut info" the user deletes it again. The title
names the kind of part. "Delete all connectors" is offered for a connector only. Refusing the last solid
comes before the question.

## The two actions

Both act on every object with the same cut: equal id, checksum and connector count
(`CutObjectBase::is_equal`).

- **Invalidate cut info**: the objects are no longer cut objects. Every volume stays, and connectors
  become plain parts and negative volumes.
- **Delete all connectors**: the connectors go, from the highest object and volume down. An object left
  without a solid, such as a pin, goes too. The others are put on the bed as after any change of parts.
  The cut stays valid. When one volume is left its matrix moves into the instances, but unlike a deletion
  in the object list it keeps its settings.

## Object list

A cut object lists its connectors as one "Cut connectors" row, and has part rows only with more than one
other volume or one that is not a solid. The row's Delete and its button open the question. "Invalidate
cut info" is the first item of a cut object's menu.

## Differences and deferred

- Native applies the answer to the selected row, and with several rows selected it does nothing. Ares
  applies it to the object of the refused part.
- The Delete key on several part rows asks for each part in Native; Ares asks once, for the first
  refused part.
- Deleting a whole cut object asks nothing and leaves the other objects of the cut as they are; Native
  warns and invalidates them (`Plater.cpp:10750-10772`).

## Tests

`plater_cut_info` covers which objects each action reaches, the reloaded file, the pins and the settings.
The `orca_parity` cases slice a cut without its connectors against Native's slice of the same cut made
without any, and an invalidated cut after its peg is deleted. `plateCutInfo.spec.ts` covers the dialog,
the row, the menu item and undo.
