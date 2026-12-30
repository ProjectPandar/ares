# Prepare model shading: the 140 `gouraud` light

Port of the model-volume light in OrcaSlicer 2.5.5 `resources/shaders/140/gouraud.vs/.fs`
and its CPU colour rules in `src/slic3r/GUI/3DScene.cpp:114-127, 195-203, 242-300,
333-405, 1265-1358` (TODO 765). The Prepare view draws every model part, modifier volume and
painted part through one material with the original terms:

- `gouraud.vs`: eye-space lights (`LIGHT_TOP_DIR=(-0.4574957,0.4574957,0.7624929)`,
  `LIGHT_FRONT_DIR=(0.6985074,0.1397015,0.6985074)`), `ambient 0.3`, top diffuse
  `0.8*0.6 = 0.48` and specular `0.125*0.6 = 0.075` with exponent 20, front diffuse
  `0.3*0.6 = 0.18`. The vertex shader computes the original `intensity` pair in EYE space and
  interpolates it; `gouraud.fs` writes `vec3(intensity.y) + color.rgb * intensity.x` with
  `color.a` unchanged.
- The original works in display-space sRGB numbers and writes them unchanged. The material
  takes filament/modifier colours as raw 0..1 bytes (no `THREE.Color` sRGB/linear round trip)
  and its raw `ShaderMaterial` has no tone-mapping or colour-space include; the renderer's
  other materials keep their normal Three colour path.
- Modifier colours and alphas are the `3DScene.cpp:195-203` constants:
  negative `(0.3,0.3,0.3,0.4)`, parameter modifier `(1,1,0,0.6)`, support enforcer
  `(0.3,0.3,1,0.4)`, support blocker `(1,0.3,0.3,0.4)`. Modifier volumes are transparent,
  sorted back-to-front and depth-written as the original's transparent pass
  (`3DScene.cpp:1230-1248, 1400`).
- `adjust_color_for_rendering` (`3DScene.cpp:114-127`): alpha is lifted to 0.1 (0.3 when the
  source was fully transparent in the transparent pass), and colours whose RGB are all below
  0.2 are lifted to grey `0.2 + 0.3 * (1 - alpha)` so a black filament still shades.
- Selected volumes use `GLVolume::brighten_color` (`3DScene.cpp:242-300, 377-383`): HSL
  lightness +0.25 capped at 1; there is no orange tint and no outline yet (slice 2 adds the
  silhouette).
- The old `HemisphereLight` and two world-fixed `DirectionalLight`s in `Viewport.ts` are
  removed; the Preview tool marker becomes unlit `MeshBasicMaterial` because no material in
  the scene uses lights any more.

Tests (`web/e2e/gouraudShading.spec.ts`) read the middle of the cube face from the WebGL
canvas and compare with the official 2.5.5 pixels at tolerance 2 per channel:

| View | Unselected | Selected |
| --- | --- | --- |
| Top / Front / Bottom (orthographic) | `(192,93,62)` | `(199,166,156)` |
| Default plate, top / front | `(199,96,64)` / `(115,56,37)` | `(206,172,162)` / `(119,99,93)` |

The black fixture (`#000000` lifted to 0.2) checks `(42,42,42)` / `(94,94,94)` on the plate
top and `(40,40,40)` / `(91,91,91)` in the top view. The modifier fixture checks the
`(1,1,0,0.6)` blend over the scene backdrop against the exact lit colour. The bottom view
fixture sits at z 4.9 (bottom face -0.1) so the bed plane does not cover the face; the bed
itself stays with W29.

## Silhouette, outside-bed darkening and overhang highlight

The second slice moves the three remaining model-shading effects into the same material:

- The selected outline is off by default (`3DScene.cpp:1362`, `show_outline` default false
  `AppConfig.cpp:413-414`). When enabled, each selected ModelPart volume runs the
  `render_with_outline` depth pass (`3DScene.cpp:568-693`): one depth target per viewport
  sized like the drawing buffer, one depth pass per volume, then the `is_outline` pass of
  `gouraud.vs/.fs`. The vertex shader moves each vertex 3 px along its own face normal and
  the fragment shader keeps only fragments where `DetectSilho` finds a depth jump (`INFLATE
  1`, tolerance 0.04 in view space; WebGL2 has no `sampler2DMS`, so the file's own
  `sampler2D depth_tex` branch with n = 1 is ported). The colour is `mix(lit fill,
  getBackfaceColor(lit fill), s)` (252 for this fill, not constant white). The depth target
  is `DEPTH_COMPONENT32F`; because Ares' camera has the fixed 0.5..20000 frustum, a small
  float32 depth quantization floor is applied to the tolerance so a flat face stays clean.
