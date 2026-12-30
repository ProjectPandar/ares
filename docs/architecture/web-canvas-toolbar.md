# Web canvas toolbar and section view (GLCanvas3D 2.5.5)

## Upstream boundary

`GLCanvas3D.cpp:11190-11535` canvas toolbar/panel, `:2046-2078` section ratio state,
`:12244-12267` section plane from the owner volumes bounding box, `:4620-4635` Alt+wheel,
`:9926-9960` section caps, `:717-722,1077` shared section view owner, `GLGizmosCommon.cpp`
ObjectClipper ratio/plane rules and `GLGizmosManager.cpp:480-520,635-660`.

Slice 1 implements the shared section plane state, the lower-left canvas toolbar with
the Section view button and its click/wheel/right/middle actions, the section panel
(slider 0..1, %.2f number, Set viewing angle, Reset, tips), Alt+wheel, the plane formula
from the owner volumes bounding box (toolpath fallback in Preview), cap triangles in `ares-core` (`geometry::section_cut::cut_mesh`, the
`MeshClipper::recalculate_triangles` port), and a single picking filter helper.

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
the volumes; caps are core `MeshClipper` triangles in one grey face (0.25, 0.25, 0.25), computed in the
worker per plane with one `Float32Array` and cached per volume. Preview does not clip yet (slice 3).

Prime tower: the Prepare view draws no prime tower today, so the plane box does not include one yet. When the Prepare tower estimate is ported (`partplate_list` / `arrange_job::wipe_tower` shown tower box), `collect_volumes` in `plater/session/section_cut.rs` needs its box added before the plate boxes.

## Rows outside slice 2 and the main-window View menu

| Row | Source | State / key | Ares today |
|---|---|---|---|
| Perspective | `GLCanvas3D.cpp:11405-11413` | `use_perspective_camera` (AppConfig) | `Viewport` uses one `PerspectiveCamera`; orthographic switch belongs to the perspective slice |
| Realistic View | `GLCanvas3D.cpp:11393-11400` | `opengl_realistic_mode` (AppConfig) | stored setting only until the W25 model material provides a realistic pass |
| Show raw G-code (belt only) | `GLCanvas3D.cpp:11459-11473` | runtime `is_belt_show_designed`; Preview only and `is_belt_view()` | no belt designed/upright viewer mode; row hidden unless belt preview exists |
| Main window View menu: Labels, Overhangs, Outline, Gridlines, Wireframe | `MainFrame.cpp:3440-3600` | same AppConfig/runtime states as the canvas menu (`show_labels`, `show_overhang`, `show_outline`, `show_plate_gridlines`, `show_wireframe`) | one state per switch for both menus; rows whose renderer is deferred are omitted until their effect exists |

Deferred to slice 3 (W25 material): Outline (`GLCanvas3D.cpp:9849-9910` wireframe shader), X-Ray (`resources/shaders/140/xray.fs`, `GLCanvas3D.cpp:9962-10005`), Labels (`GLCanvas3D::Labels::render`, `:879`), Overhangs (`resources/shaders/140/gouraud.fs:254-264`, `Plater.cpp:7410`), Wireframe (`gouraud.fs` `show_wireframe`).
