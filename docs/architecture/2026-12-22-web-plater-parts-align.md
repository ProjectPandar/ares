# Web parts-mode align and distribute wiring

This slice exposes parts-mode align/distribute and parent alignment through the web object menu
and Move-panel align controls, using the core parts operations from
`docs/architecture/2026-12-22-plater-align-parts.md`. The upstream reference is OrcaSlicer
v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- **Context menu** (`src/slic3r/GUI/GUI_Factories.cpp:2420-2476`): the
  `append_menu_item_align_distribute` items are Distribute left-right/front-back/top-bottom
  (`:2445-2447`) and Align left/centerX/right, front/centerY/back, bottom/centerZ/top
  (`:2449-2459`), enabled by `can_align` / `can_distribute`
  (`src/slic3r/GUI/Gizmos/GLGizmoAlignment.cpp:533-542`). Call sites include the object menu
  (`GUI_Factories.cpp:1766`), part menu (`:1877`), and multi-selection menu (`:2229`).
- **Parts selection** (`GLGizmoAlignment.cpp:627-751`): `is_parts_selection` and
  `get_selected_part_volumes` choose Volume mode for selected volumes of one object and
  Instance mode for one selected instance of one object, filtering model parts in Instance mode.
  Distributing requires three items; aligning requires two. Parts bypass the Auto-Drop condition
  (`:725-736`). A cut object is refused when its selected parts are requested.
- **Snapshots** (`GLGizmoAlignment.cpp:104-250`, `:286`, `:313`, `:331`, `:416`, `:453`,
  `:502`): align names include "Align X Min", parent names "align to parent node ..."/"Align to
  parent center X", and distribute names "Distribute X/Y/Z".
- **Move panel** (`src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:954-975`, `:1009`): the
  Align reference combo offers Selection and Object for parts-mode parent alignment, or Plate for
  whole objects; align buttons call the corresponding whole-selection or parent operation. Z has
  no parent form for parts (`GLGizmoAlignment.cpp:740-741`).

## Ares destination

- `web/app/src/state/partsSelection.ts`: maps object-list target selection to one object,
  instance, volume list, mode, movable count, and cut-object disablement.
- `web/app/src/state/partsOps.ts`: `alignParts` and `distributeParts` take the upstream snapshot
  names, call the WASM bindings, refresh the scene, and discard failed snapshots.
- `web/app/src/sidebar/ObjectMenuAlignDistribute.tsx`: shared enablement and item rendering for
  multi-object and parts selections, including the absence of an Auto-Drop condition for parts.
- `web/app/src/sidebar/ObjectMenu.tsx`: places align/distribute items for Volume or Instance
  parts selections while retaining the multi-object menu.
- `web/app/src/sidebar/ObjectManipulationAlign.tsx`: Volume-mode parent alignment with the
  Selection/Object reference combo and disabled Z parent actions.
- `crates/ares-wasm/src/scene.rs` and `web/packages/ares-wasm-js/src/types.ts`: expose
  `ModelObject::is_cut` to the UI so cut-object parts selections are disabled.
- `web/e2e/platerPartsAlignUi.spec.ts`: real-app split-to-parts setup, Volume/Instance menu
  actions, parent panel actions, selection-count enablement, and core-oracle comparison with
  undo/redo.

## Included

- Volume-mode align/distribute from the context menu and parent alignment from the Move panel,
  including Z parent disabling.
- Instance-mode align from the object-row context menu for a single-instance object.
- Selection-count predicates (two to align, three to distribute), cut-object disabled state,
  complete scene refresh, and undo/redo snapshots.

## Deferred

- Align/distribute entries in the viewport volume picker beyond existing object-list selection.
- Auto-Drop dialogue and any new alignment geometry beyond the core parts spec.
- Translation/rotation animated overlays and hover tooltips beyond the button titles and labels.
