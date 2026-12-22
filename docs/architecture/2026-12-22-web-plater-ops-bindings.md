# Web and WASM bindings for parts align/distribute and fill-bed ops

This slice exposes the existing plater session parts-mode Align/Distribute and
Fill bed operations (`docs/architecture/2026-12-22-plater-align-parts.md`,
`docs/architecture/2026-12-22-plater-fill-bed.md`) through the byte-oriented
WASM adapter and its TypeScript client. The source boundary is OrcaSlicer
v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- **Parts Align/Distribute menu** (`src/slic3r/GUI/GUI_Factories.cpp:2420-2476`):
  the object/part context menu builds Distribute left-right/front-back/top-bottom
  (`:2445-2447`) and Align left/centerX/right, front/centerY/back, bottom/centerZ/top
  (`:2449-2459`) with item enablement from `can_align`/`can_distribute`
  (`GLGizmoAlignment.cpp:533-542`). Object and part menu call sites are
  `GUI_Factories.cpp:1766` and `:1877`; the multi-selection menu at `:2229`
  uses the same item builder.
- **Parts selection semantics** (`GLGizmoAlignment.cpp:627-751`): a parts
  selection is one object and one instance (`is_parts_selection`, `:627-633`);
  `get_selected_part_volumes` (`:635-651`) filters `MODEL_PART` volumes in
  Instance mode and keeps every selected volume in Volume mode; `align`/`distribute`
  route to the parts branches before the whole-instance Auto-Drop and same-plate
  conditions (`:732-764`). The parent-object branch requires Volume mode
  (`align_parent=true`, `:740-741`) and uses the parent object's model-part box
  (`get_parent_box`, `:666-670`). Menu actions snapshot before the edit at
  `GLGizmoAlignment.cpp:148,169,186,213,286,313,331,416,453,502`.
- **Move gizmo align reference** (`src/slic3r/GUI/Gizmos/GizmoObjectManipulation.cpp:954-975`):
  the Align reference combo selects Selection/Object/Plate; the align buttons call
  `align_objects(type, m_align_to_parent)` (`:1009`). The parts parent branch
  uses the object box and has no plate form for Z (`GLGizmoAlignment.cpp:740-741`).
- **Fill bed actions** (`GUI_Factories.cpp:991-996` for "Fill bed with copies";
  `:2306-2322` and `:2319-2321` for the instance submenu's "Fill bed with instances"):
  both are enabled by `Plater::can_increase_instances` (`Plater.cpp:15106-15116`:
  no active job/editing mode, object selected, not cut, all instances printable)
  and dispatch to `Plater::fill_bed_with_copies` / `fill_bed_with_instances`
  (`Plater.cpp:19417-19433`), which snapshot "Arrange" and run `FillBedJob`
  (`FillBedJob.cpp:41-441`).

## Ares destination

- `crates/ares-wasm/src/plater/transform/parts.rs` adds
  `alignParts(object, instance, optionsJson)` and
  `distributeParts(object, instance, optionsJson)` to `PlaterSession`;
  `optionsJson` carries `volumes`, `mode`, `alignType` and `parent` (align) or
  `distributeType` (distribute). The adapter maps argument codes only:
  - `mode`: 0 = `PartsSelectionMode::Instance`, 1 = `PartsSelectionMode::Volume`;
  - `alignType`: the existing `align` codes (0 front/YMin, 1 back/YMax, 2 left/XMin,
    3 right/XMax, 4 centerX, 5 centerY, 6 bottom/ZMin, 7 top/ZMax, 8 centerZ);
  - `parent`: 0 = `AlignParent::Selection`, 1 = `AlignParent::Plate`;
  - `distributeType`: the existing `distribute` codes (0 X, 1 Y, 2 Z).
  Errors map through the existing `js_error`; no operation logic lives in the adapter.
- `crates/ares-wasm/src/plater/fill_bed.rs` adds
  `fillBedWithCopies(object, instance, settingsJson)` and
  `fillBedWithInstances(object, instance, settingsJson)` returning the number of
  appended objects/instances. Settings parse through the existing
  `SettingsJson` arrange shape and dispatch to `PlaterSession::fill_bed_with_*`.
- `web/packages/ares-wasm-js/src/protocol.ts`, `platerEdit.ts` and
  `platerSession.ts` add the matching edit variants and client methods:
  `alignParts(object, instance, volumes, mode, alignType, parent)`,
  `distributeParts(object, instance, volumes, mode, distributeType)`,
  `fillBedWithCopies(object, instance, settings)` and
  `fillBedWithInstances(object, instance, settings)`.
- The test page exposes these methods for the cross-check harness used by the
  later UI slices.

## Included and deferred

- **Included:** WASM bindings for all four session operations, JSON settings
  parsing, return counts, TypeScript edit protocol and client wrappers, and
  native-backed comparison tests that apply the same edit through the adapter
  and core session and compare the adapter-exported project against Native.
- **Deferred:** web context-menu items, snapshot/undo wiring, Cut gizmo and
  Split/parts selection UI (separate slices), fill-bed progress/cancel callbacks,
  and any operation logic beyond argument mapping in the adapter.
