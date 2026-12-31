# TODO 807: object-list multi-selection (table before code)

Original: `src/slic3r/GUI/GUI_ObjectList.cpp` (`wxDataViewCtrl`, `wxDV_MULTIPLE`), at v2.5.5
`3c88cf761e`. Current Ares: `web/app/src/sidebar/ObjectList.tsx`,
`web/app/src/state/filamentAssignment.ts::chooseFilamentTarget`, `state/layerRanges.ts`,
`state/selection.ts`, `viewport/ViewportView.tsx`.

| # | Case | Original (2.5.5) | Ares today |
|---|------|------------------|------------|
| 1 | Shift+click object 1 -> object 4 | Native wx range over visible rows, including plate rows and expanded parts (`GUI_ObjectList.cpp:225-300`; `m_last_selected_item` with Shift); `selection_changed` runs, then `fix_multiselection_conflicts` (`:5621-5693`). Parts/layers must share the first part's object; objects/instances stay object mode and children of selected objects are removed; message only when check fails; range ends at clicked row. | `cmdDown` only checks Ctrl/Meta (`shell/keys.ts`); Shift is treated as plain click: object 4 replaces the selection. Plate rows select the plate and clear selection; no range. |
| 2 | Shift+click between two parts of one object / parts of two objects | Same object: range of visible part rows of that object, valid part selection. Two objects: `check_last_selection` refuses (`:5582-5607`); without Shift the last item is unselected and "Selection conflicts" is shown; with Shift the message is deferred to the end and `fix_multiselection_conflicts` keeps only selected parts of the first object's parent (`:5632-5650`). | No range; `chooseFilamentTarget` toggle for a part of another object keeps the previous parts of the first object (`filamentAssignment.ts:115-138`); no conflict dialog; plain Shift click replaces selection. |
| 3 | Ctrl+click part then object; object then part | First part: mode Volume. Then object: `check_last_selection` sees `itObject` in Volume mode -> conflict; without Shift unselects last + Info window with `Selection conflicts` and `If the first selected item is a part, the second should be a part in the same object.`; with Shift keeps selection for `fix_multiselection_conflicts` and shows the window only after conflict fixing. First object: mode Instance. Then part: `itVolume` in Instance mode -> conflict; text `If the first selected item is an object, the second should also be an object.`; same unselect/window rules (`:5582-5607`). | Ctrl+click part then object adds both to `filamentSelection` (`targets = [...previous, target]`); object then part also adds both. No conflict window; Viewport highlights both. |
| 4 | Object row + its own part row | Both may be selected by Ctrl/Shift. `fix_multiselection_conflicts` in instance mode removes the parent when a child is selected (`:5668-5677`: if parent selected, unselect parent), and unselects descendants when the parent stays; volume rows are unselected from selection, mode becomes Instance. | Ctrl+click own part after object adds `{object}` and `{object, volume}` together; both rows show selected; canvas receives both targets. |
| 5 | Height ranges / Layers row / instance rows | Layers use `smLayer`; mixing with volumes/objects is a conflict (`check_last_selection`), part/layer rows of different objects conflict; layers of the same object range. Instance rows use `smInstance`; instances of one object select the object range; instances of two objects conflict in Volume/Layer modes, valid as object/instance selection; `fix_multiselection_conflicts` converts instance+volume mix (parent/child rules above). | Height range clicks use `layerRangeSelection` and clear `filamentSelection` (`state/layerRanges.ts`) so no mixing; instance rows Ctrl-toggle add `{object, instance}` targets and can mix with object/part targets; no conflict check; no range. |
| 6 | Plate rows | Clicking a plate row selects that plate (or sliced plate in Preview), deselects all objects/plates' object selection (`GUI_ObjectList.cpp:285-297`), does not enter multi-selection. | Clicking a plate row calls `selectPlate(index)`; context menu clears `selectedObject`, `selectedInstance`, `filamentSelection` (`ObjectList.tsx:255-265`); plain click currently does not clear filament selection (existing behavior). |
| 7 | Up/Down, Shift+Up/Down, Ctrl+A in list, Escape | Native wxDataViewCtrl keyboard navigation moves the current row; Shift extends the native range; Ctrl+A selects all rows/objects in object mode; Escape clears (global shortcut). | No list key navigation for Up/Down; Ctrl+A is global Select All Plates (selects all objects), Escape clears selection; Shift+Up/Down has no range. |
| 8 | 3D view afterwards (`update_selections_on_canvas`) | `part_selection_changed` / `update_selections_on_canvas` pushes list selection into `Selection`; object/instance selection highlights whole copies/objects, part selection highlights only those volumes, layer selection highlights its slice/hint; cube/plate frames follow the list. | `viewport.setSelected(selectedObject, ..., selectedInstance, coordinates, selectedTargets)` applies `filamentSelection` targets via `applySelectionMaterials`; mixed targets highlight each target; layer ranges use separate `layerRangeHint`; no list-origin selection update beyond store state. |

