# Section view in Preview (TODO 854)

Status: architecture and implementation proposal, no Ares behaviour changed by this document.

Scope: the 2.5.5 OrcaSlicer section view in the Preview canvas, its relationship to Prepare and
Assembly, and the Ares web change needed to cut the Preview toolpaths. Upstream is OrcaSlicer 2.5.5
(`OrcaSlicer/src/slic3r/GUI/...`, `OrcaSlicer/src/libvgcode/src/...`,
`OrcaSlicer/resources/shaders/140/...`). The present Ares web state is the branch tip before this
change (`dddd67a68d`): the canvas toolbar and section panel already exist in Preview
(`CanvasToolbar` receives `canvas="preview"`), but `ViewportView` guards the section effect with
`if (!viewport || !editable) return`, and `ViewportSection` only sets clipping on the Prepare model
materials.

## Source answer

The original **does cut in Preview**. Preview shares Prepare's `SectionView` object through a
`std::shared_ptr` (`Plater.cpp:7956`, `GLCanvas3D.hpp:1077`), so the ratio, last ratio, normal and
panel-open state are one setting across Prepare and Preview. In the Preview render branch
(`GLCanvas3D.cpp:2918-2934`) the canvas calls `m_gcode_viewer.set_clipping_plane(_get_section_view_plane())`
before the shadow pass (`:2920`), so the toolpath program, its option markers, its cut-face
reconstruction and the toolpath shadow casters all receive the same plane. Shells (`render_shells`)
use `gouraud_light`, which has no clipping uniform, so the Preview shell is **not** cut. The bed and
plates are drawn without a clipping uniform, so they are **not** cut either. The sequential nozzle
marker also uses `gouraud_light` and is **not** cut; centre-of-mass markers are filtered individually
by their centres.

| View | What is cut (toolpaths, shells, bed, tower, markers) | Which plane (camera or fixed, direction, slider range) | Is the setting shared between the views | file:line |
| --- | --- | --- | --- | --- |
| **Prepare** (View3D) | Model parts and modifiers in `m_volumes` (including caps) and their shadow casters; wipe tower volume (`m_volumes`); centre-of-mass markers by centre. Bed / plate list are not cut. | Fixed once aimed: normal is `-camera.get_dir_forward()` on the first cut or **Set viewing angle**; later slider moves keep the normal. Plane offset sweeps the Prepare object bounding sphere from the camera side (ratio 0) to the far side (ratio 1), offset `n·centre + radius - 2·radius·ratio`; slider `0..1` (wheel steps 0.01; right-click toggles 0 or last ratio, default 0.5). | Owner of the shared `SectionView`; Preview reads the same shared pointer. | `GLCanvas3D.hpp:720-735,1071-1077`; `GLCanvas3D.cpp:2046-2077,9754-9761,9880,9926-9960,12246-12268,12270-12274`; `Plater.cpp:7956`; `GLCanvas3D.cpp:11191-11241,11459-11516` (toolbar/panel range and clicks); `Plater.cpp` volumes include wipe tower at `GLCanvas3D.cpp:3718-3725` |
| **Preview** (CanvasPreview) | Toolpath segments: fragment shader discards behind the plane after `find_cut`, and reconstructs/shades the cut face (`Shaders.hpp:378-450`); option markers discarded whole by centre (`Shaders.hpp:585-603`); toolpath shadow casters discard behind the plane (`Shaders.hpp:286-301`, `GCodeViewer.cpp:2449-2463` includes the plane in the shadow signature, `GCodeViewer.cpp:2466-2475`; `ViewerImpl.cpp:1526-1533` uses the same segment pass); centre-of-mass markers filtered by centre (`GLCanvas3D.cpp:1196-1200`). **Not cut:** shells (`GCodeViewer.cpp:3426-3449` renders them with `gouraud_light`, whose shaders have no `clipping_plane`; `set_clipping_plane` only forwards to `m_viewer`, `GCodeViewer.cpp:2494-2501`), bed / plates (`GLCanvas3D.cpp:2925-2927`; `printbed` shaders have no clipping), sequential nozzle marker (`GCodeViewer.cpp:344-377` uses `gouraud_light`, no clip), and the wipe tower shell is disabled in Preview (`GCodeViewer.cpp:3170-3180`, only its toolpaths remain and those are cut with the other toolpaths). | Same shared setting as Prepare (ratio/normal/panel). The plane is built from the **owner's** Prepare objects (`GLCanvas3D.cpp:12252-12256`), so Preview cuts at the same world position as Prepare; with G-code only and no objects the box falls back to the toolpath bounding box (`:12257-12261`). Normal is the same fixed camera-aimed normal, slider `0..1`. | **Shared** with Prepare via `preview->get_canvas3d()->share_section_view(*view3D->get_canvas3d())`. | `GLCanvas3D.cpp:2918-2934,2920,1196-1200`; `GCodeViewer.cpp:2185-2197,2494-2501,3426-3449,3170-3180,2449-2463`; `libvgcode/src/ViewerImpl.cpp:2260,2426,1526-1533`; `libvgcode/src/Shaders.hpp:40,60,235-237,288-301,378-450,546-603`; `GLCanvas3D.cpp:12246-12268`; `Plater.cpp:7956` |
| **Assembly** (CanvasAssembleView) | Model objects/modifiers via `_render_objects` clipping and section caps (`GLCanvas3D.cpp:2942-2950,9715,9754-9761,9880,9926-9960`); no toolpaths, shells or bed are rendered in this branch (`_render_plane` is empty, `GLCanvas3D.cpp:9702-9705`); no centre-of-mass markers (`GLCanvas3D.cpp:1162-1166`). | Own `SectionView` (`m_section_view` is made per canvas, `GLCanvas3D.hpp:729`); it is not passed to `share_section_view`. Same fixed camera-aimed normal and `0..1` sweep of its own object box. Toolbar section button and panel are drawn by the common `_render_canvas_toolbar` (`GLCanvas3D.cpp:10307,11191-11241,11456`). | **Not shared** with Prepare/Preview; separate ratio, normal and panel state. | `GLCanvas3D.hpp:729,1077`; `Plater.cpp:7956,7958`; `GLCanvas3D.cpp:2937-2952,9702-9705,9715,9880,9926-9960,10307,11191-11241` |

