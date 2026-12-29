# Web canvas toolbar and section view (GLCanvas3D 2.5.5)

## Upstream boundary

`GLCanvas3D.cpp:11190-11535` canvas toolbar/panel, `:2046-2078` section ratio state,
`:12244-12267` section plane from the owner volumes bounding box, `:4620-4635` Alt+wheel,
`:9926-9960` section caps, `:717-722,1077` shared section view owner, `GLGizmosCommon.cpp`
ObjectClipper ratio/plane rules and `GLGizmosManager.cpp:480-520,635-660`.

Slice 1 implements the shared section plane state, the lower-left canvas toolbar with
the Section view button and its click/wheel/right/middle actions, the section panel
(slider 0..1, %.2f number, Set viewing angle, Reset, tips), Alt+wheel, the plane formula
from the owner volumes bounding box (toolpath fallback in Preview), arbitrary-plane cap
triangles in `ares-core` (`geometry::cut_mesh::cut_closed_mesh_with_plane`, built from the
existing z-cut triangulation), and a single picking filter helper.

## Table clarifications / gaps

- The view menu (rows 5-10, 13-16) is slice 2; Preview clipping and option-marker filtering
  (row 24) is slice 3; Perspective (row 12) is slice 4 after the W42 camera branch.
- Realistic View (`GLCanvas3D.cpp:8640-8665` and the shadow/SSAO/preview keys) and Center of
  mass (`GLCanvas3D.cpp:1160-1200`) are intentionally **not** menu entries yet: no menu
  entry without a visible effect. Realistic View is a later slice. Center of mass is
  tracked as TODO 731 (table first, after 723).
- Overhangs is built in slice 2 (`show_overhang`, `GLCanvas3D.cpp:1764`,
  `3DScene.cpp:1331` `slope.actived`, default `slope.normal_z` `3DScene.hpp:557`), excluding
  modifiers and the wipe tower.
- The zoom button uses all of `GLCanvas3D.cpp:11258 ff.` (empty/selected zoom to bed,
  selection or assembly volumes) rather than only Fit.
- View settings live in `web/app/src/state/canvasView.ts` with the exact app-config names
  and defaults from `GUI_App`/`AppConfig`; `preferences.ts` is untouched. Shortcut actions
  are offered as one function per action for W42 TODO 722.

Stubs/differences for slice 1: browser rendering uses Three.js local clipping planes for
the volumes; caps are core triangles rendered with the volume colour (volume colour comes
from the active filament/selection material). Preview does not clip yet (slice 3).