- The core (`project_slice/state/print_volume.rs`) classifies the bed and every volume's
  `GLVolumeCollection::check_outside_state` `partly_inside` flag; `scene` and `layout` JSON
  carry `printVolume` (`type` 0 rectangle, 1 circle, 2 custom, `xyData`, `zData`) and
  `partlyInside` per volume/instance. The page only copies those numbers to the uniforms
  (`GLCanvas3D.cpp:9719-9745`, `3DScene.cpp:1298-1311`, `gouraud.fs:273-306`). Rectangle
  bounds are inflated by `SceneEpsilon = 1e-4`, circle centre/radius are unscaled to mm with
  `radius + 1e-4`, and custom shapes stay type 2. On the 0..220 bed a cube spanning x
  212..222 keeps `(192,93,62)` inside and darkens to `(128,62,41)` outside; on the shipped
  FLSun V400 round bed a cube at x 148 darkens outside the radius-150 circle.
- Overhang highlight moves from `paintOverlay.ts` into the fragment shader
  (`gouraud.fs:254-266`, `GLCanvas3D.hpp:580-588`, `GLGizmoFdmSupports.cpp:99, 229, 445`):
  `slope.normal_z = -cos(highlight_angle)`, computed in world space from the inverse-transpose
  world normal. Fragments within |z| < 0.1 of the plate use LightBlue `(0.73,1,1)`; downward
  faces with `world_normal_z < slope.normal_z - 1e-4` mix half the base colour with LightRed
  `(0.78,0,0)`. The highlight applies to ModelPart volumes only (not modifiers or the wipe
  tower). The opaque pass ignores the original alpha 0.8; the shader writes alpha 1 so the
  premultiplied WebGL canvas keeps the RGB. On the selected bottom face at z -0.3 with
  highlight 30 this gives `(178,83,78)` after the selected brightening and the `.7917279`
  bottom light.
- The shared `ModelMaterials` belong to the one WebGL context (`sharedGl`), so the Preview
  viewport's inactive support-painting effect no longer clears the Prepare viewport's slope
  angle.

Tests in `web/e2e/gouraudShading.spec.ts` cover all three effects alongside the slice 1
pixel table.

Deferred to slice 3: gizmo handle `gouraud_light`.

## Gizmo handles

`GLGizmoBase::render_grabbers` (`GLGizmoBase.cpp:428-446`) draws the Move and Scale
grabbers with `gouraud_light` (`resources/shaders/140/gouraud_light.vs/.fs`) and
`emission_factor = 0.1`; `GLGizmoScale.cpp:366-370` uses the same shader for its scale
cubes. `gouraudLightMaterial` keeps the eye-space lights, raw display-space colour and adds
the emission term to `intensity.x`. The Move arrows and Scale cubes use it in both single
and group placements; the rotate rings and connection lines stay unlit as the original's
flat/dashed lines.

On the official 2.5.5 plate view the scale cubes' visible top faces measure
`(235,55,84)` for X, `(92,184,22)` for Y, `(43,125,215)` for Z and `(0,235,235)` for the
uniform grabber. The E2E test reads those four grabber faces in the Ares plate view.

## Selection box

`Selection::render` (`Selection.cpp:2006-2017, 2606-2760`) draws the white 20 % corner
brackets of the current reference box (world or object axes; one object, one instance, a
part or several objects), 1.5 px thick with depth test, the auto-drop arrows below the four
bottom corners when any selected object has `auto_drop` off, and yellow boxes of the other
copies of a part selected in Volume mode. The box is hidden while any gizmo is open
(`GLCanvas3D.cpp:10150-10158`). The window reference for a selected cube in Top view is
`~/ares-evidence/w36/todo668/w25-765-selected/screenshots/top.png` (white at the four
corners only); two selected objects and a rotated object are
`~/ares-evidence/w36/todo668/w25-a6-two-objects/screenshots/top.png` and
`~/ares-evidence/w36/todo668/w25-a6-rotated/screenshots/top.png`.

## Not ported yet

| Feature | Upstream source | What the user sees | Status |
| --- | --- | --- | --- |
| Translucent filaments | `gouraud.fs` `translucent_filament_color`; `parseHex` drops the alpha byte | No see-through filament shells; every filament is opaque | later |
| Per-extruder printable heights (H2D/H2C) | `gouraud.fs` `extruder_printable_heights`, `3DScene.cpp` | The band above the shorter nozzle's height is not darkened | later |
| Shadows and realistic view | `gouraud.fs` `shadow_shade`, `GLCanvas3D.cpp` realistic view keys | No cast shadows or shadow-map softness | later |
| Sinking contours | `3DScene.cpp` `m_show_sinking_contours`, `sink_shader` | No contour line where a volume crosses the bed plane | later |
| Slice error red | `3DScene.cpp` `slice_error` colour | A volume with a slice error stays its filament colour instead of red | later |
