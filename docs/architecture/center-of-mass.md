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
| 5 | `GCodeViewer::load_as_gcode` copies the masses and applies the belt back-transform to masses (and fixes `box = belt_box`) before rendering (`GCodeViewer.cpp:1422-1425,1531-1535`; `ObjectMass::transform`) | `ares-core` post-export belt analysis exposes the transform; `ares-wasm` typed-array centre-of-mass viewer data applies it and returns plate/object/body/support records | 2 |
| 6 | `GLCanvas3D::CenterOfMass::model_markers`: Prepare markers from model meshes; filament density by extruder; model parts, negative parts and modifiers; assembly `solid_bodies` slicing (500 slabs, 100 while dragging) and `its_mass_properties`; part hull boxes; per-plate sums (`GLCanvas3D.cpp:1015-1160`, `TriangleMesh.hpp:330-341`, `TriangleMesh.cpp:1508-1535`, `ConnectedBodies.cpp:161-340`) | pure core function in `project_slice/center_of_mass.rs` (or `project/domain/mass_properties.rs` + body slicer) exposed to wasm; no GUI state | 3 |
| 7 | `GLCanvas3D::CenterOfMass::render` / `on_left_down` / `render_details`: Preview markers at total and shown layer, assembly/part/support/plate kinds, marker radii/colors, picking, inertia/details window, section clipping (`GLCanvas3D.hpp:488-520`, `GLCanvas3D.cpp:1162-1440`) | browser canvas in `web/` using the wasm typed arrays; OpenGL/ImGui shader and window code stay out | 4 |
| 8 | App-config key `show_center_of_mass` default false, toggle and menu entry, density change redraw (`AppConfig.cpp:427-428`, `GUI_App.hpp:468-469`, `GLCanvas3D.cpp:11427-11428`, `Plater.cpp:21769`) | stored setting and menu entry from W38 TODO 723; Ares keeps the same config key `show_center_of_mass`; preview re-slices/updates when toggled | 4 |

## What stays out

- wxWidgets/ImGui `render_details` window positioning, localized detail strings, OpenGL octant sphere, shader uniforms and colors (`GLCanvas3D.cpp:1200-1440`).
- GUI `GLVolume` traversal and drag/slider state; the browser replaces it with `Scene` and the layer slider.
- Native's `GLCanvas3D::m_meshes`/`m_bodies` cache keys (pointer/slab drag state); Ares recomputes only on explicit Prepare marker requests.
- Center-of-mass marker picking, section-view clipping and camera projection are browser UI concerns; no new Ares CLI flags are added.
- `GCodeProcessorResult::ObjectMass` numeric values remain doubles exactly as native; viewer transfer uses typed arrays and never serializes per-layer sums as JSON.
