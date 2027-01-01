# Realistic View and smooth edges (TODO 830)

Status: architecture and implementation proposal, no Ares behaviour changed by this document.

Scope: the 2.5.5 OrcaSlicer Graphics preferences, the Realistic View switch, Phong and Gouraud object
lighting, smooth normals, static/orbit shadows, SSAO, FXAA, and the preview toolpath effects those
settings turn on. Upstream is OrcaSlicer 2.5.5 (`OrcaSlicer/src/slic3r/GUI/...`,
`OrcaSlicer/src/libslic3r/...`, `OrcaSlicer/resources/shaders/140/...`). "Present Ares" is the web
viewport at `origin/w25/todo731-center-of-mass-web-1230`
(`4520d0583461fe3229f92a80fd1c455e5068420c`); Ares does not have a Preferences Graphics page for these
rows yet, only the G-code Preview group in `web/app/src/shell/PreferencesDialog.tsx:341-408`.

This is a viewport/rendering slice, not a slicing slice: positions, indices, normals and toolpath data
stay in the core/wasm API. The page owns the Three.js draws, the WebGL2 targets and the preferences
that change them.

## a. Options

`AppConfig::set_defaults` lines 298-355 set the defaults; the row labels, tooltips and source line
numbers are `Preferences.cpp:2004-2151`. The Realistic View umbrella has no Preferences checkbox: it
is only the 3D-view context menu row `View -> Realistic View` (`GLCanvas3D.cpp:11372-11378`), which
flips `opengl_realistic_mode` and saves the config.

| Option text | Key | Default | Canvas / output | When it takes effect |
| --- | --- | --- | --- | --- |
| **Realistic View** (context menu, not Preferences) | `opengl_realistic_mode` | `false` | Umbrella for Prepare and Assemble; Preview only when `Enable in Preview` is true; thumbnails never (`GLCanvas3D.cpp:8640-8647`) | Next scene redraw. It is not in `GUI_App.cpp:9231-9233`'s forced-redraw key list; the menu interaction and the normal dirty path redraw. |
| **Smooth normals** | `opengl_phong_smooth_normals` | `false` | Object meshes in Prepare/Preview/Assemble and object thumbnails (the `thumbnail` program uses the same model normals); not toolpaths or the bed | Next `Reload All` / model geometry reload. `GLModel.cpp:447-470` checks the key when the model is initialised; the tooltip says "Requires manual scene reload". |
| **Phong shading** | `opengl_realistic_phong` | `true` | Object shader in every canvas where Realistic View is effective (`GLCanvas3D.cpp:9778-9783`); preview toolpaths use libvgcode's shader, not this one; thumbnails use `thumbnail` | Next scene redraw. Read during `_render_objects`; not in `GUI_App.cpp`'s forced-redraw list. Off selects `gouraud`, which on 2.5.5 also carries the realistic light/shadow/translucency uniforms. |
| **Enable in Preview** | `opengl_realistic_preview` | `false` | Preview canvas only: gates `_is_realistic_view_enabled()` there, so shadows, SSAO, Phong, glossy toolpaths and the G-code exposure lift follow it; Prepare/Assemble unaffected | Next Preview scene redraw. Not in the forced-redraw list. |
| **SSAO ambient occlusion** | `opengl_phong_ssao` | `false` | Post-process pass in Prepare, Preview (with Preview opt-in) and Assemble, over the complete rendered scene colour; no thumbnails | Next scene redraw, and only while Realistic View is effective (`_is_ssao_enabled`, `GLCanvas3D.cpp:8649-8655`). |
| **Shadows** (Off / Static / Orbit) | `opengl_realistic_shadows` = `"off"`, `"static"`, `"orbit"` | `"off"`; migrated from old boolean `opengl_phong_basic_plate_shadows`: `true -> "orbit"`, otherwise `"off"` (`AppConfig.cpp:347-349`) | Prepare and Preview only (`_render_shadows` is not called on Assemble). Requires Realistic View effective (`_is_realistic_view_enabled` guard, `GLCanvas3D.cpp:9346-9351`). Static also supplies the fixed world top-light direction to the object shader and preview toolpaths | Next scene redraw; value is in `GUI_App.cpp:9231-9233`, so closing Preferences dirties the current canvas. Static reuses its 2048x2048 map until the caster/light signature changes; Orbit rebuilds every scene redraw. |
| **Glossy toolpaths** | `opengl_realistic_gloss` | `true` | Preview toolpaths only (`m_gcode_viewer.set_gloss` at `GLCanvas3D.cpp:10098`); does not control the `translucent_gloss` uniform in the object shaders, which is set from Realistic View at `GLCanvas3D.cpp:9800` | Next Preview redraw; key is in the forced-redraw list. Off leaves opaque toolpaths with the plain-view highlight and translucent filaments matte. |
| **MSAA Multiplier** (Disabled / 2x / 4x / 8x / 16x) | `opengl_antialiasing_samples` = `"0"`, `"2"`, `"4"`, `"8"`, `"16"` | `"4"` (`AppConfig.cpp:298-299`; out-of-range text also falls back to 4 in `OpenGLManager.cpp:531-537`) | Canvas default framebuffer for Prepare/Preview/Assemble (all default-framebuffer scene passes); outline depth texture also uses it when `GL_ARB_texture_multisample` and the shader has `msaa_samples` (`3DScene.cpp:605-621`); thumbnails use `GL_MAX_SAMPLES / 2` regardless (`GLCanvas3D.cpp:7293-7304`); no thumbnails | After application restart. Samples are requested as `WX_GL_SAMPLE_BUFFERS`/`WX_GL_SAMPLES` at canvas creation (`OpenGLManager.cpp:531-555`). |
| **FXAA post-processing** | `opengl_fxaa_enabled` | `false` | Final full-viewport pass of `_render_scene` on Prepare/Preview/Assemble, before scene-cache capture and before UI overlays; not thumbnails; runs after SSAO and preview translucent toolpaths | Takes effect immediately; key is in the forced-redraw list. |
| **FPS cap** | `opengl_fps_cap` | `"0"`; parsed and clamped to `0..240` (`AppConfig.cpp:304-316`, `GLCanvas3D.cpp:8657-8673`) | All main GL canvases via the shared `on_idle` frame throttle | Immediately; key is in the forced-redraw list. It delays an already dirty frame's start (frame-start pacing), never triggers drawing when idle. |
| **Reuse the 3D scene while idle** | `opengl_scene_cache` | `true` | Main GL canvases: caches the final `_render_scene` result as an RGBA8 viewport texture and replays it for overlay-only frames; not thumbnails | Immediately; key is in the forced-redraw list. Disabled means every dirty overlay frame re-runs `_render_scene`. |
| **Skip unchanged frames** | `opengl_skip_identical_frames` | `true` | Main GL canvases, only on a frame that reuses the scene cache: hashes the ImGui draw data and returns before replaying the cache, overlays and `SwapBuffers()` when unchanged | Immediately; key is in the forced-redraw list. Checkbox is disabled in the dialog while scene cache is off (`Preferences.cpp:2122`); the runtime test is only reached inside `if (reuse_scene)`. |
| **Show FPS overlay** | `opengl_show_fps_overlay` | `false` | Top-right ImGui overlay on the active canvas: `FPS:` presented swaps/s and `3D:` scene-redraw frames/s; starts a one-second overlay-only timer; suppressed while benchmarking | Immediately; key is in the forced-redraw list. |
| **Show render timings** | `opengl_show_render_timings` | `false` | Top-right ImGui table of per-section `CPU` and `GPU` milliseconds, for frames that redraw the scene only; adds profiler overhead; suppressed while benchmarking | Immediately; key is in the forced-redraw list. |
| **3D scene benchmark** (button, "Run ...") | none | n/a | Editor only. Closes the dialog, replaces the project with the OrcaSliced Combo, slices it, disables VSync, then measures Prepare camera orbit, Preview camera orbit and Preview layer-slider pass; reports GPU/OpenGL/viewport/MSAA/FXAA/cache/realistic/preset/toolpath text and frame-time statistics | Immediate button action in `Preferences.cpp:2143-2151`; source `SceneBenchmark.cpp:240-560`; warm-up and `PASS_FRAMES` per scene; leaves the benchmark project loaded. |
| **Default view type** (G-code Preview group) | `preview_default_view_type` | `"auto"` (`AppConfig.cpp:253-257`) | Preview view colour scheme | When preview data is loaded/opened (`GCodeViewer.cpp:1222,1749`). |
| **Dim lower layers** (G-code Preview) | `preview_dim_previous_layers` | `false` (`AppConfig.cpp:230-231`) | Preview toolpaths below the current layer | Immediately: checkbox callback updates the loaded viewer, marks canvas dirty and requests a frame (`Preferences.cpp:1102-1112`). |
| **Dimmed layer brightness** (G-code Preview) | `preview_dim_previous_layers_brightness` | `"40"` percent, clamped `0..99` (`AppConfig.cpp:234-243`) | Same preview canvas | Immediately: spinner callback sets brightness, dirties and requests a frame (`Preferences.cpp:2189-2198`). |
| **Translucent filaments** (G-code Preview) | `preview_translucent_filaments` | `true` (`AppConfig.cpp:245-247`) | Preview toolpaths | Immediately: checkbox callback updates the loaded viewer, dirties and requests a frame. |

Hidden/legacy AppConfig keys: `opengl_phong_basic_plate_shadows` (old boolean, only read to seed
`opengl_realistic_shadows` on first run) and `opengl_shading_model` (default `"gouraud"`,
`AppConfig.cpp:344-345`; no reader elsewhere in the 2.5.5 tree). They do not get rows.

## b. One frame, pass order and targets

The 3D scene is drawn into the window's default framebuffer (the "canvas"), not a persistent
full-scene FBO. Let `W x H` be `cnv_size`, the wx canvas pixel size with each edge forced to at least
10 (`GLCanvas3D.cpp:2611-2618`). The default framebuffer is requested as RGBA8 colour, 24-bit depth,
8-bit stencil, double-buffered, with MSAA sample count from `opengl_antialiasing_samples`
(`OpenGLManager.cpp:531-555`); actual samples are queried only for reports.

### `_render_scene` in Prepare (View3D)

