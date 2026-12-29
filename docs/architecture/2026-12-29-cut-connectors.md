# Cut tool step 3 — connector editor, validation and applying connectors

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
This step completes the manual connector editor and the connector cut:

- `GLGizmoCut3D::render_connectors_input_window` (`GLGizmoCut.cpp:2451-2554`):
  Connectors section, Remove connectors, Flip cut plane, Type (Plug/Dowel/Snap),
  Style (Prism/Frustum; Plug only), Shape (Circle/Hexagon/Square/Triangle; not
  Snap), Depth and Depth tolerance, Size and Size tolerance, Rotation (0..180°
  stored in radians), Snap Bulge/Space percentages, Confirm connectors and
  Cancel. `init_input_window_data` (`:3114-3190`) initializes fields from the
  first selected connector; `apply_selected_connectors` (`:2436-2448`) applies
  edits to every selected connector.
- Drawing and selection: `add_connector` (`:3908-3938`) adds at the
  unprojected cut-plane point when it is inside the cut contour; `delete_selected_connectors`
  (`:3940-3963`) deletes selected connectors in one "Delete connector" step;
  right-click on a hovered connector deletes it; `SelectAll` selects all;
  `dragging_connector` (`:1843-1852`) moves a connector on the plane with the
  "Move connector" snapshot; `gizmo_event` (`:4014-4088`) handles single click,
  Shift add, Alt remove, rectangle select/deselect and Delete.
- Checks: `is_outside_of_cut_contour` (`:3240-3290`) checks the connector
  center and its shape ring against the cut contour; `is_conflict_for_connector`
  (`:3292-3334`) checks the connector mesh bounding box against the object
  bounding box and connector radius overlap; `check_and_update_connectors_state`
  (`:3336-3360`) records invalid indices and warning counts; `render_input_window_warning`
  (`:3193-3222`) displays the warnings and `can_perform_cut` (`:3456-3468`)
  disables Perform cut while connectors are invalid.
- Applying connectors: `apply_connectors_in_model` (`:3505-3535`) sets the
  connector rotation to the current plane, doubles Dowel Prism height and
  counts dowels, shifts Plug/Snap positions by half height along the normal,
  and calls `apply_cut_connectors` (`:4132-4158`) to add negative connector
  volumes named `Connector-N`; `perform_cut` forces KeepUpper/KeepLower and
  disables KeepAsParts when connectors exist. `Cut::perform_with_plane`
  creates the hole/peg volumes and dowel pins.
- KeepPaint: `perform_cut` passes `only_if(keep_painting, KeepPaint)`
  (`:3653-3663`); `keep_painting` is off when absent from AppConfig, so paint
  is discarded unless the preference is on. W41's shared preference commit
  (`dcabdf18d0`, persistence.ts part) stores `keep_painting`, read once through
  `keepPaintingAfterMeshChange()`; web passes that boolean to core cut calls,
  which take `keep_paint: bool`, with no copy of the rule in TypeScript.

## Ares destination

- Core `plater/cut/connector_validation.rs`: `CutConnectorValidation`,
  contour slice parity, outside-contour/outside-object/overlap checks.
- `plater/cut/connectors.rs`: contour-checked add/move, `cut_connector_add_with`
  (panel template), `cut_connectors_replace`, validation API.
- `plater/cut/stored_cut.rs`: `cut_with_stored_connectors` maps stored
  `CutConnector`s to oriented connector tools and cuts with placement, using
  the existing connector cut path; `CutConnectors::OrientedPlaced` honors
  After Cut placement.
- KeepPaint: all public cut calls take `keep_paint: bool`; `ProjectObject::cut`
  saves/restores facet painting only when true; WASM cut options carry
  `keepPaint` (default false); web `cutOps.ts` owns `CUT_KEEP_PAINT = false`.
- WASM/worker: `cutConnectorAddWith`, `cutConnectorsReplace`,
  `cutPlaneValidation`; responses carry `validation`.
- Web `ConnectorPanel.tsx` renders the connector editor and warnings;
  `state/cutPlane.ts` stores connectors, validation, selection, editing and
  connector settings; `viewport/cutConnectorMeshes.ts` renders connector
  meshes with invalid/selected colors; `viewport/cutPlaneTool.ts` handles
  connector add/move/select/delete/rectangle and plane gestures.

## Included

- Connector panel controls and multi-selection edits, connector drawing,
  selection (click/Shift/Alt/rectangle/Ctrl+A/Delete/right-click), dragging,
  validation warnings and Perform cut with stored connectors.
- KeepPaint parameter with off default and tests for on/off paint preservation.

## Deferred

- Shared stored `keep_painting` preference (W41), post-cut non-manifold repair
  dialog and duplicated-connector warning dialog, groove mode, part selection.

## Verification

Rust tests cover validation counts (contour/object/overlap), stored connector
cut results (parts, transforms, connector volumes, cut_information.xml) against
the extended cut probe, and KeepPaint on/off. Browser tests cover the connector
panel controls, adding/editing/multi-selecting/deleting connectors, overlap
warning, Confirm/Perform cut with connector volumes.
