# Picking a plate on the 3D view

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Upstream source boundary

- **The plate body is a pick target on the Prepare canvas.** `PartPlate::register_raycasters_for_picking`
  (`GUI/PartPlate.cpp:3025-3031`) registers the plate triangles with action 0. A left release over
  that hit calls `Plater::select_plate_by_hover_id` only when `m_canvas_type == CanvasView3D`
  (`GUI/GLCanvas3D.cpp:5532-5539`), so the Preview canvas never changes the current plate through
  this path. `Plater::select_plate_by_hover_id` (`GUI/Plater.cpp:23411-23428`) dispatches action 0 to
  `PartPlateList::select_plate` (`GUI/PartPlate.cpp:6997-7046`).
- **The Preview canvas has no picking at all.** `m_picking_enabled` starts as `false`
  (`GUI/GLCanvas3D.cpp:1664`) and only the View3D (`GUI_Preview.cpp:94`) and assemble view
  (`:795`) canvases switch it on; `_picking_pass` returns at once while it is false
  (`GLCanvas3D.cpp:8109`) and the empty-space deselect branch also requires it (`:5526`). A click in
  Preview therefore neither selects nor deselects an object and does not pick a plate; the web
  Preview canvas leaves both `onPick` and `onPickPlate` unset.
- **What an empty-plate click does.** `PartPlateList::select_plate` always makes the clicked plate
  current, even when it is already current; it takes a snapshot only when the index changes
  (`PartPlate.cpp:7006-7009`), sets `m_current_plate` and the selected state (`:7011-7017`), updates
  the bed position (`:7024-7027`) and returns `0`. `GLCanvas3D.cpp:5538-5539` then deselects every
  object when no volume is hovered and the current gizmo is not MeshBoolean. A click on an empty
  plate therefore selects that plate (including the current plate) and clears the object selection;
  a click on empty space with no plate hit instead only deselects (`GLCanvas3D.cpp:5524-5527`).
- **Only a downward camera picks the bed.** `SceneRaycaster.cpp:222-225` tests `EType::Bed` in
  `EHitMode::Picking` only when `camera.is_looking_downward()`; `GUI/Camera.hpp:174` defines that as
  `get_dir_forward().dot(Vec3d::UnitZ()) < 0.0`. The bed is tested before volumes and the closest
  hit wins (`SceneRaycaster.cpp:220-225`), so from below the bed is not a candidate and cannot hide
  an object from the click. `GLCanvas3D.cpp:8119-8168` fills `m_hover_plate_idxs` only from that
  `EType::Bed` hit.
- **The layer-height tool keeps its clicks.** While `is_layers_editing_enabled()` is true
  (`GLCanvas3D.hpp:1087`, set by `enable_layers_editing` at `GLCanvas3D.cpp:2356-2360`), the
  left-up branches for empty-space deselect and plate select are skipped (`GLCanvas3D.cpp:5524`,
  `5532-5539`), as is the right-up branch (`:5541`); the layer-editing release branch at
  `:5496-5500` accepts its own changes instead. A click outside the layer-height bar therefore
  neither switches the plate nor clears the object selection.

## Web destination

- `web/app/src/viewport/bed.ts` tags each plate surface with its plate index;
  `web/app/src/viewport/picking.ts` raycasts the plate surfaces only when the camera looks downward
  (`getWorldDirection().z < 0`), only when plate picking is enabled (the Prepare canvas), and only
  when no closer object is hit. The closest hit chooses the object or the plate.
- `web/app/src/viewport/Viewport.ts` exposes `onPickPlate` and `setPlatePicking`/`setLayerEditing`;
  `ViewportView.tsx` enables plate picking only on the editable Prepare canvas, selects the plate and
  clears the object selection through `selectObject(null)` + `selectPlate(index)`, and turns layer
  editing on while the Variable layer height popup is open. In layer editing a left click on an
  object still selects it, while a click on the plate or empty space leaves the selection and current
  plate alone.
- `data-plate-picks` is rewritten only when the camera matrix, canvas size or plate origins change,
  not on every drawn frame.

## Verification

`web/e2e/platePick.spec.ts` covers the Prepare bed click (including the empty-plate rule), the
Preview click that must not switch plates, the below-bed object click, and the layer-height tool's
canvas clicks.