The sequence is `GLCanvas3D.cpp:2846-3003`; the important ordering is that the shadow pass runs after
the bed/plate list and before object colour, and SSAO/FXAA run after all scene geometry and gizmos.

| # | Pass / target | Size and format | What it draws and state / uniforms |
| --- | --- | --- | --- |
| 0 | Clear + background, default fb | `W x H`, RGBA8+depth | `glClear(GL_COLOR_BUFFER_BIT \| GL_DEPTH_BUFFER_BIT)`; background gradient quad (P2T2, full-screen NDC `background.vs/.fs`), depth test disabled, `top_color`/`bottom_color` equal to theme background or outside-print error colour (`GLCanvas3D.cpp:8986-9044`). |
| 1 | Bed, plate list, optional CAD grid, default fb | default | Bed model and plate grid/outline/plate icons with their own programs; no realistic shading; bed hidden can suppress grid; painting gizmos can hide the bed but keep the plate list (`GLCanvas3D.cpp:2875-2895`). |
| 2 | `_render_shadows`, offscreen map **and** default fb | **shadow map**: `2048 x 2048`, `GL_DEPTH_COMPONENT24`, FBO draw/read buffer `GL_NONE`, nearest filtering, clamp-to-border with border depth `1.0`; **plate mask**: full canvas | If Realistic View effective and shadow mode not Off: render printable casters into depth-only FBO with colour mask off, depth test LESS, `glPolygonOffset(4,4)`, culling off (`GLCanvas3D.cpp:9517-9588`). Then draw the build-plate footprint quad at `z=0` with `printbed_shadow` blended over the plate (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA`, depth LEQUAL, depth writes off, polygon offset `(-1,-1)`, `shadow_intensity=0.35`, bounds `shadow_bounds`, 5x5 PCF) (`GLCanvas3D.cpp:9596-9699`). This happens **before** objects, so objects overwrite the plate shadow where they cover it. |
| 3 | Opaque objects + selection outlines, default fb | default | Object shader `phong` when `(m_studio_lighting \|\| (realistic_mode && realistic_phong))`, otherwise `gouraud` (`GLCanvas3D.cpp:9778-9783`). Uniforms per volume: `view_model_matrix`, `projection_matrix`, `view_normal_matrix`, `volume_world_matrix`, `uniform_color`, clipping `z_range`/`clipping_plane`/colour-clip planes, `print_volume`, `slope.*`, `extruder_printable_heights`, `is_outline`, `screen_size`, `z_far`, `z_near`, shadow `shadow_map` (texture unit 4), `shadow_light_vp`, `shadow_map_texel=1/2048`, `shadow_intensity=0.35` when a valid map exists else `0`, `use_static_light`/`static_light_dir`, `translucent_gloss = realistic_mode`, `lighting_model` (studio only), environment map when built. Selected volumes run `render_with_outline`: depth-only target (MSAA depth texture when available, see `3DScene.cpp:595-645`) then expanded silhouette draw sampling that depth (`phong.vs:54-62`, `phong.fs:120-202`). Opaque objects are culled back-face unless a gizmo disables culling. |
| 4 | Below-plate ghost, exclusion intersections, SLA slices, selection, transparent objects, wireframe overlay | default | `_render_below_plate_volumes` uses `gouraud` with `shadow_intensity=0`, alpha 0.5, depth writes off; exclusion previews; SLA slices; selection overlays; `_render_objects(Transparent, ...)` with blending; wireframe overlay (`GLCanvas3D.cpp:2900-2915`). Transparent object drawing in 2.5.5 uses premultiplied `GL_ONE, ONE_MINUS_SRC_ALPHA` when the volume has a transparent filament colour (`3DScene.cpp:1245-1250,1352-1355,1399-1402`, `gouraud.fs:307-311`, `phong.fs:381-384`), and normal blending otherwise. |
| 5 | Sequential clearance, selection centre, sidebar hints, current gizmo, rectangle-selection overlay | default | Gizmo and overlay draws; they are part of the scene and are therefore included in SSAO and FXAA (`GLCanvas3D.cpp:2954-2974`). |
| 6 | `_render_ssao_pass` (if enabled), default fb + two copied textures | **SSAO colour** `W x H`, `GL_RGBA`/`UNSIGNED_BYTE` (RGBA8), linear filtering, clamp-to-edge; **SSAO depth** `W x H`, `GL_DEPTH_COMPONENT24`, nearest filtering, clamp-to-edge | Copy current default-framebuffer colour into the colour texture and depth into the depth texture with `glCopyTexSubImage2D` (`GLCanvas3D.cpp:8876-8904`). Then depth test and blend disabled, full-screen quad with `ssao` (`ssao.vs/.fs`), textures on units 0/1, `inv_tex_size`, `z_far`, `inv_projection_matrix`, `up_view`; writes the entire colour buffer as `colour * AO` (`GLCanvas3D.cpp:8906-8938`). Details in "SSAO" below. |
| 7 | Preview translucent toolpaths (Preview only) | default | `_render_gcode_translucent` binds the shadow map on unit 4 and draws see-through toolpath segments after SSAO; they therefore do **not** receive SSAO (`GLCanvas3D.cpp:2981-2984`, `10104-10109`). |
| 8 | Centre-of-mass marker | default | After SSAO by design ("would shade it as the surface behind it"), before FXAA (`GLCanvas3D.cpp:2986-2987`). |
| 9 | `_render_fxaa_pass` (if enabled), default fb + copied texture | **FXAA colour** `W x H`, RGBA8, linear filtering, clamp-to-edge | `GLTexture::copy_from_framebuffer` copies the current default framebuffer into the FXAA texture (resolves MSAA with `glCopyTexSubImage2D`, falling back to a framebuffer blit if that fails, `GLTexture.cpp:756-846`). Depth test and blend disabled, colour clear, full-screen quad with `fxaa` (`fxaa.vs/.fs`), `uniform_texture=0`, `inv_tex_size=1/W,1/H`; output overwrites the scene colour (`GLCanvas3D.cpp:8837-8864`). |
| 10 | Design sketch overlay (CAD build only), then `_capture_scene_cache` | default -> **scene cache** `W x H` RGBA8, nearest filtering, clamp-to-edge | After FXAA. Cache captures the final scene framebuffer with `flat_texture` replay later if only overlays change (`GLCanvas3D.cpp:2994-3001`, `SceneCache.cpp:17-51`). |

After `_render_scene`, `GLCanvas3D::render` draws the Preview legend/overlay (`_render_gcode_overlay`),
then ImGui overlays/toolbars/tooltips/notifications/tooltips; if the scene was reused, the cached
quad is drawn with `flat_texture` before overlays (and skipped entirely if the skip-unchanged
signature matches). The FPS overlay/timings are ImGui overlays on top of the scene.

### Preview and Assemble paths

- **Preview** (`GLCanvas3D.cpp:2918-2935`): clipping plane is set on the G-code viewer before the
  shadow pass; opaque object shells, SLA slices, selection, bed, plate list, `_render_shadows`
  (toolpath casters when sliced, otherwise model volumes for SLA/unsliced), then
  `_render_gcode`. `_render_gcode` binds the shadow map on unit 4, sets tone
  `exposure = 1.1` only when Realistic View is effective in Preview and at least one of
  `Shadows != off` or `SSAO` is on, else `1.0`, saturation `1.15` always, top light direction =
  static world light when static shadows are on else eye-space default, and toolpath gloss
  `realistic && Glossy toolpaths` (`GLCanvas3D.cpp:10080-10099`). The G-code viewer's own program
  (`libvgcode`) draws opaque path segments; its shadow caster program draws extrusions/travels into
  the depth map; its gloss uniform is `0.6` or `0` (`ViewerImpl.cpp:1526-1531, 2265-2274`).
  Translucent toolpaths are the separate pass after SSAO (row 7).
- **Assemble** (`GLCanvas3D.cpp:2937-2952`): opaque objects, selection, plane, transparent objects,
  wireframe; no bed and **no `_render_shadows` call**, so Shadows has no effect there. Phong/static
  light still affect object shading when Realistic View is effective, and the common SSAO/FXAA passes
  still run.
- **Thumbnails** (`GLCanvas3D.cpp:3010-3095, 7285-7540`): own offscreen framebuffer (MSAA
  `GL_MAX_SAMPLES / 2` when supported, independent of the preference), `thumbnail` program
  (`thumbnail.vs/.fs`, same two-light constants as `gouraud`, `emission_factor=0.1`, below-bed
  discard, optional no-light), or `flat` for picking; no shadow map, SSAO, FXAA, scene cache, FPS
  overlay or benchmark input. Smooth normals affect the model vertices used by `thumbnail` after a
  reload.

### Preview realistic view switches (S4)

Source table for the Preview canvas; every row carries the 2.5.5 line where the behaviour is read,
and rows not found in the source are marked instead of guessed.

| Switch / behaviour | 2.5.5 Preview behaviour and source |
| --- | --- |
| `opengl_realistic_mode` | Umbrella switch, default `false` (`AppConfig.cpp:335-336`); `_is_realistic_view_enabled()` returns false when it is off (`GLCanvas3D.cpp:8640-8647`); View menu toggle `GLCanvas3D.cpp:11372-11378`. |
| `opengl_realistic_preview` | "Enable in Preview", default `false` (`Preferences.cpp:2025-2032`, `AppConfig.cpp:341-342`); Preview requires both this and `opengl_realistic_mode` (`GLCanvas3D.cpp:8646`). |
| `opengl_realistic_gloss` | "Glossy toolpaths", default `true` (`Preferences.cpp:2055-2061`, `AppConfig.cpp:250-251`); `set_gloss(realistic && realistic_gloss)` (`GLCanvas3D.cpp:10098`); viewer passes `gloss_strength = 0.6` or `0` (`ViewerImpl.cpp:2274`); fragment highlight (`ShadersES.hpp:438-455`). |
| `opengl_phong_ssao` | "SSAO ambient occlusion", default `false` (`Preferences.cpp:2034-2039`, `AppConfig.cpp:354-355`); effective only while `_is_realistic_view_enabled()` (`GLCanvas3D.cpp:8649-8655`); Preview SSAO runs after the scene and before translucent toolpaths (`GLCanvas3D.cpp:2976-2984`). |
| `opengl_realistic_shadows` | Off/Static/Orbit, default `off` with old `opengl_phong_basic_plate_shadows` migration (`Preferences.cpp:2047-2053`, `AppConfig.cpp:348-349`); parsed at `GLCanvas3D.cpp:8691-8695`; off returns from `_render_shadows` (`GLCanvas3D.cpp:9350-9352`); Preview calls `_render_shadows` after the bed/plates and before `_render_gcode` (`GLCanvas3D.cpp:2918-2934`). |
| Preview gating | `_is_realistic_view_enabled()` is the umbrella gate for Preview shadows, SSAO, tone, light and gloss (`GLCanvas3D.cpp:8640-8655, 10094-10098`). With `opengl_realistic_preview` off, Preview uses no realistic shadows, SSAO or gloss; `_render_gcode` binds no shadow map and uses exposure `1.0`, saturation `1.15`, default eye-space light (`GLCanvas3D.cpp:10082-10098`). |
| Exposure / saturation | `set_tone(lossy_passes ? 1.1 : 1.0, 1.15)` (`GLCanvas3D.cpp:10090-10096`): saturation is `1.15` in both modes; exposure `1.1` only when realistic view is effective and either shadows are not `off` or SSAO is on. Forwarded through `GCodeViewer::set_tone` (`GCodeViewer.cpp:2489-2492`) and `ViewerImpl::set_tone` (`ViewerImpl.cpp:1544-1547, 2265-2272`); fragment `c *= exposure; c = mix(vec3(dot(c, LUMA)), c, saturation)` (`ShadersES.hpp:432-433`). |
| Light direction | `set_light_top_dir(_static_light_dir_eye().value_or(-0.4574957, 0.4574957, 0.7624929))` (`GLCanvas3D.cpp:10097`); `_static_light_dir_eye()` is present only for effective realistic view with Static shadows (`GLCanvas3D.cpp:8683-8689`); viewer uniform `ViewerImpl.cpp:2273`; shadow bias uses it in `ShadersES.hpp:367`. |
| Toolpath casters | Preview with sliced G-code uses `toolpath_casters = m_canvas_type == CanvasPreview && m_gcode_viewer.has_data()` (`GLCanvas3D.cpp:9350-9353`); its AABB feeds the light frustum (`GLCanvas3D.cpp:9421`); `render_shadow_casters` (`GLCanvas3D.cpp:9550-9556`, `GCodeViewer.cpp:2466-2475`); "Only the extrusions and travels cast: the option markers are indicators, not material" (`ViewerImpl.cpp:1526-1533`); caster ribbon and Bayer translucent discard (`ShadersES.hpp:232-300`); Static cache key `GCodeViewer::shadow_casters_signature` (`GCodeViewer.cpp:2446-2464`). |
| Toolpath receivers | `_render_gcode` binds the depth map on unit 4, sets `shadow_light_vp`, intensity `0.35`, texel `1/2048` when valid, else identity and intensity `0` (`GLCanvas3D.cpp:10082-10088`); opaque `render_scene` (`GCodeViewer.cpp:2185-2199`); viewer uniforms `ViewerImpl.cpp:2265-2274`; 5x5 PCF with slope bias `mix(0.0004, 0.004, 1-NdotL)` (`ShadersES.hpp:345-376`); opaque output `clamp(c + gloss)` (`ShadersES.hpp:449-452`). |
| Translucent pass after AO | `_render_ssao_pass` runs at `GLCanvas3D.cpp:2976-2979`, then Preview `_render_gcode_translucent` at `2981-2984`; translucent pass binds the same shadow map (`GLCanvas3D.cpp:10104-10109`); viewer translucent render (`ViewerImpl.cpp:2568-2575`) and premultiplied output (`ShadersES.hpp:454-459`); `GCodeViewer::render_translucent_toolpaths` (`GCodeViewer.cpp:3232-3240`); centre-of-mass after AO (`GLCanvas3D.cpp:2986-2987`); FXAA last (`GLCanvas3D.cpp:2989-2991`). |
| Layer-slider drag rule | **Not found in source.** The Preview path calls `_render_shadows` and `_render_gcode` unconditionally (`GLCanvas3D.cpp:2918-2935`) and SSAO/translucent/FXAA unconditionally (`2976-2991`); `_render_gcode_overlay` only updates layers z-range and posts `EVT_GLCANVAS_UPDATE` when the slider is dirty (`GLCanvas3D.cpp:10134-10140`), with no realistic-effect switch-off found. |

### Shadows: Static versus Orbit

Both modes build the same orthographic light and the same map; only the light direction and cache
decision differ (`GLCanvas3D.cpp:9356-9516`):

- **Light direction.** Orbit uses eye-space `LIGHT_TOP_DIR = (-0.4574957, 0.4574957, 0.7624929)`
  converted to world by the camera view rotation (`view_rot.transpose() * light_dir_eye`); it turns
  with the camera. Static uses the fixed world direction
  `STATIC_LIGHT_DIR = normalize(-0.4, -0.6, 1.0)` (`GLCanvas3D.cpp:8680-8689`); the shader receives
  `static_light_dir` as that world direction transformed into eye space, and `use_static_light=true`.
  Off uses the eye-space default for shading and builds no map.
- **Frustum.** Casters' AABB corners plus the four/eight corners' projection onto `z=0` (clamped to
  the plate footprint) are enclosed in the light basis; light-space up is `+Y` if
  `abs(dir_to_light.z) > 0.99`, otherwise `+Z`; x=`up x z`, y=`z x x`; eye placed past the near
  extent; `margin = max(1, 0.05*range)`, xy half-extents padded by 2% with a 1-unit minimum;
  `near=margin*0.5`, `far=range+margin*1.5` (`GLCanvas3D.cpp:9403-9480`). `shadow_bounds` expands
  the plate reach by `3*2*max(halfx,halfy)/2048 / max(0.1, abs(dir.z))` to cover the 5x5 filter
  footprint.
- **Map pass.** `_render_shadows` first resets `m_shadow_map_valid=false` at the start of
  `_render_scene` (`GLCanvas3D.cpp:2851-2853`) so Assemble cannot sample a stale map. For Static it
  hashes `_shadow_casters_signature(toolpath_casters)` together with the 16 light-view-projection
  matrix values; when the hash equals `m_shadow_map_key` it sets valid and skips the FBO pass. The
  signature hashes the raycaster clipping plane, `volumes_z_range`, and every active printable
  non-modifier non-wipe volume's pointer, vertex count, index count, model bounding box and world
  matrix (`GLCanvas3D.cpp:8706-8731`). For preview toolpaths it is
  `GCodeViewer::shadow_casters_signature`: vertex count, visible range, layers-view range, paths
  bounding box, top-layer-only flag, extrusion-role visibility, travels/wipes visibility and the
  clipping plane (`GCodeViewer.cpp:2446-2464`). Orbit sets `cache_key=0`, so every `_render_shadows`
  call clears and redraws the map even if camera motion leaves the visible casters unchanged.
  Because `_render_scene` is skipped entirely on an overlay-only cached frame, neither mode does
  shadow work on those frames.
- **Who casts.** Prepare/Assemble-style object casters: active, printable, non-modifier,
  non-wipe-tower `GLVolume` models via `flat_clip` with the same clipping plane and z-range as the
  object draw (`GLCanvas3D.cpp:9550-9565`). Preview with sliced G-code: extrusions/travels only
  through the G-code viewer's caster program (`ViewerImpl.cpp:1526-1531`, "option markers are
  indicators, not material"); before slicing, preview temporarily has no FFF volume casters, so no
  map is built. Preview toolpath bounds use enabled layer max-Z (except belt view) so contact
  shadows stay tight while scrubbing.
- **Receiver.** Object shaders sample map unit 4 with 5x5 PCF (25 taps), slope-scaled bias
  `mix(0.0004, 0.004, 1-clamp(NdotL))`, NDC->[0,1] projection, intensity `0.35`; a missing map sets
  `shadow_intensity=0` and the branch returns 1 (`phong.fs:258-285`, `gouraud.fs:202-229`).
  `printbed_shadow.fs` uses the same 5x5 PCF at bias `0.0004` and blends black alpha
  `0.35 * occlusion`; its mask geometry is cached by build-volume type and bounds (rect or 64-segment
  circle, `GLCanvas3D.cpp:9603-9655`).
- **Preview toolpath receiver.** `_render_gcode` sets unit 4, `shadow_light_vp`, intensity `.35`,
  texel `1/2048`; `_bind_gcode_shadow_map` binds only when `m_shadow_map_valid` and map exists
  (`GLCanvas3D.cpp:10080-10109`). Translucent toolpath pass binds the same map.

### Shadow constants (S2)

The table records the 2.5.5 shadow map inputs before the Ares implementation; line numbers are the
2.5.5 source. Ares implements the Prepare path first; Preview toolpaths and Assemble stay deferred.

| Item | 2.5.5 value / behaviour | Source |
| --- | --- | --- |
| Map target | `2048 x 2048`, `GL_DEPTH_COMPONENT24`, FBO with `glDrawBuffer(GL_NONE)` and `glReadBuffer(GL_NONE)`; nearest min/mag filter; `GL_CLAMP_TO_BORDER` with border depth `1.0` | `GLCanvas3D.cpp:9487-9506, 9523-9532` |
| Map pass state | Depth-only `flat_clip` pass: viewport `2048 x 2048`, colour mask off, depth test `GL_LESS`, depth mask on, depth clear, `GL_POLYGON_OFFSET_FILL` with `(4, 4)`, cull disabled; state restored afterwards | `GLCanvas3D.cpp:9523-9565` |
| Static light | `STATIC_LIGHT_DIR = normalize(-0.4, -0.6, 1.0)` in world space; the object shader receives `static_light_dir = normalize(view_rot * STATIC_LIGHT_DIR)` (world to eye) and `use_static_light = true` | `GLCanvas3D.cpp:8681-8689, 9366-9370, 9820-9825` |
| Orbit light | Eye-space `LIGHT_TOP_DIR = normalize(-0.4574957, 0.4574957, 0.7624929)` converted to world by `normalize(view_rot.transpose() * light_dir_eye)`; the shader keeps the eye-space default and `use_static_light = false` | `GLCanvas3D.cpp:9366-9370, 9820-9825` |
| Light basis and frustum | `up = +Y` if `abs(dir.z) > 0.99` else `+Z`; `x = normalize(up x z)`, `y = normalize(z x x)`; enclose caster AABB corners and their `z = 0` shadow points clamped to the plate; `halfx/y = max(0.5 * extent, 1) * 1.02`; `margin = max(1, 0.05 * range)`, `near = 0.5 * margin`, `far = range + 1.5 * margin`; light eye is past the near extent by `margin` | `GLCanvas3D.cpp:9403-9480` |
| Plate bounds | `reach_margin = 3 * 2 * max(halfx, halfy) / 2048 / max(0.1, abs(dir.z))`; `shadow_bounds = (reach_min - margin, reach_max + margin)` | `GLCanvas3D.cpp:9484-9489` |
| Casters | Prepare/Assemble-style object casters are active, printable, non-modifier, non-wipe-tower volumes drawn with `flat_clip` and the same clipping plane and z range as the object pass; the printable flag is the core scene's `SceneInstance.printable` (the 3MF item `printable` attribute, toggled by the object list's Printable action), stored on the instance group as `group.userData.printable` in `buildInstances`/`updateInstances` and checked on the parent group; plate and bed are never casters; Preview with sliced G-code uses toolpath casters instead (deferred) | `GLCanvas3D.cpp:9421, 9350-9365, 9550-9565` |
| Object receivers | Opaque object and self shadows: object shaders sample the map on unit 4, 5x5 PCF (25 taps), slope bias `mix(0.0004, 0.004, clamp(1 - NdotL, 0, 1))`, NDC to `[0, 1]`, `proj.z > 1` unshadowed, `shadow_intensity = 0.35`; no valid map sets intensity `0` and returns `1` | `phong.fs:258-285`, `gouraud.fs:202-229`, `GLCanvas3D.cpp:9806-9815` |
| Plate receiver | `printbed_shadow.fs`: plate mask quad/64-segment circle at `z = 0`, 5x5 PCF at constant bias `0.0004`, black alpha `0.35 * occlusion`, depth test `LEQUAL`, depth write off, polygon offset `(-1, -1)`, blend `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`; mask cached by build-volume type and bounds | `printbed_shadow.fs:12-54`, `GLCanvas3D.cpp:9592-9695` |
| Redraw rule | `m_shadow_map_valid = false` at the start of `_render_scene`; Static hashes `_shadow_casters_signature` (clipping plane, z range, active printable caster pointer, vertex/index counts, model bounding box and world matrix) with the 16 `shadow_light_vp` values and reuses the map when the key matches; Orbit sets `cache_key = 0` and redraws on every `_render_shadows` call; Assemble never calls `_render_shadows`; overlay-only scene-cache frames do no scene draw | `GLCanvas3D.cpp:2851-2853, 8706-8731, 9508-9585, 2937-2952` |
| Off | `_render_shadows` returns before creating the texture/FBO when Realistic View is off or mode is `off`; object shaders get `shadow_intensity = 0`; no extra draw call and no shadow texture | `GLCanvas3D.cpp:8640-8654, 9350-9352, 9815-9819` |

### SSAO

Upstream is a single full-resolution post-process pass, not the unused `compute_ssao_factor` in
`phong.fs:204-216` (that function is never called and `enable_ssao` is only assigned, never read in
`phong.fs`; do not port that dead path).

- **Samples:** 12 fixed neighbour offsets in a 5x5 pattern: 4 axial unit, 4 diagonal unit, 4 axial
  two pixels (`ssao.fs:72-77`). Each evaluation reconstructs view-space positions from depth via
  `inv_projection_matrix`, needing 1 centre + 12 neighbour + 2 forward-difference normal fetches =
  15 depth texture samples per pixel (clamped at edges). No random rotation, no sample kernel loop
  count change.
- **Radius:** adaptive **pixel** radius `int(mix(2.0, 4.0, center_depth / z_far))` (2 px near,
  4 px far), multiplying the fixed offsets (`ssao.fs:68-69, 90`). It is not world-space AO and has
  no depth-range / halo rejection; edges are clamped in `view_pos`, yielding near-zero delta and no
  occlusion.
- **Occlusion test:** surface normal from forward differences in depth, occlusion contribution is
  only for neighbours that rise out of the tangent plane: `rise = dot(delta, normal)/dist` with
  `SLOPE_MIN=0.08` (~5 degrees) and `SLOPE_MAX=0.60` (~37 degrees), clamped normalized rise squared
  (`ssao.fs:79-108`). `ao_factor = 1 - (sum/12)*0.6`; upward-facing factor
  `clamp(dot(normal, up_view),0,1)` picks minimum floor `mix(0.45,0.70,up_factor)`, final factor
  clamped to `[ao_min,1]` (`ssao.fs:110-119`). Background pixels (depth >= 0.9999) pass through
  unchanged; outline-flagged pixels (`is_outline`) also pass through unchanged (the pass does not
  set that uniform in `_render_ssao_pass`, but it is in the shader).
- **Blur:** none. There is no blur pass, no bilateral filter, no downsample; the AO is applied at
  full viewport resolution directly over the copied colour and overwrites the colour buffer with
  `(colour * occlusion, 1.0)` (`GLCanvas3D.cpp:8908-8938`). Edge softness only comes from the 12
  offsets and the smoothstep/clamp math.
- **Ordering:** after all object/bed/gizmo draws, before preview translucent toolpaths, centre of
  mass and FXAA; FXAA therefore smooths the AO-darkened image. In Preview it affects opaque
  toolpaths and the plate, not the later translucent toolpaths.

### FXAA

Single full-screen pass using `fxaa.vs/.fs` (`GLCanvas3D.cpp:8837-8864`, `GLTexture.cpp:818-846`):

- Input is an RGBA8 copy of the default framebuffer at viewport size with linear filtering and
  clamp-to-edge; when the default framebuffer is multisampled, the copy either resolves through
  `glCopyTexSubImage2D` or falls back to a blit into `m_fxaa_framebuffer_id` (VirtualGL reported
  window framebuffer 0 but multisampled; `GLTexture.cpp:756-816`). Size changes recreate the
  texture; otherwise reused.
- Pass state: depth test and blend disabled, `glClear(GL_COLOR_BUFFER_BIT)` (depth is not cleared),
  identity `view_model_matrix`/`projection_matrix`, `uniform_texture=0`,
  `inv_tex_size=(1/W,1/H)`; quad is the same P2T2 `m_background` model. Image writes opaque
  `vec4(...,1.0)`.
- Algorithm: 5 initial RGB taps (NW, NE, SW, SE, M) for luma min/max and direction; direction
  scaled by `1/(min(|dx|,|dy|)+dirReduce)` with `dirReduce=max(lumaAverage*0.25*(1/8),1/128)`,
  clamped to `±8` texels; two taps at `1/3,2/3` along `dir` average to `rgbA`; two more at
  `-0.5,+0.5` combine with `rgbA` into `rgbB`; choose `rgbA` if `lumaB` is outside the initial
  min/max, else `rgbB` (`fxaa.fs:12-51`). 9 texture taps total. Runs at the end of scene passes,
  before overlays and scene-cache capture; does not affect thumbnails.

## c. `phong.fs` line by line against present Ares material

Present Ares uses `gouraudMaterial` (`web/app/src/viewport/gouraud.ts:7-87, 151-174`), a `ShaderMaterial`
with the 2.5.5-era pre-realistic `gouraud.vs/.fs` constants: per-vertex two-light Gouraud, no Phong
fragment lighting, no shadow map, no static light, no window reflection, no translucent-filament
material, no SSAO, and Three's ordinary alpha blending. Its geometry is built non-indexed with
`geometry.computeVertexNormals()` on non-indexed triangles (`web/app/src/viewport/models.ts:143-162`),
which produces per-face flat normals. `gouraud.vs/.fs` in 2.5.5 now also carries the realistic
static-light, shadow and translucent-filament terms (`OrcaSlicer/resources/shaders/140/gouraud.vs:43-46,68-82`;
`gouraud.fs:202-311`), so the present Ares Gouraud is stale relative to 2.5.5 even when Phong is off.

`phong.vs` (`phong.vs:1-66`) passes `eye_normal = normalize(view_normal_matrix * v_normal)`,
`eye_position` in eye space, `world_pos = volume_world_matrix * v_position`, slope
`world_normal_z`, clipping-plane dot products and the 3 px outline expansion along normal.xy; the
present Ares Gouraud vertex shader computes lighting per vertex instead and its outline expansion
is in a separate program (`web/app/src/viewport/gouraudOutline.ts:8-41`).

`phong.fs` (`OrcaSlicer/resources/shaders/140/phong.fs:1-387`):

| `phong.fs` lines | What it does / constants | Present Ares (`gouraud.ts` / `gouraudOutline.ts`) |
| --- | --- | --- |
| 1-4 | `#version 140`, optional `GL_ARB_texture_multisample` extension; comment about multisampled depth texture for outline | WebGL2 has no multisample textures or `sampler2DMS`; Ares outline uses the `sampler2D` fallback with `n=1` (`gouraudOutline.ts:4-6,63-65`). |
| 6-12 | Zero/colour constants, `EPSILON=0.0001`, `INTENSITY_CORRECTION=0.6`, `PHONG_BRIGHTNESS=1.0` | `gouraud.ts:8-14` has same `0.6` correction and ambient; no per-fragment brightness constant. |
| 14-18 | Top light: normalized dir `(-0.4574957,0.4574957,0.7624929)`, diffuse `0.85*0.6=0.51`, specular `0.35*0.6=0.21`, shininess `32.0` | `gouraud.ts:8-11,24-27`: diffuse `0.8*0.6=0.48`, specular `0.125*0.6=0.075`, shininess `20.0`; vertex spec uses `reflect` with eye position, not Blinn half-vector. |
| 20-24 | Front light: normalized dir `(0.6985074,0.1397015,0.6985074)`, diffuse `.35*.6=.21`, specular `.12*.6=.072`, shininess `16` | `gouraud.ts:12-13,28-29`: diffuse `.3*.6=.18`, no front specular at all. |
| 26-27 | `INTENSITY_AMBIENT=0.25`, `WINDOW_REFLECTION_INTENSITY=0.30` (constant is defined; actual reflection expression at 252 uses `0.15+0.15*fresnel` clamped to `0.25`) | Ambient is `.3`; no window reflection. |
| 29-48 | `PrintVolumeDetection` (rectangle/circle xy and z data) and `SlopeDetection` structs | Present Ares has equivalent print-volume and slope support in `gouraud.ts:43-48,59-85` (and `models.ts:100-133`), plus per-extruder printable heights. |
| 50-60 | Uniforms: colour, colour-clip planes, slope, `is_outline`, `translucent_filament`, `translucent_gloss`, depth sampler / `msaa_samples`, `screen_size` | Main Ares material has colour/slope/print volume, no colour-clip plane logic, no translucent filament/gloss, no outline path in same program (separate `gouraudOutline.ts`). |
| 62-75 | Environment map (if `ENABLE_ENVIRONMENT_MAP`), print volume | No environment map in present Ares. |
| 77-95 | `z_far`, `z_near`, `enable_ssao` (dead uniform), `lighting_model`/`world_up_eye` (Design studio), shadow map uniforms, `use_static_light`/`static_light_dir`, `top_light_dir()` chooses static or eye default | None of shadow/static/studio/SSAO exists; `gouraud.ts` always uses constant top light. |
| 97-103 | Varyings: clipping dots, colour clip dot, `world_pos`, `world_normal_z`, `eye_normal`, `eye_position` | Ares Gouraud passes `vWorldPos`, `vWorldNormalZ`, `vIntensity`; no fragment normal or eye-position varyings. |
| 105-113 | `translucent_filament_color`: `a = 1 - (1-alpha)^(2*0.9/0.4/max(cos_view,0.25))`, returns premultiplied `(diffuse*a + highlight, a)` | Absent. Present Ares writes coloured fragments with normal alpha blending (`models.ts:167-173`); 2.5.5 object pass uses `GL_ONE, ONE_MINUS_SRC_ALPHA` for translucent filaments (`3DScene.cpp:1245-1250,1352-1355,1399-1402`). |
| 115-118 | `getBackfaceColor`: luminance `0.2126/0.7152/0.0722`; above `.75` -> dark blue-grey, else white for silhouette backfaces | Ported in outline shader (`gouraudOutline.ts:122-124`); same formula. |
| 120-202 | Silhouette detection: tolerance from `z_far/z_near`, 4 depth taps per direction (`x0..x3`, `r0/r1` second-difference), max of horizontal/vertical, `INFLATE=1` makes thicker, per-sample average using multisample depth or single sample | Ares uses the file's single-sample `sampler2D` branch (`n=1`) with a float depth target (`outlinePass.ts:27-34`) and its fixed `0.5..20000` frustum; `prepare-gouraud-shading.md` records the view-space `0.04` tolerance and float32 depth-quantization floor for that fixed frustum. This is the intended W25 port, not a parity mismatch to repair here. |
| 204-216 | `compute_ssao_factor` using `dFdx/dFdy` normals/depth — **never called**; `enable_ssao` never read | Not present; do not port. SSAO is the post-process `ssao.fs`. |
| 218-222 | `soft_circle(p,center,radius,blur)` = `1-smoothstep(radius-blur,radius,dist)` | Absent; needed only by window reflection. |
| 224-256 | `compute_window_reflection`: reflect top light off normal, project `reflect.xy/(1+max(reflect.z,0.3))*2.2`; blur `0.12 + fwidth(uv).x*1.5`; one circular porthole radius `.5`; Fresnel `pow(1-dot(n,v),1.2)`; facing `smoothstep(-0.4,0.6,reflect.z)`; intensity `window_light*(0.15+0.15*fresnel)*facing`, clamped to `[0,0.25]` | Completely absent; the largest visible Phong difference besides shadows. |
| 258-285 | `shadow_shade()`: 5x5 PCF on `shadow_map` at `world_pos * shadow_light_vp`; slope bias `mix(0.0004,0.004)`; returns `1 - intensity * occluded/25`; `intensity <=0` returns 1; `proj.z>1` returns 1 | Absent. |
| 287-306 | `studio_shade`: Design-tab only (`lighting_model==1`): world-hemisphere ambient, key/fill diffuse, 48/24 shininess specular, rim darkening + sheen | Absent; original only uses it when `m_studio_lighting` is set by CAD `DesignCanvas.cpp:91`, not in Prepare/Preview/Assemble. Out of scope for this slice. |
| 308-319 | Main clipping discard, colour clip plane selection, colour alpha | Ares uses Three clipping planes/colour; no colour-clip-plane branch in `gouraud.ts`; apply parity when touching material only if required by the existing gizmo path. |
| 321-332 | Slope highlight: `abs(world_pos.z)<0.1` -> LightBlue alpha `.8`; below `slope.normal_z-EPSILON` -> half mix with LightRed alpha `.8` | Present Ares matches the colour and deliberately writes alpha `1.0`: the original's opaque pass ignores the `0.8`, and the premultiplied WebGL canvas would darken the colour if `0.8` were written (`docs/architecture/prepare-gouraud-shading.md`, last paragraph of "Silhouette, outside-bed darkening and overhang highlight"). |
| 334-345 | Print-volume outside darkening `mix(color,0,0.3333)` for rect/circle | Present `gouraud.ts:68-79` matches; extruder height darkening lives in `gouraud.fs` (`282-290`), not here. |
| 347-365 | Fragment lighting: normalize eye normal/view dir; top diffuse `0.25 + NdotL*.51`; Blinn half-vector top spec `.21 * pow(NdotH,32)`; front diffuse `NdotL*.21`; front half-vector spec `.072 * pow(NdotH,16)`; window reflection; SSAO applied in post; `shade=shadow_shade()`; `lit = specular + window_reflection + color.rgb*diffuse` (×`PHONG_BRIGHTNESS`) | Present is vertex Gouraud: top diffuse `.3 + NdotL*.48`; one top spec using `reflect` shininess 20; front diffuse `.18`; no front spec, no window reflection, no shadow, no normal/view per fragment. |
| 367-376 | Outline branch: apply shade to lit colour, silhouette response `s`, discard if `s<0.01`, mix with backface colour, optional premultiply translucent | Present outline separate pass lacks shade/translucency and uses the W25 single-sample tolerance; no outline-tolerance repair is needed for this slice (see `prepare-gouraud-shading.md`). |
| 377-380 | Environment-map branch if compiled | Absent. |
| 381-384 | Translucent-filament branch: diffuse `color*diffuse*shade`, optional highlight `(specular+window_reflection)*shade` only when `translucent_gloss`, opacity factor `abs(dot(normal,view_dir))` | Absent; `translucent_gloss` is set from Realistic View (`GLCanvas3D.cpp:9800`), not from `Glossy toolpaths`. |
| 386 | Opaque output `clamp(lit*shade, 0,1)` with `color.a` | Present `gouraud.ts:86` writes `spec + color*diffuse` without clamp; same for opaque default lighting but no shade. |

`gouraud.fs` 2.5.5 additions that must not be missed when Phong is off: `gouraud.vs:43-46,68-82`
uses `top_light_dir()` and outputs `eye_normal`; `gouraud.fs:72-83` declares shadow uniforms and
`top_light_dir`, 202-229 implements the same `shadow_shade()`, 291-311 applies shade and
translucent-filament colour/gloss. The present Ares `gouraud.ts` has none of these.

### Camera distance and eye-space position

`phong.fs` computes `view_dir = normalize(-eye_position)` and both half vectors from it, so the
result depends on the eye-to-point vector, not only the view direction: a distant camera makes
`view_dir` nearly constant over the object, while a nearer camera changes the highlight with the
pixel's position. The original keeps `m_distance = DefaultDistance = 1000.0` (`Camera.hpp:68`,
`Camera.cpp:31`). `zoom_to_box` changes only `m_zoom` and `target = box.center()` (`Camera.cpp:363-372`);
wheel/keyboard zoom changes `m_zoom` (`Camera.hpp:105`, `Camera.cpp:108-116`); `select_view` places
the eye at `target +/- m_distance * direction` (`Camera.cpp:126-154`). Perspective and orthographic
projection share that same view matrix: in orthographic mode the projection ignores the distance,
but the camera position is still 1000 mm from the target, so the shader's `eye_position` is the
point in a view space whose origin is 1000 mm from the target. The only distance change is the
near-plane pushback in `calc_tight_frustrum_zs_around` when `near_z < FrustrumMinNearZ = 100`
(`Camera.cpp:543-545`); a normal 256 mm bed at `m_distance = 1000` keeps the eye at 1000 mm.

