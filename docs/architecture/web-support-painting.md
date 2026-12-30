# Web Support Painting

`GLGizmoFdmSupports` on `GLGizmoPainterBase` (v2.5.5 `3c88cf76`) is the first brush
gizmo on the typed paint channels from [web-paint-channels.md](web-paint-channels.md).
It paints `PaintChannel::Support` states `EnforcerBlockerType::ENFORCER` (1) and
`BLOCKER` (2), and erases to `NONE` (0). Color Painting's Circle, Sphere and Fill
buttons reuse the same brush engine in later slices; gap fill is slice (b2).

## Upstream boundary

| Upstream | Ares destination | Included |
| --- | --- | --- |
| `GLGizmoFdmSupports.cpp:185-194` tool shortcuts, `:279-420` tool row and sliders | `web/app/src/viewport/SupportPaintingPanel.tsx` | Circle, Sphere, Fill, brush size, smart-fill angle, Vertical/Horizontal, overhang filter, highlight angle, Erase all, Done |
| `GLGizmoFdmSupports.cpp:664-677` `handle_snapshot_action_name` | `web/app/src/state/supportPainting.ts` | Left "Enforce supports", right "Block supports", Shift "Unselect all", Erase all "Reset selection" |
| `GLGizmoFdmSupports.cpp:471-485` Erase all | `PlaterSession::erase_paint(object, Support)` | Resets every model part's `paint_supports` |
| `GLGizmoPainterBase.cpp:800-945` click/drag brush events | `PaintBrushPress` on `PlaterSession::paint_brush_facets` | Single press and capsule drag segments; Smart Fill |
| `TriangleSelector.cpp:301-375` `select_patch` | `selector/select.rs` `select_patch_cursor` | Breadth-first visibility expansion, edge limit by cursor radius, overhang filter |
| `TriangleSelector.cpp:386-440` `seed_fill_select_triangles` | `selector/select.rs` `seed_fill_select` | State-independent angle-connected fill with overhang filter; `seed_fill_apply_on_triangles` sets state and collapses identical children |
| `TriangleSelector.cpp:970-1030` `select_triangle_recursive` | same | Recursive subdivision down to the cursor edge limit; tiny boundary leaves stay unselected |
| `TriangleSelector.cpp:2090-2337` cursors | `selector/brush.rs`, `selector/brush_geometry.rs` | Circle, Sphere, Capsule2D, Capsule3D; uniform scaling fast path and world-space non-uniform path; circle visibility (normal dot camera direction) |
| `TriangleSelector.cpp:1100-1107` facet visibility, `:301-365` overhang test | same, `brush_geometry.rs` | `trafo_no_translate` inverse-transpose normal, `up_direction`, inclusive `+1°` threshold from `GLGizmoPainterBase.cpp:117-120` |

`PaintBrushPress` takes the model part, active instance index, mesh triangle and
mesh-space hit, optional previous drag hit, camera in world coordinates, cursor
radius in world millimetres, smart-fill angle, raw slider overhang threshold and
up direction. `Project::paint_brush_facets` builds
`trafo = instance * part`, converts the camera to mesh coordinates with the
inverse affine transform, chooses the edge limit from the cursor radius, and
serialises only when `FacetsAnnotation::set` changed the painting so undo replays
the same edit as Color.

## Web integration

`SupportPaintingPanel` opens from the toolbar's Support Painting item (key `L`)
and writes `useSupportBrush`. `PaintedVolumes` now has an active channel:
Support Painting draws `paint_supports` leaves with the upstream blue enforcer
and red blocker colours, while Color Painting keeps the filament palette.
`paintedVolumes.ts` also sends right-button presses and drag previous hits;
`Viewport.ts` applies Vertical/Horizontal by constraining drag screen coordinates
as `GLGizmoPainterBase.cpp:874-880` does. `useSupportPainting.ts` fetches facets
when `paintTimestamps.support` changes.

The overhang filter checkbox sends the highlight angle as the paint threshold
when checked and `0` (disabled) otherwise. Highlighting overhang faces in the
viewport shader, the native support preview volume and `select_facets_by_angle`
are not part of this slice: upstream's support preview function has no call site
in the tree and the angle-selection helper has no caller.

## Verification

- `tools/chain-probe/triangle-paint.cpp` compiles against pinned libslic3r
  (`3c88cf76`) with `SLIC3R_GUI=OFF`; `triangle-paint.nix` is a normal oracle
  variant.
- `plater_paint_brush.rs` sends 500 deterministic random action lists over five
  meshes (box, small-triangle sphere, thin part, open mesh, multi-volume with a
  negative part), identity, rotation, mirror and non-uniform instance transforms,
  and above/below/close/side cameras. Each action (Circle, Sphere, Capsule drag,
  Smart Fill angle 0..90, overhang filter, Shift erase, states over the other,
  Erase all) compares `get_triangle_as_string` for every triangle; two cases also
  compare G-code through Native and Ares.
- `web/e2e/supportPainting.spec.ts` covers the panel Fill/right-click/Erase all
  saved `paint_supports` nibbles and Native slice equality, the overhang filter,
  Circle splits and Erase all.
