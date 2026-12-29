# Picking a plate on the 3D view

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

- **The plate body is a pick target.** `PartPlate::register_raycasters_for_picking`
  (`GUI/PartPlate.cpp:3025-3031`) registers the plate triangles with action 0
  (`picking_id_component(0)`). A left release over a plate body while no volume is
  hovered selects that plate (`GUI/GLCanvas3D.cpp:5532-5538`), and
  `Plater::select_plate_by_hover_id` (`GUI/Plater.cpp:23411-23423`) calls
  `PartPlateList::select_plate` for action 0. The click also deselects objects
  (`GLCanvas3D.cpp:5538`).
- **The sidebar follows the current plate.** The sidebar's filament grouping panel
  reads the current plate (`web/app/src/state/plateGrouping.ts`), so the selected
  plate's grouping is shown after the 3D pick, including the v2.5.5 plate filament
  list from `PartPlate::get_extruders`.

## Web

`web/app/src/viewport/bed.ts` tags each plate surface with its plate index;
`web/app/src/viewport/picking.ts` tests the plate surface when no closer object is
hit and reports the plate; `web/app/src/viewport/ViewportView.tsx` clears the
object selection and calls `selectPlate(index)`. The viewport exposes the projected
plate pick points as `data-plate-picks` for the browser test.

## Verification

`web/e2e/sidebarFilamentGrouping.spec.ts` clicks plate 2's empty bed in the 3D view,
checks the panel shows plate 2's Auto For Flush, then clicks plate 1's bed and checks
its Custom grouping returns.