Ares today has one `THREE.PerspectiveCamera(35, aspect, 0.5, 20000)` (`Viewport.ts:73`) used for
both the plate view and the axis views; `use_perspective_camera` is stored but no
`OrthographicCamera` is constructed yet. `zoomToBox` places the camera at
`center + forward * -1000` and sets `camera.zoom = 1000 / fittedDistance` (`camera.ts:67-69`);
wheel zoom changes `camera.zoom` and rotation/pan preserve the camera-to-target distance, so Ares'
eye is 1000 mm from the box center in both its perspective plate view and its perspective axis
views. `phong.vs` passes `eye_position = (modelViewMatrix * vec4(position, 1.0)).xyz` and the
fragment uses that varying for `view_dir`, the half vectors, Fresnel and the translucent
`cos_view`. Thus Ares' shader gets the original's eye-space position (distance 1000 mm, target at
the box center) for both projections in the original's normal range; the difference between Ares'
perspective zoom and the original's orthographic projection affects screen projection, not this
eye-space lighting input, and the near-plane pushback below 100 mm is the only distance edge case.

## d. Three.js, WebGL2 limits, and what stays as today

### How each part would be built

- **Phong / Gouraud materials:** custom `THREE.ShaderMaterial` in `web/app/src/viewport/`, not
  `MeshPhongMaterial`/`MeshStandardMaterial`. The original lighting is a bespoke two-light model with
  Blinn specular, circular window reflection, slope/print-volume/clipping branches and a custom
  shadow lookup; Three's built-in materials cannot reproduce it and would add PBR tone mapping. Extend
  the existing `ModelMaterials` cache (`models.ts:32-140`) with a Phong material and update the
  Gouraud shader with 2.5.5's static-light/shadow/translucency terms; share the uniform binding in
  `onBeforeRender`. Use the existing Three built-ins (`modelMatrix`, `modelViewMatrix`,
  `projectionMatrix`, `normalMatrix`) plus custom `staticLightDir`, `useStaticLight`, `shadowMap`
  (depth texture), `shadowLightVP`, `shadowTexel`, `shadowIntensity`, `translucentGloss`; clipping
  stays Three `clippingPlanes`. The shader selection and uniform values follow
  `GLCanvas3D.cpp:9778-9822`; `translucent_gloss` comes from the Realistic View umbrella, not the
  Glossy toolpaths flag.
