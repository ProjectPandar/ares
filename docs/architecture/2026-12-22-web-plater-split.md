# Web wiring for multi-volume and multi-instance split

This slice exposes `PlaterSession::split_to_objects` and `split_to_parts` through the browser
plater's toolbar, object menu, and undo history, using the core split implementation from
`docs/architecture/2026-12-22-plater-split-multi-volume.md`. The upstream reference is
OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- **Main toolbar** (`src/slic3r/GUI/GLCanvas3D.cpp:7651-7668`): "Split to objects" and
  "Split to parts" call `Plater::can_split(true/false)` and `Plater::split_object` /
  `Plater::split_volume`.
- **Object, instance, and part context menu** (`src/slic3r/GUI/GUI_Factories.cpp:1377-1395`):
  `append_menu_item_modify` adds the "Split:" label, "To Objects" enabled by
  `can_split(true)`, and "To Parts" enabled by `can_split(false)`. The object menu calls it at
  `:1717`, the object/instance single menu at `:1768`, and the part menu at `:1877`.
- **Target resolution** (`src/slic3r/GUI/GUI_ObjectList.cpp:3572-3588`, `:3592`, `:3613-3638`):
  `get_volume_by_item` resolves an object row only when the object has one volume, an
  instance row through its object, and a part row to that volume. `is_splittable(true)` rejects
  part rows and accepts an object/instance with more than one volume or a splittable first
  volume; `is_splittable(false)` accepts a splittable resolved volume.
- **Actions** (`src/slic3r/GUI/Plater.cpp:10987-11046`): `split_object` clones the model,
  removes the source, loads every result in one call, and selects the newly loaded objects.
  `ObjectList::split` (`GUI_ObjectList.cpp:3075-3128`) takes the "Split to parts" snapshot,
  splits the selected volume, and rebuilds the part rows.

## Ares destination

- `web/app/src/state/split.ts`: `splitAvailability` maps one selected object, instance, or part
  target to the upstream `get_volume_by_item` / `is_splittable` predicates.
- `web/app/src/state/platerOps.ts`: `splitToObjects` and `splitToParts` take the source-named
  snapshots, call `PlaterSession.splitToObjects` / `splitToParts`, refresh the complete scene,
  apply the returned layout, discard failed snapshots, and select newly created objects.
- `web/app/src/sidebar/ObjectMenuSplit.tsx`: the "Split:" menu items and enablement.
- `web/app/src/viewport/PlaterToolbar.tsx`: toolbar gating and action dispatch.
- `web/app/src/sidebar/ObjectMenu.tsx`: context-menu placement for object and instance rows.
- `web/app/src/state/plates.ts`, `web/app/src/state/undoRedo.ts`,
  `web/app/src/viewport/viewerProbe.ts`: shared scene refresh after structural edits, snapshots
  storing the scene geometry/object list as well as model and plates, and the comparison probe.
- `web/e2e/platerSplitUi.spec.ts` and `web/e2e/platerOpsOracle.ts`: real-app actions compared
  against an independent `PlaterSession` oracle page built from the same WASM package, including
  multi-volume and multi-instance fixtures, single-volume disconnected shells, volume-row
  enablement, and undo/redo.

## Included

- Toolbar and context-menu actions use the selected object/instance/part target and share one
  availability computation.
- Split results refresh scene objects, volume geometry, plate membership, and selection; undo
  and redo restore both the pre-edit scene and the post-edit scene.
- Snapshot names follow `Split to Objects` and `Split to parts`.

## Deferred

- Mesh Boolean and Simplify entries from the same upstream modify menu.
- Split to parts from the interactive viewport volume picker; selection remains through the
  object list.
- Painted facet remapping and auto-drop dialogue behavior listed in the core split spec.
