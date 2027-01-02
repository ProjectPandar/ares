# Camera projection: perspective and orthographic (TODO 863)

Status: architecture and implementation proposal for S0; no Ares behaviour changed by this document.

Scope: OrcaSlicer 2.5.5 (`OrcaSlicer/src/slic3r/GUI/...`, `OrcaSlicer/src/libslic3r/AppConfig.cpp`)
camera projection switching, its automatic switching, its two projection matrices and zoom semantics,
every main-canvas consumer whose math depends on the projection, and the Ares web viewport changes
needed for S1. S2 (auto perspective) and S3 (Speed Dial row) build on the same state.

## Original behaviour

### Options and UI

`AppConfig::set_defaults` seeds two keys: `use_perspective_camera` defaults to `true`
(`AppConfig.cpp:262-263`) and `auto_perspective` defaults to `false` (`:265-266`). The camera starts
as `Camera::EType::Perspective` (`Camera.hpp:65`; `Plater.cpp:8288-8296` reads the config into the
camera on startup and enables writing `use_perspective_camera` back on type changes, `Camera.cpp:51-60`).

There are four UI entries, all sharing the two keys:

| Entry | Source | Text / behaviour |
| --- | --- | --- |
| Main window View menu, radio row | `MainFrame.cpp:3447-3465` | **Use Perspective View** sets `use_perspective_camera = true`; **Use Orthogonal View** sets it `false`; the radio state is read from the config each menu update (`:3461-3464`). |
| Main window View menu, check row | `MainFrame.cpp:3466-3472` | **Auto Perspective** toggles `auto_perspective`; tooltip: "Automatically switch between orthographic and perspective when changing from top/bottom/side views." Enabled only on Prepare/Preview. |
| Canvas view menu (the lower-left toolbar menu) | `GLCanvas3D.cpp:11383-11387` | Row **Perspective** checked from `use_perspective_camera`; clicking flips the config and calls `update_ui_from_settings()`. |
| Speed Dial command | `NativeCommands.cpp:329-335` | `view_toggle_perspective`, title **Toggle Perspective**, group **View**; calls `Camera::select_next_type()` (Perspective -> Ortho -> Perspective, `Camera.cpp:62-69`). |

### Switching and auto perspective

`Camera::set_type` only changes when the new type is Ortho or Perspective; it sets
`m_prevent_auto_type = true` and, when config updates are enabled, writes
`use_perspective_camera = (m_type == Perspective)` (`Camera.cpp:51-60`). `auto_type(preferred)`
returns immediately when `auto_perspective` is false. For a preferred Perspective it only applies
when `!m_prevent_auto_type`, then clears the flag; for a preferred Ortho it always applies and clears
the flag (`Camera.cpp:71-85`). The initial `m_prevent_auto_type` is true (`Camera.hpp:64`), so a
manual selection pins the camera until a view selection or a click switches it again.

`select_view` applies `auto_type(Perspective)` for `iso`/`plate`/`topfront` and
`auto_type(Ortho)` for `left`/`right`/`top`/`bottom`/`front`/`rear` (`Camera.cpp:119-155`). Orbit
dragging calls `auto_type(Perspective)` (`GLCanvas3D.cpp:4819` gesture rotation, `:5441` mouse
rotation); the 3D navigator calls `auto_type(Perspective)` while dragging and `auto_type(Ortho)` when
the clicked face is back/top/right/left/bottom/front, otherwise `auto_type(Perspective)`
(`GLCanvas3D.cpp:6995-7009`); the 3D mouse controller calls `auto_type(Perspective)` in
`Mouse3DController.cpp:355`; DesignCanvas calls it in `CAD/DesignCanvas.cpp:69`.

### Projection formulas

`Camera::apply_projection(box, near_z, far_z)` (`Camera.cpp:292-332`):

1. `calc_tight_frustrum_zs_around(box)` transforms the box into eye space, sets
   `near = -max_z - 10`, `far = -min_z + 10`, enforces a minimum 50 mm range around the midpoint, and
   if `near < 100` moves the camera away by the difference and shifts both planes (`:292-303,520-558`).
   The near/far calculation is the same for both projections.