- **Smooth normals:** at geometry construction in `models.ts:143-162`, stop relying on
  `toNonIndexed().computeVertexNormals()` for the smooth path. Keep the indexed model data long
  enough to compute corner normals with the 5-degree `its_smooth_corner_normals` algorithm
  (`TriangleMesh.cpp:1634-...`; groups incident faces within 0.25° merge and 5° threshold, area-weighted
  normals, degenerate faces ignored, returns 3 normals per face); upload those normals onto the
  non-indexed position buffer. This is load-time work, not per-frame; changing the option requires
  rebuilding model geometry (the original asks for manual Reload All). Store the setting in
  `PreferencesConfig`, not core scene data.
- **Shadow map:** own `THREE.WebGLRenderTarget(2048, 2048)` with a `THREE.DepthTexture`
  (`DepthFormat`, `UnsignedIntType`, nearest min/mag, clamp border semantics handled in shader by
  returning 1 outside `[0,1]` because WebGL2 depth textures cannot use `CLAMP_TO_BORDER`; original
  GL border colour 1.0). Render casters with a depth-only `ShaderMaterial` (or a material override
  writing no colour), reproducing the light basis/frustum math in TypeScript. Cache the target for
  Static with a signature computed from the same inputs as `_shadow_casters_signature` (active
  printable volumes' geometry version, bbox, world matrix, clipping plane, z-range; for Preview
  toolpaths the visible/layer range, role/option visibility, paths bbox, clipping plane); for Orbit
  rebuild on every scene draw. The plate shadow is a separate world-z=0 mesh with the
  `printbed_shadow` `ShaderMaterial`, `transparent`/premultiplied alpha blending, depth test
  `LessEqualDepth`, depthWrite false, polygon offset `(-1,-1)`; draw it after the bed before objects.
  Do not use Three's `DirectionalLight.shadow`: it has fixed 3x3/PCF conventions, does not accept
  toolpath casters and does not fit the static/caster hash or exact 5x5 shader.