## Notes for the port
- State needed for Shift range: last clicked visible row (including plate/object/part/instance/height rows) and the visible row order; Ctrl/Meta toggles one row; Shift selects the visible range from `m_last_selected_item` to the click.
- Conflict handling after the native selection: mode determined by first selected row (`update_selection_mode`), then `check_last_selection` (defer message when Shift held), then `fix_multiselection_conflicts` (keep first object's parts/layers or instance/object parent/child rules), then show deferred `Selection conflicts` dialog; `update_selections_on_canvas` after.
- Ares today has no range and no conflict dialog; part conflict filter only covers `chooseFilamentTarget(..., "toggle")` for a new part of another object.

## Corrected rules (COORD review, 1 Jan)
The original is a GtkTreeView with multiple selection:
- **A Raw selection**: plain click selects only this row, anchor = clicked; Ctrl/Cmd+click toggles only this row, anchor = clicked; Shift+click selects all VISIBLE rows between anchor and clicked, dropping the old selection; Ctrl+Shift+click adds the range; anchor stays in both Shift forms.
- **B Mode** (`update_selection_mode`): set only when at most one row is selected: part -> Volume, range -> Layer, everything else -> Instance. With more rows the first row's mode stays.
- **C Conflicts** (`check_last_selection`): a part in Instance mode, a range outside Layer mode, an instance row outside Instance mode, or a part/range of another object in Volume/Layer mode is a conflict. An OBJECT row is never a conflict. Without Shift the clicked row is unselected again and the Info window appears ("Selection conflicts" + empty line + `If the first selected item is an object, the second should also be an object.` for Instance mode, otherwise `If the first selected item is a part, the second should be a part in the same object.`; title `OrcaSlicer - Info`); nothing else happens. With Shift the selection is repaired by D first, then the window appears.
- **D Repair** (`fix_multiselection_conflicts`), only with more than one row: Volume/Layer mode keeps only selected parts/ranges of the first part's object, silently dropping object rows; Instance mode lets an object row win over all rows below it (its parts, instances, ranges are unselected), and a part row never stays.
- **E Ctrl+A in the list** (`select_item_all_children`): nothing or an object selected -> all objects; a part / instance / range selected -> all of its kind in the same object.

Corrections to the table above: case 1 shift object1 -> object4 yields objects only, no window; case 2 same object yields the parts of the range, two objects yields the first object's parts with Shift + window or the clicked part refused with Ctrl + window; case 3 part then object keeps the part alone with NO window, object then part is refused with a window; case 4 object then its own part is refused with a window, Shift from object to its own part keeps the object + window.
Shift from the plate 1 object A to the object on plate 2: the original's repair takes all children of the plate row and unselects all objects on that plate; this is NOT copied in Ares: an Ares range passes over plate rows and selects the objects of both plates.

### Clicks in the real 2.5.5 window (Linux build)

Plate 1: objects A, B (parts B1, B2), C. Plate 2: object D. One plain click, then one click with a key.

| Clicks | Selected afterwards | "Selection conflicts" window |
|---|---|---|
| A, Shift+C | A, B, C (not the parts between them) | no |
| A, Ctrl+C | A, C | no |
| B1, Shift+B2 | B1, B2 | no |
| B1, Shift+C | B1, B2 | no |
| B, Shift+B2 | B | yes, "If the first selected item is an object, the second should also be an object." |
| B, Ctrl+B1 | B | no |
| A, Ctrl+B1 | A | no |
| B1, Ctrl+A | nothing | no |
| A, Shift+D | A, B, C and the row "Plate 2", not D | no |

The Linux build does not know which row was clicked when Ctrl adds a second one: wxGTK sends the
selection event without an item as soon as more than one row is selected (`GUI_ObjectList.cpp:263-300`),
so `check_last_selection` returns early (`:5562`) and `fix_multiselection_conflicts` looks for the
parts below the wrong parent (`:5640`). That is why Ctrl never shows the window there, and why
"B1, Ctrl+A" ends with an empty selection. The Windows build passes the clicked row. Ares follows the
rules C and D with the clicked row known: "A, Ctrl+B1" and "B, Ctrl+B1" are refused with the window,
"B1, Ctrl+A" keeps B1.

The last line comes from the plate row inside the range: the repair unselects all children of a
selected plate row, also the clicked object. Ares does not copy this: a range passes over plate rows
and selects the objects of both plates.

Window screenshots: `1-shift-A-C.png` through `8-ctrl-B-B1.png` (the conflict window with its one "OK"
button is `7-shift-B-B2.png`).

The app keeps ONE selected height range; Shift/Ctrl over several ranges keeps the last one, while the original deletes and edits several ranges at once.
