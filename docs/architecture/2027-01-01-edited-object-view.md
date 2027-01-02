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

## Colour and below-bed rule (step 4a)

While an edited tool is open, support painting, seam painting, fuzzy skin and Cut force the non-modifier volumes of the selected instance to the neutral grey `GLVolume::NEUTRAL_COLOR` `[0.8, 0.8, 0.8, 1.0]` (`3DScene.cpp:191`, `GLCanvas3D.cpp:2168-2174`) and disable the selected-object brightening (`brighten_selected` is false when `force_neutral_color` or `force_native_color`, `3DScene.cpp:743`); colour painting, Brim ears, Mesh Boolean, Simplify and TextureDisplacement keep `force_native_color` (the filament colour, `:2180-2187`) and TextureDisplacement also deactivates modifiers.
Below the bed the edited tool sets clipping plane 0 to `ClippingPlane(UnitZ(), -SINKING_Z_THRESHOLD)` and plane 1 to the opposite far plane (`GLGizmosCommon.cpp:160-162`), so nothing below the bed is drawn; the cut of that part is drawn as an outline only, 0.4 mm wide, without a filled cap (`GLGizmosCommon.cpp:167-180`).

Merge note: `PAINTING_TOOLS` in `web/app/src/viewport/gizmos.ts` is the single list of the painting tools (currently support, seam, fuzzy, colour); W33's relief tool (`GLGizmoTextureDisplacement.cpp:846`) is the fifth and is added there at the merge. The tool section slider's limiting plane for the bed outline (`ObjectClipper`, `clipper->set_limiting_plane`) is deferred until the painting tools get the section slider.

In W39's assembly view there is no bed clip and no bed outline (`InstancesHider::on_update`, `z_min = max` for `CanvasAssembleView`).

W36 merge note (batch 10e): `web/app/src/viewport/gouraud.ts` and `xray.ts` must end identical on both sides (the `mvPosition` rename is already in 10e), and `web/app/src/viewport/models.ts::setClippingPlane(plane, source)` needs the two sources `"view"` and `"bed"` so the section plane and the bed plane coexist.