- **Preview toolpaths:** the toolpath material and shadow caster must be added to the shared
  `toolpathMaterial` / `segments` shader in `web/app/src/viewport` (or kept as separate
  `ShaderMaterial` programs compiled once in `sharedGl`), not a new renderer. Inputs are the
  existing `Toolpaths` textures; uniforms mirror `ViewerImpl.cpp:2265-2274`: shadow map/light VP/
  intensity/texel, exposure, saturation, light top direction, `gloss_strength = 0.6` when
  `realistic && Glossy toolpaths` else 0. Toolpath shadow caster is a depth-only variant of the
  segment vertex shader (extrusions/travels only). Preview order changes only to keep translucent
  toolpaths after SSAO and centre-of-mass after SSAO.
- **SSAO:** own `THREE.WebGLRenderTarget` with `RGBAFormat`/`UnsignedByteType` colour texture and a
  `DepthTexture` (`DepthFormat`, `UnsignedIntType`), plus a full-screen `ShaderMaterial` quad
  reproducing `ssao.fs` (reconstruct view positions with `invProjectionMatrix`, forward-difference
  normals, 12 offsets, adaptive 2..4 px radius, slope test, floor mix, no blur). The target must be
  single-sample or use an extension; see limits below. Render the scene (and outline pass, which
  must be before SSAO to match the original) into that target, then draw SSAO to the default
  framebuffer; preview translucent toolpaths, centre of mass and FXAA follow on the default.
  `OutlinePass` currently writes to the screen and uses its own depth target; it moves into the scene
  target ordering when SSAO is on.
