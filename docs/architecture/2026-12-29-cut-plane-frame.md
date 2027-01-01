# Cut tool step 1 — plane frame state, numeric inputs and visible plane

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
This step makes the cut plane an explicit core session frame and shows it in
the web viewport before the interactive grabbers arrive:

- `GLGizmoCut3D::update_bb` (`GLGizmoCut.cpp:1968-2030`) computes the selected
  model-part bounding box, radius and initial plane center `m_bb_center`,
  resetting the rotation and keeping the center inside the box.
- `set_center_pos` (`:1900-1927`) and `transformed_bounding_box`
  (`:1943-1966`) accept a new center when the transformed box crosses the plane
  within 0.5 mm or the new center is closer to the initial box center;
  otherwise the center stays unchanged. `get_cut_matrix` (`:3537-3578`) maps the
  frame to the selected instance, and `render_move_center_input`
  (`:750-774`) edits the plane position with one `"Move cut plane"` snapshot
  per accepted value change. `reset_cut_plane` (`:2567-2578`) restores the
  initial center and identity rotation.
- `render_cut_plane` (`:1124-1168`) draws the plane with
  `translation(m_plane_center) * m_rotation_m`; `init_picking_models`
  (`:2030-2060`) sizes it from `1.5 * m_radius` (the cut-plane radius
  coefficient) and the frustum-dowel plane quad.

## Ares destination

- `crates/ares-core/src/plater/cut/plane.rs`: `CutPlaneEdit` holds the target
  instance, center, column-major rotation, initial center, bounds and radius.
  `PlaterSession::cut_plane_open` computes the transformed model-volume bounds
  (excluding `ParameterModifier` volumes, matching `!is_modifier`) and starts
  at the center with identity rotation; `cut_plane_set_center` mirrors
  `set_center_pos`, `cut_plane_set_rotation` sets the upstream
  `Geometry::rotation_transform` from XYZ Euler degrees, `cut_plane_reset`
  restores the initial center/identity, and `cut_plane_state`/`cut_plane_close`
  expose and release the frame. The frame is part of `PlaterSnapshot`.
  Successful cuts clear the frame.
- `crates/ares-wasm/src/plater/transform/cut.rs` exposes
  `cutPlaneOpen`, `cutPlaneState`, `cutPlaneSetCenter`, `cutPlaneSetRotation`,
  `cutPlaneReset` and `cutPlaneClose`.
- Web: `web/app/src/state/cutPlane.ts` owns the active frame returned by the
  session; `CutPanel.tsx` replaces the local Z-only field with X/Y/Z center and
  rotation fields and Reset, and `cutOps.ts` performs the cut with the core
  frame (`cut_with_frame` / `cut_to_parts_with_frame`) instead of a bare Z.
  `web/app/src/viewport/cutPlane.ts` renders the translucent plane quad at the
  frame pose and publishes the `data-cut-plane` probe for browser verification.
  Editing a center field takes the `Move cut plane` snapshot (matching
  `render_move_center_input`), rotation takes `Rotate cut plane`, and Reset
  takes `Reset cutting plane`.

## Included

- Core cut-plane frame state, bounding-box center/radius, center acceptance
  rule, Euler rotation setter, reset/close and snapshot carry.
- Panel X/Y/Z position and rotation inputs, Reset, cut execution through the
  current frame (including rotated planes and Cut to parts), and visible
  plane quad with pose/size probe.

## Deferred

- Grabber handles and drag/rotate mouse interaction, Shift cut line, flip
  button and plane hiding (step 2).
- Clip-plane preview of the solid, plane-as-disc mode, groove plane and
  connector previews (later steps).

## Verification

Core tests open the plane on the prism fixture, check initial bounds/center,
accepted and rejected center edits, rotation/reset state and that a rotated
frame cuts through `cut_with_frame` with the same saved project/geometry as
the cut probe's rotated `Cut::perform_with_plane`. Browser tests fill X/Y/Z and
rotation fields, assert the `data-cut-plane` pose and visibility, reset, and
verify the rotated cut. The reference probe is the extended `cut-groove`
binary (`operation: "plane"` with `rotation_degrees`, already exercising the
original `Cut::perform_with_plane` frame construction).
