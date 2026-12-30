# Center of mass (OrcaSlicer 2.5.5)

This document fixes the upstream boundary of the centre-of-mass feature. Every
piece below is ported from OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`)
and remains a `libslic3r` / GUI data port rather than an Ares-owned feature.

## Included and deferred rules

| # | Upstream rule and source lines | Ares destination | Slice |
|---|---|---|---|
| 1 | `GCodeProcessorResult::ObjectMass` and `Sum`: mass/volume, first moment, second moments and cross terms; `add`, `second_moments`, `set_second_moments`, `total`, `transform`, cumulative `printed_up_to_layer`, `box`/`belt_box`, `assembly`, `name`, `instance` (`GCode/GCodeProcessor.hpp:281-342`, `GCode/GCodeProcessor.cpp:7836-7858`) | `crates/ares-core/src/gcode_processor/object_mass.rs`; re-exported by `gcode_processor.rs`; `ObjectMass` statistics view in `statistics.rs` (`GCodeStatistics.cpp:159-174`) | 2 |
| 2 | Result fields `plate_mass`, `object_masses`, `body_masses`, `support_masses`; reset/finalize (`GCodeProcessor.hpp:333-341`, `GCodeProcessor.cpp:2712-2715,4070,7918-7931`); `MassLocation` / `MassLocator` (`GCodeProcessor.hpp:1252-1258`) | `GCodeProcessorResult` fields and `MassLocation` in `gcode_processor/object_mass.rs`; processor finish/finalize in `moves.rs` / `processor.rs` | 2 |
| 3 | `GCodeProcessor::add_object_mass`: density fallback `1.245f`, bead centre at half height, extruder offset and plate `m_x_offset`/`m_y_offset`/`-m_z_offset`, segment moments and boxes, belt linear box, role filter (skirt/tower/custom/mixed excluded, brim only on plate), per-layer sums, `m_belt_linear` from belt transform (`GCodeProcessor.hpp:43`, `GCodeProcessor.cpp:3320,3358,3380,5860-5916`) | `project_slice/gcode_emit/processor/moves/mass.rs`; `GCodeProcessorResult::ObjectMass::add` in `gcode_processor/object_mass.rs`; belt linear from `project_slice::belt::back_transform` | 2 |
| 4 | `GCode::set_mass_locator` / `locate`: object-instance numbering, assembly test (more than one model part or any negative volume), connected bodies when separated components were prepared (`separated_body_bboxes`, `lslices_separated_component_ids`, `connected_bodies`), island locator boxes widened by 1 mm, footprint crowding, support footprint choice, z tolerance `0.002`, last-hit reuse; registered by `GCode.cpp:3448` (`GCode.cpp:2716-2871`) | `project_slice/gcode_emit/object_mass.rs` plus `object_mass/island.rs` / `object_mass/bodies.rs` (port of `ConnectedBodies.hpp:21-60`, `ConnectedBodies.cpp:27-118,122-160`); only built when move/result recording asks for it | 2 |
| 5 | `GCodeViewer::load_as_gcode` copies the masses and applies the belt back-transform to masses (and fixes `box = belt_box`) before rendering; support and body records with no mass are not drawn (`GCodeViewer.cpp:1422-1425,1531-1535`; `ObjectMass::transform`) | `ares-core` post-export belt analysis exposes the transform; `ares-wasm` copies for a belt only and ends with non-zero support/body records, handing out plate/object/support/body records | 2 |
| 6 | `GLCanvas3D::CenterOfMass::model_markers`, `m_meshes`, `m_bodies`: Prepare markers from model meshes; filament density from selected filament presets with their edits by `max(1, extruder_id)` and `1.245f` fallback; all instances (not only printable ones), model parts and negative parts (modifiers excluded); assembly `solid_bodies` slicing (500 slabs, 100 while dragging) in parallel, one `union_ex` per slab, volume order, later parts winning overlaps, no triangle flip for a mirrored part, through shared `mesh_slicer::slice_mesh_ex`; otherwise `its_mass_properties`; part convex-hull boxes; per-plate session `PlateList` membership sums; object/instance split with `m_meshes` (volume id + geometry identity) and `m_bodies` (object id + volume identity/transform/density/slabs) caches replaced by what the call used (`GLCanvas3D.cpp:1014-1020,1041-1158`, `GLCanvas3D.hpp:502-523`, `TriangleMesh.hpp:330-341`, `TriangleMesh.cpp:1508-1535`, `ConnectedBodies.cpp:161-340`) | `project_slice/center_of_mass.rs` (+ `mass_properties.rs`, `solid_bodies.rs`, `markers/`, shared `connected_bodies.rs`/`island.rs`), `mesh_slicer/ex.rs`; `CenterOfMassCache::model_markers(project, filament_densities, plate_of, dragging)` is the one cache struct (no forwarding wrapper/clear); `PlaterSession::center_of_mass_markers(filament_densities, dragging)` holds it and reads its own `PlateList`; body markers only for more than one body with mass, object markers only with mass > 0 | 3 |
| 7 | `GLCanvas3D::CenterOfMass::render` / `on_left_down` / `render_details` (`GLCanvas3D.hpp:486-525`, `GLCanvas3D.cpp:1162-1440`) | browser canvas in `web/`; rules and browser mapping below | 4 |
| 8 | App-config key `show_center_of_mass` default false and toggle (`AppConfig.cpp:427-428`, `GUI_App.hpp:468-469`, `GLCanvas3D.cpp:11427-11428`, `Plater.cpp:21769`) | `web/app/src/state/centerOfMass.ts` (config key `show_center_of_mass`, default off, one toggle); the view-menu entry belongs to W38's TODO 723 slice 2, which calls that toggle | 4 |

## Slice 4: browser rules and mapping

Source: `GLCanvas3D.cpp:1162-1440`, `GLCanvas3D.hpp:486-525`.

### Markers and tools

- Markers are drawn only with `show_center_of_mass` on, in Prepare or Preview
  with its preview shown, and with no modal tool or with Move, Rotate, Scale or
  Lay on face (`GLCanvas3D.cpp:1166-1171`). The browser's modal tools are
  `GizmoMode` (`web/app/src/viewport/gizmos.ts:17`): cut, painting, measure,
  assemble, brim ears and the others hide the markers. Layer-height editing is
  not a gizmo: markers stay drawn, but a click there does not reach them
  (`:5101`).
- **Mass > 0 filters every kind in both sets** (`:1181-1186`), including plate
  and object records, not only support and body records.
- Sphere: `smooth_sphere(32)` split into two meshes by the sign of the x·y·z of
  each triangle's centre, drawn with the `gouraud_light` formula and emission
  0.1 (`:1201-1226`). The light constants and formula already exist in the
  browser as `THUMB_VERTEX` / `THUMB_FRAGMENT` in
  `web/app/src/viewport/platePictureShaders.ts`; the marker shader shares that
  text, with only the `worldPos.z < 0 -> discard` rule left out. Depth test is
  off and back faces are culled. Kinds are drawn in the order plate, object,
  support, body; set 0 is drawn first with alpha 0.4 while printing, else 1,
  then set 1 with alpha 1.
- Radius is in CSS screen pixels: `[plate 9, object 7, support 6, body 5]`
  (`:1027`, `:1225-1226`). The world radius of each marker is that radius times
  the size of a pixel on the plane through the camera target
  (`Camera.cpp:292-331`), independent of the marker's distance, so nearer
  markers project a little larger.
- Colours (`:1229-1234`): plate `(0.1, 0.1, 0.1)` / white; object
  `(0x5A/255, 0x9B/255, 0xD4/255)` / white; support `(0, 0.6, 0)` /
  `(0.1, 0.1, 0.1)`; body `(0.7, 0, 0)` / yellow.
- Draw order: markers are drawn after tools, hints and translucent toolpaths.

### Mouse and keys

- A left press on a marker comes before selection and tools, and its release
  does nothing (`:5101-5104`).
- A left press anywhere else hides the details and then works normally.
- A right press outside the details hides them (`:5106-5107`).
- Esc closes the section panel first, then the details, then tools and
  selection (`:4484-4490`). The section panel is W38's section view; it is not
  in the browser branch yet.
- The wheel over the details still zooms (`:4588-4589`); a drag that starts on
  the details turns the view (`:4873-4885`). Details hover or click themselves
  do not pick or move the camera.

### Picking and details

- Picking checks sets from printed-up-to (set 1) down to finished (set 0), kinds
  body 3 -> support 2 -> object 1 -> plate 0, each marker in front; the pointer
  hits when it is within the projected radius from the projected centre
  (`:1278-1302`). A marker click stores `{set, kind, index, count}`; a click
  with no marker clears the details.
- Details reset when the picked marker's list count changed; a clipped marker
  is neither drawn nor picked, and the details reset when it disappears
  (`:1304-1311`).
- Title (`:1312-1316`): `Plate center of mass`, `Part center of mass` (body),
  `Support center of mass`, `Assembly center of mass` for an assembly object or
  `Object center of mass` otherwise.
- Preview line (`:1318-1319`): `Finished print` for set 0, else
  `Printed up to layer N` with `N = top_layer + 1`. It is shown only in
  Preview.
- Table (`:1320-1345`): label and value rows in this order:
  - `Weight`: `%.2f g` of `mass / 1000` (masses are in mg).
  - `Volume`: `%.2f cm³` of `volume / 1000` (volumes are in mm³).
  - Only if the box is defined:
    - `Center in bounding box`: `X: %.2f, Y: %.2f, Z: %.2f mm` of
      `center - box.min`.
    - `Bounding box size`: `X: %.2f, Y: %.2f, Z: %.2f mm` of `box.size()`.
  - `Moment of inertia`: `X: %.0f, Y: %.0f, Z: %.0f g·mm²`, with
    `spread = max(second / mass - center², 0)` and
    `I = mass * (spread.y + spread.z, spread.x + spread.z, spread.x + spread.y)`
    divided by 1000.
- The panel sits beside the marker at
  `screen + (2 * marker_radius * canvas_scale, 0)`, left edge at that x and
  vertically centred on the marker (`:1304`); the browser DOM panel has a close
  button that hides the details.

### Differences and open rules

- Dragging: the session does not know a running gizmo's matrix; the move arrives
  at release. A moved **instance** takes its markers along on the client by
  applying the instance's delta matrix to sum, centre and box as
  `MassProperties::transformed` does; that transform lives in core
  (`CenterOfMassMarkers::transformed_instance`) and is exposed through wasm,
  not reimplemented in TypeScript. A dragged **part** changes at release only.
  Because the browser never needs the coarser drag slicing, the wasm call omits
  the `dragging` argument (core keeps it for the accepted slice 3 call).
- Section view (`:1192-1196`): **open**. W38's section view is not in the
  browser branch yet; no stand-in is built. When it arrives, erase markers whose
  centre is clipped by the active section plane (the same plane and test as the
  toolpath option markers).
- When the engine is asked: one effect on the plater scene and the densities,
  not a list of actions. Densities are `filament_density[0]` of each
  selected filament preset including unsaved edits (`GLCanvas3D.cpp:1063-1067`,
  redraw at an edit `Plater.cpp:21769`); without a preset selection they are the
  project's values. An answer that arrives after a newer request is dropped.
  Nothing is asked while the switch is off. While a move drag previews an
  instance, the client applies that instance's delta to the last answer instead
  of asking; on release the change counter asks again.
- Preview markers come from the retained `toolpaths.centerOfMass`; the layer
  slider only selects the cumulative layer index and never reslices. `printing`
  is `top_layer + 1 < layers`; set 0 uses each record's last cumulative sum and
  set 1 the sum at `min(top_layer, layers - 1)`, both only with mass > 0.
  Toggling on after a slice uses the retained data.
- Native's `GLVolume` traversal and pointer-keyed drag state are replaced by the
  browser `Scene`, `PlaterSession` cache and DOM details panel; wxWidgets,
  ImGui and OpenGL state stay out.

### Named functions and files

New wasm, worker and TypeScript functions and files (each file at most 400
lines):

- Core: `crates/ares-core/src/project_slice/center_of_mass/markers.rs` adds
  `CenterOfMassMarkers::transformed_instance(object, instance, delta)`
  (returns transformed markers; object metadata included).
- WASM: `crates/ares-wasm/src/plater.rs` and
  `crates/ares-wasm/src/plater/center_of_mass.rs` add
  `PlaterSession::centerOfMassMarkers(densities)` returning a
  `CenterOfMassPrepareData` handle with `count`, `headers`, `boxes`, `boxFlags`,
  `sums`, `names`, `transformedInstance(object, instance, delta)` (new handle)
  and `free()`.
- Worker: `web/packages/ares-wasm-js/src/platerCenterOfMass.ts` adds
  `platerCenterOfMass(session, densities)`; protocol requests
  `platerCenterOfMass`, `platerCenterOfMassTransform` and
  `platerCenterOfMassFree`; `web/packages/ares-wasm-js/src/workerCenterOfMass.ts`
  packs the typed arrays and keeps the wasm handles. `worker.ts` dispatches the
  requests.
- TypeScript API: `web/packages/ares-wasm-js/src/platerSessionHandle.ts` adds
  `centerOfMassMarkers(densities)` returning `CenterOfMassMarkers`
  (`count`, `headers`, `boxes`, `boxFlags`, `sums`, `names`,
  `transformedInstance(object, instance, delta)`, `free()`);
  `web/packages/ares-wasm-js/src/centerOfMass.ts` holds the types and packing.
- App state: `web/app/src/state/centerOfMass.ts` holds the
  `show_center_of_mass` setting's one toggle and the densities query
  (`centerOfMassDensities`); `web/app/src/state/centerOfMassPersistence.ts`
  saves/loads the setting with the other AppConfig settings (default off);
  `web/app/src/state/store.ts` holds the session change counter.
- Browser drawing: `web/app/src/viewport/centerOfMass.ts` owns the marker
  overlay, picking and keyboard/mouse rules; `web/app/src/viewport/centerOfMassDetails.ts`
  builds the details DOM panel and its exact texts/formats;
  `web/app/src/viewport/centerOfMassShaders.ts` shares the gouraud light source
  and builds the two octant spheres; `web/app/src/viewport/centerOfMassGeometry.ts`
  projects/picks.
- App wiring: `web/app/src/viewport/centerOfMassEffect.ts` runs the one request
  effect and drag delta; `web/app/src/viewport/Viewport.ts` and
  `ViewportView.tsx` attach the overlay and pass the marker data.

## What stays out

- wxWidgets/ImGui `render_details` window internals, localized detail strings,
  OpenGL uniforms and colours (`GLCanvas3D.cpp:1200-1440`); the browser uses a
  DOM panel with the exact upstream texts and formats.
- GUI `GLVolume` traversal and drag/slider state; the browser replaces it with
  `Scene`, the session cache and the layer slider.
- Native's pointer-keyed drag state: Ares `CenterOfMassCache` keys meshes by
  volume ID and geometry identity and bodies by object ID with the volume list
  (id, geometry identity, negative, density, transform), replacing both maps
  with only what the call used (`m_meshes = std::move(meshes)`,
  `GLCanvas3D.cpp:1153`).
- Section-view clipping (`GLCanvas3D.cpp:1192-1196`) stays open until W38's
  section view lands; no stand-in is built.
- The view-menu entry "Center of mass" is W38's TODO 723 slice 2; this slice
  provides only the setting and its toggle.
- `GCodeProcessorResult::ObjectMass` numeric values remain doubles exactly as
  native; viewer transfer uses typed arrays and never serializes per-layer sums
  as JSON.