- **FXAA:** full-screen `ShaderMaterial` with `fxaa.fs` and one RGBA8 texture at viewport size. Two
  build choices in Three: (a) copy the current default framebuffer with
  `renderer.copyFramebufferToTexture` into an initialised `WebGLRenderTarget` texture and draw a
  full-screen quad to the screen (the copy resolves default MSAA; verified in Chromium WebGL2);
  or (b) render the scene into a `WebGLRenderTarget({ samples: 4, depthBuffer: true })` and draw
  FXAA from its resolved colour texture. (a) leaves the existing direct-to-screen path untouched
  when FXAA is off; (b) is needed if MSAA must be preserved while a depth-dependent SSAO target is
  also used. Use a plain orthographic full-screen pass with depth/blend off and linear filtering;
  keep `preserveDrawingBuffer: true`.
- **Settings and menu:** add the Graphics keys/types/defaults to `PreferencesConfig`
  (`web/app/src/state/preferences.ts`) and `cleanSpeedDial`-style validation, add rows and groups to
  the existing Preferences dialog before its G-code Preview group, and add the `Realistic View`
  toggle to the existing 3D view context menu. Existing preview rows already map
  `preview_default_view_type`, `preview_dim_previous_layers`,
  `preview_dim_previous_layers_brightness`, `preview_translucent_filaments`.

### What WebGL2 cannot do, and what changes in the implementation

- **No multisample textures / `sampler2DMS` / `GL_ARB_texture_multisample`.** WebGL2 has
  multisampled renderbuffers and `blitFramebuffer` colour resolve, but not a multisample texture or
  the desktop shader extension. The original's optional MSAA depth-texture outline path
  (`phong.fs:1-4,64-69,134-147`; `3DScene.cpp:595-645`) cannot be ported; keep the existing Ares
  single-sample `sampler2D` outline pass. Do not port `msaa_samples`/`texelFetch(sampler2DMS)`.
- **No depth copy from the default framebuffer into a depth texture.** In Chromium WebGL2
  `copyTexSubImage2D` to a `DEPTH_COMPONENT24` texture from the default framebuffer returns
  `INVALID_OPERATION` (`0x0502`), even though the colour copy works; the probe is in the 830
  evidence. Therefore SSAO cannot copy the depth of the default MSAA framebuffer the way
  `GLCanvas3D.cpp:8901-8904` does. It needs an offscreen colour+depth target, a separate depth
  prepass, or `WEBGL_multisampled_render_to_texture` (present only on some drivers; this host's
  Chromium reports it absent). Proposed order is to implement SSAO first with the single-sample
  offscreen target (and FXAA for edge smoothing), then decide whether an extra depth-only pass is
  worth preserving MSAA; the benchmark below measures the single-sample path and notes the
  difference.
- **No `glPolygonMode(GL_LINE)` (or desktop `glDrawBuffer` edge cases).** Wireframe already uses
  explicit line geometry in Ares; the shadow FBO uses a Three depth-texture target rather than
  GL_NONE draw buffers, with `colorWrite:false` on casters. `CLAMP_TO_BORDER` is not available for
  WebGL2 depth textures: emulate the original border `1.0` by rejecting out-of-range shadow UVs in
  the shader.
- **GLSL 140 to WebGL2:** use GLSL ES 3.00/`THREE.GLSL3` where needed (`texelFetch`, `fwidth` is
  core in WebGL2); no `#extension GL_ARB_texture_multisample`; `layout`/precision declarations added.
  WebGL2 supports the depth texture format `DEPTH_COMPONENT24` with nearest filtering only; no
  linear depth compare. The original's `is_outline` branch uses `GL_ARB_texture_multisample`; Ares
  keeps the non-multisample branch.
- **Fixed MSAA at context creation.** `opengl_antialiasing_samples` is not changeable on an existing
  WebGL context; changing it needs a context/canvas rebuild (restart semantics). `sharedGl` currently
  picks `antialias: pixelRatio < 2` (`sharedGl.ts:31-34`), so Ares' existing default differs from
  the original's explicit 4 samples on high-DPR screens; do not silently claim MSAA parity without
  configurable context creation or a multisample render target.
- **No Three built-in post-processing dependency required.** EffectComposer/Pass classes are not
  needed for one FXAA/SSAO quad each; custom `ShaderMaterial` + `WebGLRenderTarget` keeps the
  existing single-context, one-program-per-material pattern and avoids changing the toolpath/render
  boundary.

### What stays as today

- Core/wasm data and API stay unchanged for this slice: positions/indices/normals, `Scene` matrices,
  toolpath textures, colours and the `Viewport`-owned Three scene. No slicing/G-code change and no
  node environment change.
- `sharedGl` (`sharedGl.ts:29-43`) remains the application's one WebGL context with
  `preserveDrawingBuffer:true`; materials still cache in `ModelMaterials` and `ViewportToolpaths`.
- **Ares draws only on change.** `Viewport.render()` (`Viewport.ts:979-989`) sets a dirty flag and
  coalesces to one MessageChannel task; `#draw()` (`Viewport.ts:1014-1065`) calls
  `renderer.render(scene, camera)` and the outline pass only when requested. There is no continuous
  `requestAnimationFrame` loop and no idle render. This already covers "Reuse the 3D scene while
  idle" (there is no idle frame to redraw) and "Skip unchanged frames" (there is no idle overlay
  frame to skip); it also means "FPS cap" only matters while input events continuously dirty the
  viewport (orbit/pan drag, layer slider drag), not at rest. CSS/DOM overlays and object labels are
  outside WebGL and do not trigger scene redraws. Keep this model; do not add an idle loop just to
  make those options non-no-ops. The original's scene cache only exists because wxWidgets/ImGui
  redraws on idle for hover overlays; Ares' DOM overlays and task coalescing do not have that cost.
- Existing outline implementation stays the single-sample `OutlinePass`; its tolerance is the W25
  single-sample float-depth fixed-frustum port described in `prepare-gouraud-shading.md`, not a
  mismatch to repair in these slices.
- Thumbnails stay on their existing `thumbnail` shader and plate-picture path; realistic view,
  shadows, SSAO and FXAA are not applied to them.

