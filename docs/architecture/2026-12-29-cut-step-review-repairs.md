# Cut tool step review repairs (Part A)

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
These repairs align steps 0–4 with the cited original:

- Rotate grabber (`GLGizmoCut.cpp:1792-1838`): mirror the angle when
  `new_dir.y < 0`; always write the rotation back (including 0 degrees);
  compare the full turn with `EPSILON = 1e-4`.
- Turned plane bounding box (`transformed_bounding_box`, `:1943-1966`):
  transform every vertex of every non-parameter-modifier volume and merge the
  bounds instead of transforming the eight corners of the axis-aligned box.
- Cut line (`process_cut_line`, `:3840-3912`): use the mouse ray at the end
  of the line for `line_dir.cross(dir)`, apply `set_center`'s acceptance
  limit after installing the new rotation, and keep a click-created line
  active while Shift is held until the next click ends it.
- Connector contour (`is_outside_of_cut_contour`, `:3240-3306`): slice every
  volume, modifiers and negative volumes included, and treat a point as
  inside when any one volume's contour contains it.
- Connector bounding box (`is_conflict_for_connector`, `:3318-3326`): use
  the connector mesh's horizontal extent: `0.866 r` for triangle and hexagon,
  `(1 + bulge) r` for snap, `r` for square and circle.
- `has_valid_contour` (`:3507-3511`, `GLGizmosCommon.cpp:368-370`): at least
  one cut contour exists; use the sliced segments rather than the plane-box
  height.
- Tests use `cut_connector_add_with`; the fixed-value `cut_connector_add`
  test helper is removed.
- Split `project/domain/cut.rs`, `ares-wasm/.../cut.rs`, `platerSession.ts`
  and `protocol.ts` under 400 lines without changing behavior.

## Verification

Rust cut tests cover the rotation matrix for all axes and both snap rings,
vertex-hull bounding box rejection, cut-line end ray and center limit,
per-volume contours, connector shape boxes, and valid contour. Browser cut
specs cover two-click line mode.

## Browser review repairs

- Drag gestures keep only the newest pointer ray and build each core request
  from the state after the previous answer, so a slow worker cannot apply a
  step twice (`cutPlaneTool.ts`).
- Shift cut line works both as drag-and-release and click, move, click; the
  pointer-up ray ends the line and writes it when at least 3 mm long
  (`GLGizmoCut.cpp:3873-3911`).
- Rectangle selection projects connector world positions with the current
  camera and container at selection time (`ConnectorLayer.screen`).
- Number fields (`NumberField.tsx`) keep local text while focused, show two
  decimals, and write the edited value once.
- Action errors are kept in `useCutPlane.error` and shown in the cut or
  connector panel; an open error closes the tool and raises the notice.
- The rotation slider writes one undo row per edit gesture; the NumberField
  shows the two-decimal value.
- `CutPanel` type errors repaired (`CutFrame`/`CutPlaneResponse` exports,
  `grooveValid` order, `THUMBNAIL_SIZE`, unused constructor parameters).
- `outside_object` now transforms the real unit connector mesh box
  (`connector.rs`/`snap.rs`, including the frustum dowel `-h..+h`) with
  `T(pos) * R * S(r, r, h)` (`GLGizmoCut.cpp:3311-3322,4104-4137`).

## Delta repairs (2026-12-30)

- Typed rotation shares `applyRotation` and ends its edit on blur.
- Gesture snapshots are taken inside the drag queue, after the previous
  gesture's last queued ray; pointer cancel drops the line and rectangle.
- Connector object-box test covers every shape, type and style at the x, y
  and z edges; `plug_template` is shared by the cut tests.
- Visibility of `domain/cut` split helpers is back to `pub(super)`; only
  `connector_unit_bounds` stays crate-visible.
- `CutPanel` error setter is named `setPlaneError`.

## Window parity (section 3/4)

- Cut window shows only Cut position Z plus Size; X/Y/rotation stopgap fields
  are removed (`render_build_size`, `render_cut_plane_input_window`).
- Connector Rotation, Bulge and Space have Reset buttons; Dovetail depth,
  width, angles and count have Reset buttons and depth/width tolerance fields
  (`render_reset_button`, `render_groove_two_float_input`).
- Reset settings removed from the connector window; `typeChanged` has one
  apply path; `flip` uses `run`.