The original window capture in Preview with the panel open and the slider at 0.54 is
`section-preview-slider-mid.png` in the TODO 854 captures (official 2.5.5 GUI, `shapes.3mf` with
the relative-E reset needed by the 2.5.5 validation, Preview tab active, section icon active).
The other captures around it (`y907.png`, `state*.png`) show the panel/icon before the slider move.

## Ares behaviour and change

Ares already has one shared zustand section state (`sectionViewState.ts`) used by Prepare and
Preview, and the Preview canvas already renders the same `CanvasToolbar` section button and panel.
The missing parts are the clipping data path and the Preview toolpath programs:

1. **One plane through `ViewportSection`.** Add `viewport/sectionToken.ts` with the monotonic
   `nextSectionToken()` used by the cutting/painting views. In `ViewportView`, drop the
   `!editable` guard from the section effect, request caps/offset through
   `plater.sectionCaps(normal, ratio, nextSectionToken(), toolpathBox)` and set the plane through
   `viewport.section.setPlane(...)`. Preview ignores the model cap triangles (the original Preview
   has no model cap pass; it reconstructs toolpath cut faces in the shader) while still using the
   returned offset. `ViewportSection.setPlane` remains the single place that converts the section
   data into `THREE.Plane`/shader plane values and applies it to every material: the model
   materials (already), the shared toolpath segment/option materials, the toolpath shadow caster
   material, and the centre-of-mass marker filter.
2. **Toolpath segment shader.** Add a `vec4 clipping_plane` uniform (inactive `(0,0,0,1)`), the
   vertex `cut_color_direct` term and the fragment `find_cut`/cut-face branch ported from the
   desktop `libvgcode` shader (`Shaders.hpp:40,60,235-237,378-450,473-476`), using Ares's existing
   texture fetches, `uPass` split and Three's `viewMatrix`/`cameraPosition`/`isOrthographic`
   (`isOrthographic` is the `projection_matrix[3][3] == 1.0` orthographic test).
   Behind-plane fragments are discarded unless the ray hits the extrusion's diamond section, in
   which case the cut face is shaded with `cut_color_direct` and the plane normal. The inactive
   value keeps the existing plain/realistic Preview formulas unchanged.
3. **Option markers and shadow casters.** Add the clipping dot to the option-marker vertex/fragment
   program and cut markers whole by their centres (`Shaders.hpp:546-603`). The toolpath caster
   fragment already has the original `clipping_plane` discard (`casterShader.ts`); put the same
   `vec4` value in the shared `#gl.toolpaths.uniforms.clipping_plane` object, make the caster
   material share that uniform instead of its private zero vector, and keep the caster's shadow
   signature tied to the plane so turning the section invalidates the cached map. The sequential
   tool marker stays unclipped, matching the original `gouraud_light` marker.

### Tests

- `web/e2e/sectionViewPreview.spec.ts` (browser, red before the implementation): slice
  `shapes.3mf`, open Preview, sample the top layer, open the section panel in Preview, set the
  ratio to 0.50, align to the Top view and verify the camera-side top-layer colour disappears and
  the pixel behind the plane shows the interior/bed instead; Reset restores the top-layer colour.
- `web/e2e/sectionPreviewShader.spec.ts`: a 1x1 WebGL fragment probe of the exported segment
  shader with an active plane, verifying a behind-plane fragment that misses the cut is discarded
  (`[0,0,0,0]`) while the inactive plane preserves the existing colour. The existing probe helper is
  extended with `clipping_plane`/`cut_color_direct` uniforms without changing the S4 tests.
- Verification commands: typecheck, `fmt:check`, lint, `test:unit`, the new specs, and the existing
  `realisticView*.spec.ts`, `realisticPreview*.spec.ts`, `sectionView.spec.ts`,
  `plater-shading` specs; full Rust checks only if Rust changes are made (none are planned).

## Included and deferred

Included: Preview toolpath segments, option markers, toolpath shadow casters, centre-of-mass
marker filtering, one shared plane with Prepare, Preview toolbar/panel parity, and the section
plane token counter. Deferred: cutting the Preview shell (the original does not), clipping the bed
or the sequential marker (the original does not), Assembly-specific work, and any CPU section caps
for Preview model shells.