## e. Proposal: small steps, each useful alone, with measured numbers

### Benchmark method and numbers

The numbers below were measured with a temporary Three.js r186 WebGL2 harness (same renderer/shader
structure as the proposed passes) in Playwright's bundled Chromium with SwiftShader, `1280 x 720`, one
non-indexed height-field mesh of exactly 1,000,000 triangles (3,000,000 vertices), a 2048x2048
shadow map, 5x5 PCF, 12-sample SSAO quad, and 9-tap FXAA copy/pass. Five timed frames after two
warm-ups, median reported; `gl.finish()` plus a 1-pixel `readPixels` synchronises each frame. This
host has no hardware GPU, so SwiftShader CPU rasterisation exaggerates vertex/geometry cost; use the
ratios and shape of the costs, not the absolute milliseconds as hardware predictions. The harness
and JSON are evidence, not a committed benchmark. `MSAA 4` is the WebGL context default sample count
(queried `GL_SAMPLES == 4`); `MSAA 0` is the single-sample context used for the post-process row.
The "Phong+Shadows cached" row builds the depth map once before timing and samples it per frame;
"orbit" rebuilds map every frame. `Phong+SSAO` renders the scene into a single-sample offscreen
colour+depth target (the WebGL2 limitation above), so its MSAA-on row is really the single-sample
path and is shown for completeness.

