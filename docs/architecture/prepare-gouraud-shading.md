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

- Selected ModelPart volumes get the `render_with_outline` silhouette (`3DScene.cpp:568-693`,
  `gouraud.fs` `is_outline`): a child mesh expands the geometry by 3 px along the eye-space
  vertex normal (`gl_Position.xy += dir * (px * 2.0 / screen_size) * gl_Position.w`), using
  averaged vertex normals for the expansion while the face normals keep the lighting. It is
  drawn before the base volume without writing depth, so the base face overwrites the
  interior and the border keeps the backface colour of `getBackfaceColor` (white for this
  fill). The 2.5.5 selected top view keeps `(199,166,156)` at the face centre with white
  `(255,255,255)` silhouette pixels.
- A volume whose bounding box partly lies outside the build plate gets `print_volume` as in
  `GLCanvas3D.cpp:9719-9745` and `3DScene.cpp:1298-1311`: rectangle type 0 with the bed
  bounds inflated by `BuildVolume::SceneEpsilon = 1e-4`, circle type 1, and no darkening for
  custom shapes (`gouraud.fs:273-306`). `partly_inside` is the `BuildVolume::ObjectState::Colliding`
  state of the volume or of any non-modifier volume of its instance; fragments outside the
  volume mix RGB with 0 by 0.3333. On the 0..220 bed a cube spanning x 212..222 keeps
  `(192,93,62)` inside and darkens to `(128,62,41)` outside.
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