2. Half extents are `w = viewport_width / 2 / zoom`, `h = viewport_height / 2 / zoom` (`:305-310`).
3. Orthographic: `w,h` are used unchanged and `m_gui_scale = 1` (`:314-319`). Perspective: they are
   multiplied by `near / distance` and `m_gui_scale = near / distance` (`:320-328`), so at the
   target plane the extent stays `viewport / zoom` in both projections.
4. `apply_projection(left, right, bottom, top, near, far)` builds the 4x4 matrix: Ortho has
   `[2/dx, 2/dy, -2/dz, -(left+right)/dx, -(bottom+top)/dy, -(near+far)/dz, 1]`; Perspective has
   `[2*near/dx, 2*near/dy, -(near+far)/dz, -2*near*far/dz, -1]` and the off-centre terms
   (`Camera.cpp:334-361`).

`Camera::get_near_left/right/top/bottom/width/height` (`Camera.cpp:198-268`) invert those matrices:
Perspective uses `near * (m02 ± 1) / m00` and `2*near/m11`; Ortho uses
`∓1/m00 - 0.5*m00*m03` and `2/m00`. `get_fov()` returns the real FOV for Perspective and `0` for
Ortho (`:270-280`).

Zoom is **pixels per world millimetre at the target plane** in both modes (`Camera.hpp:188`).
`calc_zoom_to_bounding_box_factor` projects the eight box corners onto the plane perpendicular to
the view forward axis, measures the extents `dx,dy` along the camera right/up axes, multiplies by
margin (default `1.025`, `Camera.cpp:31-32`) and returns `min(viewport_width/dx, viewport_height/dy)`
(`:561-616`). `zoom_to_box` sets `m_zoom` and target but leaves distance unchanged (`:363-372`);
`zoom_to_volumes` does the same after a convex-hull fit (`:618-674`). `set_zoom` clamps to
`min_zoom = 0.2 * factor(scene_box)` and `max_zoom = 250` (`Camera.cpp:107-117`,
`Camera.hpp:187-188`). `m_gui_scale` is the only projection-dependent scale exposed to callers
(`1` for Ortho, `near/distance` for Perspective); `get_inv_zoom() = 1/zoom` is the world-units-per-
pixel value used for fixed-size gizmos and markers in both modes.

### Other canvas branches on the camera type