| Configuration | MSAA 0 median (ms) | MSAA 4 median (ms) | Δ vs matching baseline |
| --- | ---: | ---: | --- |
| Gouraud (Ares today's material) | 54.7 | 230.6 | baseline |
| Gouraud + FXAA | 65.0 | 221.8 (run noise; copy + pass) | +10.3 ms (MSAA 0, +19%) |
| Phong shading, no shadows/SSAO | 64.2 | 203.2 (moves specular from vertices to fragments) | +9.5 ms (MSAA 0, +17%) |
| Phong + Shadows Static (map cached) | 82.2 | 254.1 | +18.0 ms over Phong (MSAA 0); +50.9 ms (MSAA 4) |
| Phong + Shadows Orbit (map rebuilt) | 152.5 | 317.4 | +70.3 ms over cached Static (MSAA 0); +63.3 ms (MSAA 4) |
| Phong + SSAO (single-sample offscreen target) | 86.0 | 88.9 (target has no MSAA) | +21.8 ms over Phong (MSAA 0) |
| Phong + FXAA | 76.8 | 253.1 (run noise) | +12.6 ms over Phong (MSAA 0) |
| Phong + Static Shadows cached + SSAO + FXAA | 117.5 | 118.6 (single-sample target) | +53.3 ms over Phong (MSAA 0); +63.3 ms over Phong (MSAA 4 baseline) |
| Smooth normals (Gouraud/Phong) | 61.1 / 63.0 | not measured | same draw cost; difference from flat 54.7/64.2 is within the 54-64 ms run spread; computation is load-time |

Raw medians by file: `bench-noaa.json` (MSAA 0), `bench-aa.json` (MSAA 4, including the single-sample
SSAO path caveat), `bench-smooth.json`. The numbers show: MSAA dominates the software cost (4.2x
baseline); FXAA is a small full-screen cost; Phong lighting's fragment cost is small next to vertex
work here (on MSAA 4 it even moves specular from 3M vertices to screen pixels and came out lower
than Gouraud, so the MSAA 4 absolute rows varied 10-30% run-to-run; use the MSAA 0 column for
incremental option costs); a cached static shadow costs mainly the 25-tap PCF sample; an orbit/rebuild frame adds
about one full 2048x2048 depth pass of the 1M triangles (~63-70 ms); SSAO adds ~22 ms full-screen
(15 depth fetches/pixel) but avoids MSAA cost only because of the single-sample target. A hardware
GPU will move the relative weights toward fragment passes (SSAO/FXAA/PCF) and away from vertex
rasterisation, so repeat the harness on the four Tier 1 targets before declaring a default.

### Proposed implementation order

Each step is a separate commit/slice with the `docs -> RED test -> GREEN fix` gate; no step mixes
its tests and production edits. "Useful alone" means a user can turn that option on and see the
named improvement without waiting for a later step.

1. **FXAA post-processing + Graphics preference plumbing (implemented).** `opengl_fxaa_enabled`
   (default `false`) is in `PreferencesConfig` with validation; the exact 2.5.5 row **FXAA
   post-processing** is under **Anti-aliasing** in the Graphics dialog. The FXAA pass copies the
   finished canvas (the window framebuffer, resolving its MSAA) into an RGBA8 texture and draws the
   9-tap `fxaa.fs` pass over it; FXAA alone allocates no offscreen scene target and keeps the
   canvas' MSAA. All three canvases get it; thumbnails and plate pictures do not. Measured in the S3
   section below; full-screen cost only, triangle count independent. Test: diagonal-edge fixture,
   edge blend pixels and unchanged flat-face colour; both options off leaves draw calls and picture
   unchanged.
2. **Smooth normals.** Implement the 5-degree `its_smooth_corner_normals` corner-normal computation
   for the loaded model geometry (or in the geometry builder that owns positions/indices), add
   `opengl_phong_smooth_normals` (default `false`) and the **Smooth normals** row in the **General**
   Graphics group, and rebuild geometry on Reload All/model reload as the tooltip requires. Useful
   alone for both Gouraud and later Phong, and affects thumbnails after reload. Measured: no
   shader/draw cost (61.1 vs 54.7 ms MSAA-0 medians for smooth vs flat is within 54-64 ms run spread;
   normal work is load-time only). Test: geometry corner normals match `TriangleMesh.cpp:1634` on a
   hard-edge + curved fixture, reload required, default flat unchanged.
3. **Realistic View umbrella + Phong material (no shadows/SSAO yet).** Add
   `opengl_realistic_mode` (default `false`), `opengl_realistic_phong` (default `true`) and
   `opengl_realistic_preview` (default `false`) to the stored preferences/config, the context-menu
   **Realistic View** toggle and the **Realistic View** group rows (**Phong shading**, **Enable in
   Preview**), and build the Phong fragment material per table c: two lights with Blinn specular,
   ambient/specular constants, circular window reflection, colour clamp; update the Gouraud path with
   2.5.5's shared static/translucency terms as needed so Phong-off remains pixel-compatible with
   2.5.5; port the premultiplied translucent-filament material and `translucent_gloss =
   realistic_mode`; keep static light off (use eye-space default light) until Static shadows exists.
   Useful alone: Phong highlights, porthole reflection, translucent object material on all canvases
   with the preview opt-in. Measured: +9.5 ms MSAA-0 over Gouraud (54.7 -> 64.2); MSAA-4 is dominated
   by vertex/raster noise. Test: fixed-camera shader image comparison against `phong.fs` reference on
   a sphere/plane/translucent fixture; `Phong shading` off shows the updated Gouraud; thumbnails
   unchanged.
4. **Shadows, Static first then Orbit.** Add `opengl_realistic_shadows` (default `off`, values
   `off|static|orbit`) and the **Shadows** row in the **Realistic View** group.
   - 4a **Static:** build the 2048x2048 depth map and plate-shadow mask; implement the 5x5 PCF
     object shader path and the `shadow_intensity=0.35` contract; implement the static caster
     signature cache (object volumes now, toolpath signature ready for step 6); wire
     `use_static_light`/`static_light_dir` when mode is Static. Useful alone for Prepare and
     Preview (with Preview opt-in; unsliced preview has no casters per source). Measured: +18.0 ms
     over Phong MSAA-0 (64.2 -> 82.2) for PCF sampling with a cached map; +50.9 ms over Phong in the
     MSAA-4 run (203.2 -> 254.1, noise included); map build itself is the separate ~63-70 ms cost
     seen in orbit below. Test: depth map light matrix / frustum math against `GLCanvas3D.cpp:9356-9480`,
     static map reuse when only camera orbits or selection changes, rebuild on transform/visibility/
     clipping signature change, plate mask rect/circle, shadow-off byte-identical object image.
   - 4b **Orbit:** convert the eye-space top light by camera rotation, disable the static cache key
     and rebuild per scene redraw; keep Static cache and Off path unchanged. Useful alone (shadows
     follow the camera). Measured: orbit frame 152.5 ms vs 82.2 ms cached Static on MSAA-0 (+70.3 ms,
     one full depth pass per frame); MSAA-4 317.4 vs 254.1 (+63.3 ms). Test: rotating camera changes
     light VP and map content; static map hash unchanged across camera movement; selecting Off stops
     all shadow passes.
5. **SSAO (implemented).** `opengl_phong_ssao` (default `false`) and the **SSAO ambient occlusion**
   row with the 2.5.5 tooltip are in the Realistic View group; it is effective only while Realistic
   View is effective (Prepare and Assembly; Preview waits for S4). The full-screen `ssao.fs` shader
   uses 12 offsets, 2-4 px radius, slope test, floor mix and no blur. A single-sample colour+depth
   target exists only while SSAO is on; the pass writes to the canvas and releases the target when
   SSAO is off. Outline renders before SSAO; centre-of-mass markers render after SSAO; FXAA copies
   the finished canvas last. Test: concave step corner darkens from the `ssao.fs` factor while flat
   top and background stay unchanged; SSAO gated by Realistic View; off restores the unchanged
   picture; window resize keeps the pass correct. Measured in the S3 section below.
6. **Preview realistic toolpaths and Glossy toolpaths.** Add `opengl_realistic_gloss` (default
   `true`) and the **Glossy toolpaths** row; port the libvgcode segment shader realistic terms into
   the Ares toolpath program (shadow map/light VP/texel/intensity, exposure 1.1 when Realistic
   Preview has Shadows or SSAO, saturation 1.15, static top light, `gloss_strength=0.6` when
   Glossy toolpaths), add the depth-only toolpath shadow caster program, and keep the preview
   translucent toolpaths pass after SSAO. Depends on steps 4 and 5; useful alone once they land
   (realistic preview with sliced toolpaths). The 1M-triangle grid benchmark does not cover
   toolpath segments; measure with the original 3D scene benchmark's sliced Combo or a fixed
   sliced fixture and record the toolpath vertex/layer counts in the evidence. Test: preview with
   shadows static/orbit, exposure/saturation pair (1.0/1.15 vs 1.1/1.15), gloss on/off on opaque and
   translucent filaments, translucent pass not AO'd, clipping plane applied before shadow casters.
7. **Deferred / not proposed here.**
   - **MSAA Multiplier:** no row, because changing samples needs a new WebGL context (restart) and FXAA covers immediate smooth edges until a context-recreation slice.
   - **FPS cap:** no row, because Ares draws only on change, so there is no idle frame rate to cap.
   - **Reuse the 3D scene while idle:** no row, because there is no idle redraw to reuse a cached scene for.
   - **Skip unchanged frames:** no row, because overlay-only frames do not redraw the WebGL scene.
   - **Show FPS overlay:** no row, because there is no continuous frame loop; the diagnostic is deferred.
   - **Show render timings:** no row, because there is no continuous frame loop; the diagnostic is deferred.
   - **3D scene benchmark:** no row, because the benchmark dialog is deferred; the 1,000,000-triangle harness measured the options instead.
   The **G-code Preview** group already exists and is untouched. Hidden migration keys (`opengl_phong_basic_plate_shadows`, `opengl_shading_model`) stay read-only migration data.

The final preference texts for the new rows must be copied from `Preferences.cpp:2007-2061,2079-2086`
verbatim (see table a), in the same group order: **General** (Smooth normals), **Realistic View**
(Phong shading, Enable in Preview, SSAO ambient occlusion, Shadows, Glossy toolpaths),
**Anti-aliasing** (FXAA post-processing; MSAA Multiplier deferred). Persistence uses the existing
`StoredConfig`/`PreferencesConfig` pattern with clean fallback to each default; option changes that
affect shaders mark the viewport dirty, and smooth normals remains a reload-time geometry setting.

### S3 implementation and measurement

Ares uses a single-sample offscreen colour+depth target (`PostProcess`) only while SSAO is on.
FXAA works on the finished canvas: it copies the window framebuffer (resolving its MSAA) into an
RGBA8 texture and draws the quad over it, so with FXAA alone no scene target exists and the canvas'
multisampling is kept. With both options off the scene renders directly to the canvas as before
(same draw calls, no target). FXAA runs on every canvas and not on plate pictures; SSAO runs only
with Realistic View effective in Prepare (Assembly shares the same Viewport path; Preview waits for
S4). The outline pass renders before SSAO; centre-of-mass markers are hidden from the scene target
and drawn after SSAO on the default framebuffer; FXAA runs last. The SSAO pass ports `ssao.fs`
(12 offsets, adaptive 2..4 px radius, slope test, floor mix) and FXAA ports `fxaa.fs` (5 luma taps,
9 texture taps total).

Measured once with the existing 1,000,000-triangle `bench.html` harness (`1280 x 720`, SwiftShader,
single-sample `ANTIALIAS=0`, Phong, shadows off, two warm-up frames and five timed frames, median):

| Configuration | Median (ms) |
| --- | ---: |
| Phong, SSAO off, FXAA off | 494.3 |
| Phong, FXAA on | 849.3 (times 379.0..891.7; noisy under host load) |
| Phong, SSAO on | 588.4 |
| Phong, SSAO + FXAA on | 638.5 |

The raw run is `bench-s3.json` beside the earlier benchmark JSON files.

### Preview measurement (S4 review)

Real sliced plate: binary STL cylinder radius 20 mm, height 240 mm, 2048 facets, Generic PLA /
MyKlipper 0.2 mm profile, 1,061,005 toolpath segments (`data-segment-sizes`); Chromium ANGLE Vulkan
SwiftShader; 640 x 360 Preview canvas; five redraws per configuration after the slice result settled,
each timed from `data-drawing` being set to `gl.finish()` and a 1x1 `readPixels` after the frame;
median of the five timed frames. "Before" is the S4 code with the per-frame signature join and
translucent scan; "after" is the `aSegment.version` counter and cached flag. One pre-clear frame in
the raw JSON is dropped for the five-frame median.

| Configuration | Before (ms) | After (ms) |
| --- | ---: | ---: |
| Plain Preview | 14144.1 | 13470.1 |
| Realistic, Static shadows, camera still | 17049.6 | 14683.7 |
| Realistic, Static shadows, camera turning | 14714.4 | 14709.8 |
| Realistic, Static shadows + SSAO | 7190.0 | 8371.3 |
| Realistic, Static shadows + FXAA | 15146.1 | 20407.0 |

Raw runs are `bench-preview-before.json` and `bench-preview-after.json`. SwiftShader frame times are
noisy on this host (individual samples range from 7 s to 51 s); the plain and still medians drop by
about 5-14% after the loop removal, while turning is unchanged and the SSAO/FXAA medians move within
that noise. The earlier S4 table measured the Prepare object `bench.html`, not toolpaths;
`bench-s4.json` is kept for that Prepare measurement. In the Ares Preview path with Enable in Preview
off, the toolpath material stays on its single shader path and no shadow, SSAO or FXAA target is
allocated; the test checks the same draw-call count and an unchanged canvas with Enable in Preview
off.

### Preview top-view proof (S4 review)

`pair-plain-top.png` and `pair-realistic-top.png` under `s4-review/` place the original 2.5.5
Preview top view beside the Ares Preview top view of sliced `shapes.3mf` (plain: Realistic View off;
realistic: Realistic View on, Enable in Preview on, shadows off, gloss on). The original used the
same project presets with `before_layer_change_gcode = "G92 E0"` because the 2.5.5 relative-E
validation requires it (`Print.cpp:2827`); no geometry or display setting changed. Pixel colours at
four named spots (RGB, 8-bit; Ares plain worst channel difference 1):

| Spot | Original plain | Ares plain | max Δ | Original realistic | Ares realistic |
| --- | --- | --- | ---: | --- | --- |
| Flat top line (cube top surface) | (210, 47, 47) | (209, 47, 47) | 1 | (209, 47, 47) | (209, 47, 47) |
| Side wall (cube ribbon side) | (112, 25, 25) | (112, 25, 25) | 0 | (112, 25, 25) | (112, 25, 25) |
| Sphere (left surface) | (151, 68, 24) | (151, 68, 24) | 0 | (151, 68, 24) | (151, 68, 24) |
| Line next to a joint (cube corner) | (209, 47, 47) | (209, 47, 47) | 0 | (209, 47, 47) | (209, 47, 47) |

### S4 review corrections (2.5.5)

- **One segment program.** `web/app/src/viewport/segmentShader.ts` carries only the desktop 2.5.5 segment shader (`Shaders.hpp:13-241` vertex, `Shaders.hpp:303-479` fragment; Linux 2.5.5 uses `Shaders.hpp`, while `ShadersES.hpp` differs in `ambient` and `light_front_diffuse`). Vertex constants and terms: `light_top_specular = 0.6 * 0.25` (`Shaders.hpp:19-27`), `light_front_diffuse = 0.6 * 0.2`, `ambient = 0.2`, `emission = 0.15`, `REFERENCE_THICKNESS = 0.4` (`Shaders.hpp:27,186-192`), joint caps (`Shaders.hpp:121-145,166-172`), `direct_lighting` and `diffuse_lighting` (`Shaders.hpp:81-90`), `color = color_base * (ambient + emission)` and `color_direct = color_base * ...` (`Shaders.hpp:231-233`). Fragment terms: `beyond_joint` (`Shaders.hpp:405-414`, called at `416-422`), `shadow_shade` (`Shaders.hpp:357-388`), `c *= exposure; c = mix(vec3(dot(c, LUMA)), c, saturation)` (`Shaders.hpp:451-452`), gloss (`Shaders.hpp:457-472`) and premultiplied translucent output (`Shaders.hpp:473-478`). There is no `uRealistic` uniform or legacy branch; Ares `uPass` only separates the opaque and translucent passes. Plain Preview receives exposure `1.0`, saturation `1.15`, shadow intensity `0`, gloss `0` and the default eye-space light (`GLCanvas3D.cpp:10082-10098`), so Enable in Preview off changes only shadows, SSAO, exposure, light and gloss.
- **Joint flag.** Source stores `layer_id + (is_joint ? 0.5 : 0.0)` in `position.w` (`ViewerImpl.cpp:1038-1046,1083`). Ares gets the flag from `crates/ares-vgcode/src/viewer/heights_widths.rs:107-134` (`ViewerImpl::is_joint` and `positions_vec4_range`), exposed by `crates/ares-wasm/src/heights_widths.rs:27-34` (`positionsVec4Range`), and packed by `web/packages/ares-wasm-js/src/toolpathTextures.ts:63-72` into `position_tex.w`; `segmentShader.ts` vertex caps and fragment `beyond_joint` read it. The Ares layer filter uses `floor(position.w)` so the half-texel joint flag does not hide a joint vertex.
- **Orthographic highlight.** Fragment view vector is `isOrthographic ? vec3(0.0, 0.0, 1.0) : -normalize((viewMatrix * vec4(world_position, 1.0)).xyz)`, matching `projection_matrix[3][3] == 1.0 ? vec3(0, 0, 1) : ...` (`ShadersES.hpp:451`); Three's `isOrthographic` is true for an `OrthographicCamera`.
- **Shadow caster.** `web/app/src/viewport/casterShader.ts` ports `Segments_Shadow_Caster_Vertex_Shader_ES` and `Segments_Shadow_Caster_Fragment_Shader_ES` (`Shaders.hpp:243-301`): one light-facing ribbon per segment (6 vertices, 2 triangles), `to_light = vec3(viewMatrix[0][2], viewMatrix[1][2], viewMatrix[2][2])`, `side_dir = cross(to_light, line_dir)`, half extent, depth-only output with `LessDepth`, polygon offset `(4, 4)`, and the 4x4 Bayer discard for translucent segments. `viewportToolpaths.ts` builds the caster instance list from enabled extrusion/travel segments only (`ViewerImpl.cpp:1526-1533`); wipes are excluded.
- **Per-frame loops removed.** Static shadow signature uses `aSegment.version` (incremented by `needsUpdate`) instead of joining every enabled segment id; `hasTranslucentSegments()` returns a cached boolean recomputed in `setEnabled` and `setColors` instead of walking all enabled segments per frame (`shadows.ts`, `viewportToolpaths.ts`).
