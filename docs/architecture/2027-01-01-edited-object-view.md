# Edited-object view (TODO 819)

Source: OrcaSlicer 2.5.5 `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
`InstancesHider::on_update` (`Gizmos/GLGizmosCommon.cpp:147-200`) hides every object and then shows only the selected instance again; other objects, other copies and the prime tower disappear, plates stay. `GLCanvas3D::toggle_model_objects_visibility` (`GLCanvas3D.cpp:2146-2204`) chooses the colour (neutral grey for supports, seam, cut and fuzzy skin; filament colour otherwise), hides modifiers in the relief tool, and makes a hidden volume unpickable (`set_active(vol->is_active)`). The warning "Only the object being edited is visible." (`GLCanvas3D.cpp:12654`, `SomethingNotShown`) appears only when more than one object or more than one copy exists. Geometry below the bed is hidden with a 0.4 mm outline (`Gizmos/GLGizmosCommon.cpp:162-181`).

## Real-window observations

Pictures of the real 2.5.5 window (display :400, `nvt-window/run.sh` and the earlier GUI runs):
- Cut: `~/ares-evidence/coord/cut-window/04-dovetail.png`, `~/ares-evidence/w36/todo668/686-cut44/screenshots/dovetail.png`.
- Support painting and relief (Ares today): `~/ares-evidence/w33/todo776/fix1/s5/shots-p2/normal-page-light.png`, `normal-panel-light.png`; the other object is visible and covers the edited one.
- Brim ears panel: `~/ares-evidence/w40/todo667-brim-ears-1228/gui/panel-area.png`.

## One row per tool

Project: two objects, one with two copies and one modifier part, two filaments, prime tower on; one object sinks 2 mm into the bed. "Original" is the source rule above; "Ares today" is `origin/w36/batch10e-assemble-0101` before this change.

| Tool | Other object | Other copy | Tower | Modifier part | Edited object colour | Below bed | Warning | Ares today |
|---|---|---|---|---|---|---|---|---|
| Support painting (`GLGizmoPainterBase.cpp:1194`) | hidden | hidden | hidden | hidden | neutral grey (`GLGizmoSupportPainting.cpp`) | hidden, 0.4 mm outline | "Only the object being edited is visible." when >1 object/copy | all shown, no warning |
| Seam painting (`GLGizmoPainterBase.cpp:1194`) | hidden | hidden | hidden | hidden | neutral grey | hidden, 0.4 mm outline | same | all shown, no warning |
| Colour painting (`GLGizmoPainterBase.cpp:1194`) | hidden | hidden | hidden | hidden | filament colour | hidden, 0.4 mm outline | same | all shown, no warning |
| Fuzzy skin painting (`GLGizmoPainterBase.cpp:1194`) | hidden | hidden | hidden | hidden | neutral grey | hidden, 0.4 mm outline | same | all shown, no warning |
| Texture displacement / relief (`GLGizmoPainterBase.cpp:1194`, W33) | hidden | hidden | hidden | hidden (relief hides modifiers) | filament colour | hidden, 0.4 mm outline | same | all shown; other object covers the edited one |
| Cut (`GLGizmoCut.cpp:4090`) | hidden | hidden | hidden | hidden | neutral grey; halves use cyan/magenta preview | hidden, 0.4 mm outline | same | cut view colours, but other objects and copies stay visible, no warning |
| Brim ears (`GLGizmoBrimEars.cpp:862`) | hidden | hidden | hidden | hidden | filament colour | hidden, 0.4 mm outline | same | all shown, no warning |
| Mesh Boolean (`GLGizmoMeshBoolean.cpp:213`) | hidden | hidden | hidden | hidden | filament colour | hidden, 0.4 mm outline | same | all shown, no warning |
| Simplify (`GLGizmoSimplify.cpp:600, 653-654`) | hidden | hidden | hidden | selected part shown, other parts hidden | filament colour | hidden, 0.4 mm outline | same | all shown, no warning |
| Move / Rotate / Scale / Lay on face | shown | shown | shown | shown | filament colour | normal bed view | none | shown |
| Measure / Assembly | hidden by their own allowed set (`viewportMeasure.ts`) | hidden | hidden | hidden | filament colour | normal bed view | none | hidden by Measure/Assembly only |
| Text / SVG | shown | shown | shown | shown | filament colour | normal bed view | none | shown |

The single place that changes the model visibility for the tools above is `Viewport.setEditedInstance({ object, instance } | null)`; it also drives picking and is the method W33's relief tool and W41's shadows use.