| Consumer | Original branch |
| --- | --- |
| Pan | `pan_camera` (`GLCanvas3D.cpp:215-243`) uses `depth_scale = (anchor - camera_pos)·forward` for Perspective and `1` for Ortho, then scales the screen delta by `2 * depth_scale / (projection[0,0] * viewport_width)` and the Y coefficient. `get_camera_pan_anchor` returns `camera.get_target()` directly for non-Perspective (`:12344-12349`), so orthographic panning never raycasts. |
| Orbit pivot / rotation | `get_camera_orbit_target` (`GLCanvas3D.cpp:12286-12327`) chooses plate, selection or volume box center for both projections; free-camera returns null. Rotation itself uses the view matrix only. The post-rotate `auto_type(Perspective)` is projection-dependent (`:4819,5441`). |
| Zoom to box / wheel / zoom-to-mouse | `calc_zoom_to_bounding_box_factor` and `apply_projection` above; wheel `zoom_to_mouse` (`GLCanvas3D.cpp:4647-4665`) translates by the world-space difference between mouse and center unprojected positions, then translates the inverse difference scaled by `origin_zoom/new_zoom`, which works with either projection's unproject. |
| Picking and rays | `CameraUtils::ray_from_screen_pos` (`CameraUtils.cpp:94-103`): Ortho unprojects the screen point and uses `camera.get_dir_forward()` as direction; Perspective unprojects the near point and uses `point - camera_position` (`:110-128`). `SceneRaycaster.cpp:193-197` uses `camera_forward` as the front-face view direction for Ortho and `hit - camera_position` for Perspective. `SurfaceDrag.cpp:373-377` uses `-camera.get_dir_forward()` for Ortho and `camera_position - world_position` for Perspective. Rectangle selection builds a separate framebuffer camera, copies the camera type, and fits the rectangle using the type-dependent `get_near_left/bottom/width/height` (`GLCanvas3D.cpp:8523-8552`). |
| Gizmos / markers | `Camera::get_inv_zoom()` = `1/zoom` is used as world-units-per-pixel (`GLGizmoBase::INV_ZOOM` at `GLCanvas3D.cpp:10477`, marker scales `:1225,1264`, `GLToolbar.cpp:1333`, `SceneRaycaster.cpp:249`, `GLGizmoMeasure.cpp:648,1530`, `GCodeViewer.cpp:3257-3258`), so it is the same in both projections. The near-plane expansion helper uses the type-dependent `get_near_*` at `GLCanvas3D.cpp:8529-8533`. `GLCanvas3D.cpp:975` and `PartPlate.cpp:2812-2819` have a perspective-only `0.001` label post-projection scale workaround; it is not applied in Ortho. |
| SSAO | `_render_ssao_pass` (`GLCanvas3D.cpp:8867-8938`) passes the inverse of the current projection matrix to `ssao.fs`; `view_pos` unprojects NDC with `inv_projection_matrix` (`ssao.fs:22-31`) and is explicitly valid under both projections. `z_far` feeds only the mix of the 2..4 px sampling radius (`:69`); the slope normal test is view-space geometry. |
| Shadow depth | `_render_shadows` (`GLCanvas3D.cpp:9344-...)` builds its own orthographic light-space projection and fits the light box to the casters and plate reach (`:9408-9480`); the main camera type does not enter the shadow matrix or depth test. Orbit light direction uses the view rotation (`:9367-9370`); shading samples world position/eye normal. |
| Outline/depth linearisation | `GLVolume::render_with_outline` / `gouraud.fs` depth silhouette uses `z_near`/`z_far` and the perspective depth-to-view formula (`gouraud.fs:107-120`), without a camera-type branch. `Camera::apply_projection` still supplies the same clamped near/far for Ortho. |

## Ares today: every place that takes the camera

`git grep PerspectiveCamera -- web/app/src` returns 22 files (the main canvas plus the independent
texture preview). The table lists what each does today and what it needs when the main camera can be
orthographic. "Type only" means the file only declares a field or parameter typed
`THREE.PerspectiveCamera` and uses `matrixWorld`, `projectionMatrix`, `project()` or a
`Raycaster`; it keeps working if the single camera object carries the correct Three flags and
projection matrix.

| File (line of `PerspectiveCamera`) | What it does today | Needed in the other projection |
| --- | --- | --- |
| `web/app/src/viewport/Viewport.ts:95` | Owns the one `THREE.PerspectiveCamera(35, 1, 0.5, 20000)`; feeds it to picking, gizmos, cut, brim ears, measure, centre of mass, section, outline, post-process and shadow passes; `#draw` publishes `data-camera`; `#fitCanvas` updates aspect/projection; `#panAnchor` computes the perspective anchor. | Create the single `ViewCamera` subclass; set/restore projection from state with target distance so target-plane size is preserved; update projection on resize/zoom; return target as pan anchor for Ortho; include `projection` in `data-camera` for tests. Real change. |
| `viewport/camera.ts` (28,40,79,99,117,169,205,230,278,325,333,361) | All camera math and three.js camera setup: `selectView`, `zoomToBox` (perspective distance fit using fov), `rotateOnSphere`, `recoverFromFreeCamera`, `rotateCameraByDrag`, `panCameraByDrag` (fov/depth), `tightNearDepth`, `clampCameraZoom` (fov/zoom), `zoomCameraByWheel` (fov zoom-to-mouse), `cameraTurn`, `zoomToTarget`, `zoomByStep`. | Add an orthographic branch to `zoomToBox` (projected box extent / viewport fit, or equivalent target-height solve), `panCameraByDrag` (depth scale 1 and projection coefficients), `zoomCameraByWheel` (ortho near-plane/NDC displacement), `clampCameraZoom` (Orca pixels/mm limits through the shared scale), and a shared `worldUnitsPerPixel(camera, point, viewportHeight)` helper. Perspective formulas stay unchanged. Real change. |
| `viewport/cameraNavigation.ts:14` | Host interface with `camera: PerspectiveCamera`; wires pan/orbit/wheel to `camera.ts`; touchpad orbit/pan. | Type stays satisfied by the subclass. Pan anchor comes from the host (`Viewport`), orbit pivot is unchanged; behaviour follows `camera.ts` helpers. Small/no direct change. |
| `viewport/gizmos.ts:135` | Gizmo handle world size at lines 260-263 and 332-335 uses `distance * tan(effectiveFOV/2) / height`. | Use `worldUnitsPerPixel(camera, center, height)` so Ortho uses `2 / (projection[1][1] * height)` (Orca `INV_ZOOM`/px-mm) instead of FOV. Raycast hits already use `setFromCamera`. Real change. |
| `viewport/cutPlane.ts:57` | Cut-plane handle radius at lines 128-131 uses `2 * tan(fov/2) * distance / height`; plane drag raycasts via `camera`; camera forward used for rotation. | Use `worldUnitsPerPixel(camera, plane center, height)` for handle radius. Raycast and plane math need no change once the camera reports its type. Real change. |
| `viewport/cutConnectorMeshes.ts:100` | Projects connector world points to screen with `Vector3.project(camera)`. | Works with either projection; type only. |
| `viewport/centerOfMassGeometry.ts:13,23,36` | `projectPoint` uses `project`; `worldPerPixel` at lines 23-27 uses depth/FOV; `projectedRadius` converts marker px radius to world using it. | Delegate `worldPerPixel` to the shared ortho-aware helper (constant world units per pixel in Ortho, depth-scaled in Perspective). `projectPoint` works. Real change. |
| `viewport/centerOfMass.ts:41,67,232,276,292,375` | Overlay renderer, marker update, detail placement, projection through `centerOfMassGeometry`. | Type only; follows the geometry helper. |
| `viewport/objectLabels.ts:18` | Projects instance centre with `camera.project` and sorts labels by eye-space `z`. | Works in both projections (Ortho eye z is linear, ordering preserved). Type only. |
| `viewport/outlinePass.ts:60` | Passes `camera.near`/`camera.far` to the outline depth shader; renders depth and outline with the current camera; shadow uniforms. | Works in both projections with the camera's near/far; no projection branch in the shared outline shader (same as `gouraud.fs:107-120`). Type only. |
| `viewport/platePick.ts:15` | Caches `camera.matrixWorld` and `camera.projectionMatrix`; projects plate corners for the E2E `data-plate-picks` probe. | Works with either projection matrix; the cache key already includes the full projection matrix, so toggling invalidates it. Type only. |
| `viewport/postProcess.ts:92` | SSAO pass copies `camera.far`, `camera.projectionMatrixInverse` and the view rotation to `ssao.fs`; FXAA is screen-space. | Works in both projections (`ssao.fs:22-31` unprojects with the inverse projection). Type only. |
| `viewport/rectanglePicking.ts:37` | Clones the camera and calls `setViewOffset(fullWidth, fullHeight, left, top, width, height)` to render only the rectangle. | `clone()` must preserve the projection mode and orthographic half-height; `setViewOffset` must produce the sub-frustum for the orthographic matrix too. Real change in `ViewCamera`/this file. |
| `viewport/selectionRectangleTool.ts:23,39` | Stores the camera and passes it to `pickRectangle`; DOM rectangle. | Type only. |
| `viewport/viewportMeasure.ts:12,36-40` | `worldToClient` projects; `ray` and `hit` use `Raycaster.setFromCamera`; `pixelSize` uses depth and `getEffectiveFOV`. | Replace `pixelSize` with `worldUnitsPerPixel(camera, point, height)`; ray/hit work through Three's orthographic ray branch. Real change. |
| `viewport/viewportSection.ts:12,19,61` | Holds camera for `cameraForward()` (`getWorldDirection`). | Works in both projections; type only. |
| `viewport/viewportTurn.ts:3` | `cameraTurn` reads `matrixWorldInverse` for the view-turn subscription. | Works in both projections; type only. |
| `viewport/viewportZoom.ts:7` | Builds the target box and calls `zoomToBox`. | Works through the `camera.ts` ortho branch; type only. |
| `viewport/layerRangeHints.ts:124` | `updateCamera` reads `getWorldDirection` for draw order. | Works in both projections; type only. |
| `viewport/brimEars/tool.ts:28,35` | Holds camera; pointer ray through `Raycaster.setFromCamera`. | Works once `setFromCamera` selects the orthographic branch; type only. |
| `viewport/brimEars/overlay.ts:28,45` | Holds camera; `#unobscured` casts from `camera.position` toward each candidate point (lines 280-286) for visibility. | In Ortho the ray must be parallel to `-camera.getWorldDirection()` from the candidate point, not from the eye, otherwise it still tests a perspective cone. Small real change. |
| `shell/TexturePreview.tsx:175,225` | Independent texture-edit dialog with its own 45° perspective preview camera (`DEFAULT_VIEW` rotation/zoom); not the platen canvas camera. | None; stays perspective. |
| `viewport/shadowLight.ts` (not in grep; takes `THREE.Camera`) | Static light direction is the world light rotated into the eye via `matrixWorldInverse`; Orbit uses the fixed eye light. | Works for either projection; the shadow map itself is an orthographic light pass independent of the main camera. No change. |
| `viewport/shadows.ts` (not in grep; shadow pass) | Depth map target, orthographic light fit, receiver shader; receives the main camera only for `shadowLightDirection`. | No projection branch. The main-camera shadow uniforms still receive the light-space matrix, not the main projection. No change. |
| `viewport/ssao.ts` (shader) | `viewPos` unprojects with `invProjectionMatrix`; `upView` is world +Z in view space; radius mixes on view depth. | No change; both projections are valid per `ssao.fs:22-31`. |

Existing Ares test helpers `web/e2e/cameraProjection.ts` and `web/e2e/groupTransformPointer.ts`
recompute the projection from `data-camera` using the fixed 35° perspective formulas. They need an
orthographic branch (or the extra `projection`/half-height fields in `data-camera`) for S1 tests;
only tests use them.

## Recommendation: one camera object

Use **one camera object** for the whole viewport: a small `ViewCamera extends THREE.PerspectiveCamera`
whose existing `PerspectiveCamera` type remains compatible with all 22 files, while its runtime
type flags and `updateProjectionMatrix()` switch.

- Three's type checks read flags on the camera object, not its JS class: `Raycaster.setFromCamera`
  uses `camera.isPerspectiveCamera` first and `camera.isOrthographicCamera` second
  (`three/src/core/Raycaster.js:121-137`); `WebGLRenderer` sets the built-in `isOrthographic`
  uniform from `camera.isOrthographicCamera === true` (`three/src/renderers/WebGLRenderer.js:2634`).
  The segment shader's gloss already uses `isOrthographic` (`segmentShader.ts:303`) and its section
  `find_cut` uses the same flag; SSAO uses the inverse projection (`ssao.ts`), and the object shaders
  do not need a projection branch.
- `ViewCamera` keeps `view_matrix`/`projectionMatrix`/`projectionMatrixInverse` and position/target
  in one object. It exposes `projection: "perspective" | "orthographic"`; `isPerspectiveCamera` and
  `isOrthographicCamera` are defined as dynamic accessors (the base constructor's own data
  properties are redefined) so Three's raycasting, renderer uniform and any `is*Camera` test see the
  active mode. `updateProjectionMatrix()` delegates to `PerspectiveCamera` in perspective mode and
  writes the Orca orthographic matrix in orthographic mode; `clone()`/`copy()` must carry the mode
  and the orthographic target height (rectangle picking uses a clone).
- Orthographic projection uses the target-plane half-height model. On a switch from perspective,
  capture `halfHeight = distance_to_target * tan(fov/2) / zoom` (the current target-plane half
  height) and keep `orthoHalfHeight` proportional to `1/zoom`; switching back keeps the same
  `distance`, `fov`, `zoom` and therefore the same target size. `zoomToBox` in Ortho resets the
  reference to the fixed 1000 mm eye distance (`camera.ts:74-77`) and computes zoom from the
  projected box extents and viewport aspect, matching `Camera.cpp:561-616` rather than the
  perspective corner-depth fit. All orbit/pan/wheel operations preserve camera-target distance, so
  the same reference keeps the target size stable.
- Shared helpers keep the differences in one place: `worldUnitsPerPixel(camera, point, viewportHeight)`
  returns `2 / (projectionMatrix[1][1] * height)` in Ortho and the existing depth/FOV formula in
  Perspective; `panCameraByDrag` uses the projection coefficients and depth scale 1 in Ortho;
  `zoomCameraByWheel` uses the same target-plane delta in either mode; `zoomToBox` branches its fit
  formula; `Viewport.#panAnchor` returns the target in Ortho (no raycast) like
  `GLCanvas3D.cpp:12348-12349`; `brimEars/overlay.#unobscured` and `SurfaceDrag`-style placement use
  the view forward for the parallel ortho ray.
- Cost in camera files: **9 real changes** — new `viewCamera.ts`, `camera.ts`, `Viewport.ts`,
  `gizmos.ts`, `cutPlane.ts`, `centerOfMassGeometry.ts`, `viewportMeasure.ts`, `rectanglePicking.ts`,
  `brimEars/overlay.ts` (plus test-only `cameraProjection.ts`/`groupTransformPointer.ts`), far below
  15. The other 13 files keep their `PerspectiveCamera` annotations and just work. The UI/state files
  for S1 are separate: `state/persistence.ts`, `viewport/viewMenuState.ts`, `CanvasToolbar.tsx`, a
  new top-menu component for the two original radio rows, and `TopBar.tsx`.

## S1 implementation and tests

- State: add stored `usePerspectiveCamera` (original key `use_perspective_camera`, default `true`)
  and reserve `autoPerspective` (original `auto_perspective`, default `false`, S2) in
  `StoredConfig`/`DEFAULTS`/`isStoredConfig`; initialize the projection view state from the stored
  value and persist each switch. The initial setting is perspective.
- UI: add the top **View** menu with `Use Perspective View` and `Use Orthogonal View` radio rows
  (original MainFrame texts/order; Auto Perspective stays for S2), and the canvas View menu
  `Perspective` check row (`GLCanvas3D.cpp:11383-11387`) backed by the same state. Switching the
  view menu row uses the same toggle as the radio rows and persists `use_perspective_camera`.
- Viewport: on state change set `ViewCamera` projection preserving target-plane size; update
  `#draw`'s `data-camera` with `projection` (and orthographic scale) for probes; call
  `updateProjectionMatrix()` after resize and zoom; make picking/raycaster/gizmo/cut/measure/
  rectangle/SSAO paths use the shared orthographic behavior.
- Browser tests first (`web/e2e/cameraProjection.spec.ts`): in perspective the bed's parallel edges
  converge in the plate view; in orthographic the same edges stay parallel (project coordinates and
  pixel samples); click-selection, a 10 mm move-arrow drag and a cut-plane handle drag give the same
  world values in both modes; Preview legend and toolpath picking (hover/click/tool marker) work in
  both modes; switching keeps a known target feature's screen size. Pictures: original 2.5.5
  captures `orig-perspective-plate.png`, `orig-perspective-front.png`,
  `orig-orthographic-plate.png`, `orig-orthographic-front.png` and matching Ares captures under the
  TODO 863 capture directory.

Included: perspective/orthographic switch, stored default, menu and view-menu rows, target-size-
preserving switch, ortho-aware pan/zoom/gizmo/cut/measure/picking/SSAO paths, and the S1 browser
coverage. Deferred: S2 Auto Perspective state/row/automatic switching, S3 Speed Dial
`view_toggle_perspective`, and thumbnail camera paths (already fixed to Ortho in
`Plater.cpp:7916,7931,18425-18442,20576-20619`).
