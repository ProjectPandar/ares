# Cut tool step 2 — plane grabbers, Shift cut line, connector data foundation

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
This step adds the cut-plane grabber math and interaction, the Shift-drawn cut
line and the editable connector data model with undo-row integration:

- `GLGizmoCut3D::update_bb` (`GLGizmoCut.cpp:1968-2030`) derives the plane
  radius, `m_grabber_connection_len = 0.5 * radius`, `m_grabber_radius = 0.85 *
  connection_len`, coarse snap radii `[grabber_radius/3, 2 * that]` and fine
  snap radii `[0.85 * connection_len, 1.15 * connection_len]`.
- `dragging_grabber_move` (`:1754-1790`) projects the camera ray's closest
  point to the starting point onto the local axis, rounding the projection to
  `m_snap_step = 1.0` under Shift; `dragging_grabber_rotation` (`:1792-1838`)
  intersects the mouse ray with the axis local plane, computes the signed angle
  from local X, snaps in the coarse (8 steps) or fine (72 steps) ring radius
  bands, adds `PI/2` for X/Z, and right-multiplies the start rotation.
- `flip_cut_plane` (`:2602-2615`) rotates the frame by `PI` about local X;
  `shift_cut` (`:491-496`) moves the center along the normal.
- `process_cut_line` (`:3840-3906`) turns a Shift drag into a plane through the
  drag line: `cross_dir = normalize(line_dir x ray_dir)`, minimal rotation from
  +Z to `cross_dir`, center projected from `m_bb_center` onto the line plane,
  accepted only when the projected center lies inside the transformed bounding
  box. `render_cut_line` (`:1377-1389`) draws the dragged line.
- `add_connector` / `dragging_connector` / delete (`:3908-3960,1843-1852`) edit
  `ModelObject::cut_connectors` (`Model.hpp:262-351,430`); `update_clipper`
  (`:530-570`) projects stored connectors onto the moved plane (`put_connectors_on_cut_plane`,
  `:503-520`).
- Undo rows: `GLGizmoCut3D` marks plane/connector actions `GizmoAction`
  (`:1865-1894,2607,3892,3922,3949`) and `Plater.cpp:15363-15373` keeps the
  EnteringGizmo snapshot, cuts the redo branch on enter, and collapses
  consecutive tool rows on leave (`UndoRedo.cpp:983-1007`). The shared W24
  calls (`f482b6b24f..b631d03ca0`) are used: `enterGizmo()` when the panel
  opens, `takeSnapshot(name, true)` for each tool step, and `leaveGizmo()` on
  close; the open tool is restored from snapshots on undo/redo, and the plane
  state is kept by the session snapshot rather than re-opened.

## Ares destination

- Core `plater/cut/plane_tools.rs`: `CutPlaneDragMove`, `CutPlaneDragRotate`,
  `CutPlaneCutLine`; `cut_plane_flip`, `cut_plane_shift`, `cut_plane_drag_move`,
  `cut_plane_drag_rotate`, `cut_plane_cut_line`, and connector projection onto
  the plane. `CutPlaneState` carries the connection/snap geometry.
- Core `project/cut_connector.rs` + `ProjectObject::cut_connectors`:
  `CutConnector`, `CutConnectorAttributes`, type/style/shape enums in
  object-local coordinates with the plane rotation at add time
  (`Model.hpp:262-351`). `plater/cut/connectors.rs` exposes
  `cut_plane_connectors`, `cut_connector_add` (default Plug Prism Circle radius
  1.25, height 3.0, tolerance 0/0.1, `GLGizmoCut.cpp:3919-3930`),
  `cut_connector_move`, `cut_connector_remove`, `cut_connector_clear`.
- WASM/worker `cutPlaneFlip`, `cutPlaneShift`, `cutPlaneDragMove`,
  `cutPlaneDragRotate`, `cutPlaneCutLine`, `cutPlaneConnectors`,
  `cutConnectorAdd/Move/Remove/Clear`; responses carry the frame and connector
  list.
- Web `viewport/cutPlane.ts` renders the cut quad, X/Y rotation cones, Z sphere
  and connection line, publishes `data-cut-grabbers`, handles pointer hover
  hits/drags, plane click flip, Shift-drawn cut line, and queues core requests.
  `state/cutPlane.ts` adds preview drag actions, `complete` snapshot commit,
  flip/cut-line/connector actions and GizmoAction snapshots. `CutPanel` enters
  through `enterGizmo()`, leaves through `leaveGizmo()`, and `open` reuses the
  session's restored plane frame when undo/redo brings the tool back.
- Connector editor UI rendering and applying stored connectors to a cut are
  step 3; this step stores and edits them in the core and exposes the list.

## Included

- Core grabber state/geometry, move/rotate/flip/shift math, cut line
  acceptance, connector data and add/move/remove/clear/projection.
- Web handle rendering and pointer gestures, Shift cut line, plane flip,
  GizmoAction snapshot rows and leave-row collapse via W24.

## Deferred

- Full connector editing panel, connector shape rendering, selection /
  rectangle / delete shortcut / auto mode (step 3).
- Groove grabbers (`CutPlaneXMove/YMove/ZRotation`), contour part selection
  (later steps), post-cut checks and warnings (later steps).

## Verification

Rust tests cover plane geometry state, Shift snap move, X rotation cone math,
flip, cut line acceptance/rejection, connector add/move/remove/clear and plane
projection. Browser tests drag the Z handle, flip by clicking the plane, undo,
Shift-drag a cut line across the body, and verify leaving the tool collapses
consecutive GizmoAction rows.
