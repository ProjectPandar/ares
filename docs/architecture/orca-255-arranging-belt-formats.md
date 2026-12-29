# OrcaSlicer v2.5.5: arrange, belt printers, IMEX, cuts, and formats

Target moves from v2.5.0 (`40ecc66f7`) to v2.5.5 (`3c88cf761`). This slice ports the
upstream v2.5.0→v2.5.5 changes owned by arranging, belt printers, IMEX messages,
cuts, and file formats; no v2.5.0 compatibility path remains.

| Upstream commit | Upstream boundary | Ares destination | Ported behavior |
| --- | --- | --- | --- |
| `8bb72a03` | `Arrange.cpp:157-313,1204-1370`, `Arrange.hpp:206`, `OrcaSlicer.cpp:5527,6002`, `ArrangeJob.cpp:733` | `arrangement/params.rs`, `arrangement/inflation_size.rs`, `plater/arrange_job*` | `update_arrange_items()` order; box bed reach and item inflation cap measured with square-join rotated packed size; bed growth and EPSILON slack; skirt percent width against max nozzle; CLI and job callers share the ordered setup. |
| `9f6874bb` | `Arrange.cpp:334-347,900-930,1276-1290`, `ArrangeJob.cpp:165-217,504-575,636,1013,1045`, `FillBedJob.cpp:169` | `arrangement/inflation_size.rs`, `arrangement/arranger/compacted_tower.rs`, `arrangement/arrange.rs`, `plater/arrange_job/wipe_tower/compacted.rs`, `plater/arrange_job.rs`, `plater/fill_bed.rs`, `print/validate/compacted_tower*` | Compacted tower footprint growth by toolhead/nozzle clearance less arranged gap; rod-span penalty for tall items; final align disabled; Fill bed current-plate tower growth. `Plater::find_new_position` has no Ares counterpart (Ares places new objects through arrange jobs). |
| `cb966ef9` | `BeltTransform.cpp:183-195`, `BuildVolume.cpp:394-441`, `GCodeProcessor.cpp:3039,3305-3318`, `OrcaSlicer.cpp:6613`, `PartPlate.cpp:4576,4586,5321-5333,5354,5367` | `project_slice/bed_open_edge.rs`, `project_slice/state/print_volume.rs`, `gcode_processor/printable_area.rs`, `plater/plate_list/outside.rs`, `plater/clipboard_grid.rs`, `plater/flush_options.rs` | Infinite Y opens the one belt edge selected by tilt axis and sign for object placement, clipboard intersection, plate membership, Flush Options, and G-code bed checks (last matching axis wins). CLI plate lists (`m_plater == nullptr`) have no open edge; the CLI build volume opens it before slicing. |
| `5e713c6e` | `BeltGCode.cpp:34-48`, `PrintObjectSlice.cpp:979-980`, `PrintApply.cpp:2098-2107` | `project_slice/belt.rs`, `project_slice/planning.rs`, `gcode_emit/motion/belt_writer.rs`, `gcode_emit/orchestration/state.rs` | Belt layer Z uses the instance shift on its plate; writer origin applies belt tilt on-plate then restores plate origin. Ares slices fresh per project, so no applied-origin cache invalidation exists. |
| `1239bdad` | `IMEXHelpers.cpp:169-186`, `Print.cpp:2209-2225` | `print/validate/imex.rs` | Span/tool messages number tools from 1 (`T1/T2`, `T3`); filament numbers already 1-based. |
| `66bd02fe` | `IMEXHelpers.cpp/.hpp`, `PrintConfig.cpp/.hpp`, `PresetBundle.cpp/.hpp`, `PartPlate.cpp:3500`, `Plater.cpp:2387`, `CalibUtils.cpp` | No Ares counterpart | Ares has no GUI plate lookup, preset sync, or calibration setup; G-code paths stay raw. Ares materialization already synthesizes the identity map for IMEX. |
| `691b3ce3` | `CutUtils.cpp:217-245` | `project/domain/cut/multi.rs` | Other instances keep their Z rotation relative to the cut instance's unscaled basis, composed after cut placement; selected copy gets the cut placement. |
| `42f7edd3` | `bbs_3mf.cpp:378,4665-4673,8498-8501` | `project/plate_config.rs`, `project/export/package.rs`, `project/export/scene/plates.rs` | Plate `skirt_start_angle` parsed when in [-180,180], applied to plate slicing settings, and written with decimal point. |
| `2517ca00` | `bbs_3mf.cpp:5377-5381` | `project/domain/shared_mesh.rs` | Shared centered mesh shift goes through the component's rotation and scale on later uses. |
| `d1e7e846` | `Format/objparser.cpp`, `LocalesUtils.cpp/.hpp` | Existing OBJ parser | Rust float parsing is locale-independent; `strtod_decimal_point` behavior matches the parser's existing decimal-point acceptance. |
| `140a77de` | `ConnectedBodies.cpp:27-110` | `project_slice/prepare_infill/external_surfaces/body_bounds.rs` | Adjacent-island overlap clips both expolygons to the box overlap before intersecting; connectivity result unchanged. |
| `bde92819` | `TextureToColor/ColorUtils.cpp:259-286` | No Ares counterpart | Texture-to-color importer is deferred (TODO 625 slice B); no recursion in Ares importer yet. |
| `e0ae5146` | `Model.cpp:1443-1454`, `GLGizmoMeshBoolean.cpp:472-520` | No Ares counterpart | Ares has no mesh boolean operation/gizmo yet. |
| `95997277` | `CMakeLists.txt`, `deps/EXPAT` | `project/xml/expat/entities.rs` | Ares XML reader already enforces the expat 2.10 guard (8 MiB activation, 100x amplification, bounded recursion). |
| `d81a651e` | `bbs_3mf.cpp:8785`, `PrintConfig.cpp:851-866` | `project_slice/gcode_emit/archive/slice_info.rs` | Nil `extruder_max_nozzle_count` entries (`INT_MAX`) no longer count as multi-nozzle for per-filament diameter output. |
| `558bc7bb` | `bbs_3mf.cpp:8` | No Ares counterpart | Ares has no backup thread. |

The `belt_printer_infinite_y` option tooltip is owned by the config/options package.
