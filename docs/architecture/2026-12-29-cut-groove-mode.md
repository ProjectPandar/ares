# Cut tool step 4 — Dovetail mode and post-cut work

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.

## Delivered in this slice

- `GLGizmoCut3D::render_cut_plane_input_window` Dovetail controls
  (`GLGizmoCut.cpp:2935-3005`): mode selector, Dovetail Depth, Width, Flap
  Angle, Groove Angle, Count and Gap. The cut runs through
  `Cut::perform_with_groove` with the core `CutGroove` validation and
  `keep_painting` preference (`cutObjectWithGroove` in `state/cutOps.ts`).
  Dovetail mode disables Add/Edit connectors and uses the same cut-plane
  frame/grabbers.
- `CutPanel` mode selector (`Planar` / `Dovetail`), groove numeric inputs,
  and Perform-cut gating on the core validation ranges.

## Still pending in step 4

- Groove-specific grabbers (`CutPlaneZRotation`, `CutPlaneXMove`,
  `CutPlaneYMove`) and groove preview rendering.
- Contour part selection (`PartSelection`, `perform_by_contour`) and part
  right-click assignment.
- Post-cut duplicated-connector warning (`check_objects_after_cut`,
  `GLGizmoCut.cpp:3666-3694`) and non-manifold repair question
  (`:3696-3701`): W41's Fix Model interface is not yet in this branch; the
  repair call is to be placed in one helper once that interface lands.
