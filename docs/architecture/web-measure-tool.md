# Web Measure tool: session state, wasm bindings and viewport window (S4 + S6)

## Upstream boundary

OrcaSlicer v2.5.5 `src/slic3r/GUI/Gizmos/GLGizmoMeasure.cpp` and `.hpp` (`GLGizmoMeasure`, `SelectedFeatures`, `show_selection_ui`, `show_distance_xyz_ui`, `on_mouse`, `gizmo_event`) and the v2.5.5 `libslic3r/Measure.cpp` core (ported in `crates/ares-core/src/measure`).

Included in this slice:

- Feature selection (vertex, edge, circle, plane), Shift+click point selection on the picked feature, two-selection replacement/toggle, per-selection reset (`reset_feature1`/`reset_feature2`), Restart selection (Delete/Backspace), Escape cancelling the last feature and closing the tool when empty.
- Distance/angle table (`Angle`, `Distance`/`Perpendicular distance`, `Direct distance`, `Distance XYZ`) with per-row Copy, circle diameter and edge length labels, mm/inch switch (`mm_to_in = 0.0393700787`, format `%.3f` like `GLGizmoMeasure::format_double`).
- Toolbar entry and `U` shortcut; window Done button closes the tool.
- Session state in `ares_core::PlaterSession`: selections and a `BTreeMap` of per-picked-volume `Measuring<'static>` partitions (`Measuring::new_owned`), built only when the first face of a volume is picked/hovered, reused while the tool is open, and freed by `measure_close`/session drop. The partition mesh follows `GLGizmoMeasure::register_single_mesh_pick`: volume mesh transformed by the world transform's linear part, triangles flipped when the determinant is negative.
- Browser: worker RPC (`platerMeasure*` requests) so partition/feature work happens in the existing wasm slicer worker; the window shows the busy hint (`Measuring…` / progress cursor) while a request is in flight; hover requests are coalesced to one in-flight call. The viewport draws world markers for hover/selection in `web/app/src/viewport/measure/overlay.ts`.

Deferred: S5 edit-to-scale/move XYZ inputs (`set_distance`/`set_to_*`), Assembly mode (`ONLY_ASSEMBLY`, point-point assembly), and 3D dimension lines/triangle rendering (`render_dimensioning`); the table and markers cover measurement values in this step.

## Ares destination

- `crates/ares-core/src/plater/session/measure.rs` and `measure/view.rs`: `MeasureState`, `VolumeCache`, pick/hover/reset/escape/units methods, snapshot JSON.
- `crates/ares-wasm/src/plater/measure.rs`: `measureOpen`, `measureClose`, `measureState`, `measureSetInches`, `measurePick`, `measureHover`, `measureReset`, `measureEscape` on `PlaterSession`.
- `web/packages/ares-wasm-js/src/{protocol,worker,platerSession,types}.ts`: worker protocol, method client and `MeasureState`/`MeasureFeatureView` types.
- `web/app/src/viewport/measure/{MeasureTool.tsx,overlay.ts,measure.css}`; minimal additions in `PlaterToolbar.tsx`, `ViewportView.tsx`, `Viewport.ts`, `gizmos.ts`, `models.ts`.
