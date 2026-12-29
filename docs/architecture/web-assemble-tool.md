# Web Assemble tool (GLGizmoAssembly, OrcaSlicer 2.5.5)

## Upstream boundary

`src/slic3r/GUI/Gizmos/GLGizmoAssembly.{cpp,hpp}`, the ONLY_ASSEMBLY parts of
`GLGizmoMeasure.cpp` (hover/filter :700-730, selection UI :1834-1944, distance/XYZ
:1946-2073, face-face actions :2079-2148, warnings :151-178, actions :2530-2756),
`libslic3r/Measure.cpp` (`get_assembly_action` :1339-1373, `can_set_xyz_distance`
:1322-1337, `get_one_point_in_plane` :49-60), `libslic3r/Geometry.cpp`
(`rotation_from_two_vectors` :416-424, `extract_euler_angles` :395-413,
`mat_around_a_point_rotate` :826-854), `GLCanvas3D.cpp:5775-6015` (`do_move`/`do_rotate`).

Included: tool mode ONLY_ASSEMBLY with FACE_FACE / POINT_POINT; activation when the
selection has at least two volumes; Y shortcut/toolbar item; panel mode combo, mode tips,
Face 1 (Fixed)/Face 2 (Moving) or Point 1/2 labels, Reset buttons and reset-first tip,
warnings (same mesh, wrong feature, not assembled), Face-face Center coincidence / Parallel
buttons with `get_assembly_action` flags, Flip by Face 2, Parallel distance, Rotate around
center, Point-point Direct distance and editable X/Y/Z boxes with the original enable rules;
all actions move/rotate only the second selected feature's body, writing the volume
transform for two parts of one object and the instance transform for two objects, with the
GLCanvas3D auto-drop step; action snapshots; panel/overlay reuse of the Measure tool.

Deliberate differences from v2.5.5:
- X/Y/Z typed values are converted back to millimetres when `use_inches` is on. The
  original passes the inch number to `set_distance` as millimetres
  (`GLGizmoMeasure.cpp:1997-2010` with `m_distance` already multiplied by `mm_to_in` at
  `:2258-2263`); treated as a unit bug, not a rule.
- Parallel distance input follows the inch/mm switch and shows its unit; the original
  displays raw model millimetres without a unit (`:2125-2133`, `:2704-2736`).
- Inputs commit on blur or Enter (one commit = one action/undo step).
- The web app has no AssembleView canvas/explosion ratio, so that activation/title branch
  and the AssembleView no-drop rotation branch are omitted; the Prepare canvas uses the
  CanvasView3D rules including the not-assembled warning.
- Entering/leaving gizmo snapshots are not undo entries (as in `Plater.cpp:15385-15430`);
  tool actions use W24's `takeSnapshot(name, true)` and closing collapses the row with
  `leaveGizmo(name)` (minimal local names until W24's commit is merged).
- Exact ImGui/GL mesh fidelity is replaced by the shared measure overlay/labels; face-face
  suppresses the XYZ axis segments (`GLGizmoMeasure.cpp:1712-1713`).

## Ares destination

- `ares-core`: `plater/session/measure.rs` + `measure/{assembly_actions.rs,view.rs,select.rs}`
  (`MeasureMode`, `AssemblyMode`, selection gating, action methods, feature update via the
  measure delta pattern, snapshot JSON), `plater/eigen.rs` (`mat_around_a_point_rotate`),
  `plater/selection.rs` shared scale selection + scale mode, `project/domain/plater_edits.rs`
  (`set_volume_transform`).
- `ares-wasm`: `assembleOpen/Close/State/SetSelection/SetMode/Action/SetXyz` bindings,
  worker protocol and `PlaterSession` client methods.
- `web/app/src/viewport/measure/AssemblyTool.tsx`, shared `overlay.ts`/`gripper.ts`/
  `selection.ts`, `MeasureTool.tsx` split into panel/labels/dimensions components under
  400 lines; toolbar/key wiring for `Assemble` (`Y`); `undoRedo.takeSnapshot(name, true)` /
  `leaveGizmo(name)` integration.
