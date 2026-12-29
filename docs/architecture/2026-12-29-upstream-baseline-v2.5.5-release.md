# Upstream baseline migration: OrcaSlicer v2.5.5 release

Date: 2026-12-29. Status: **active baseline specification**.
The official **v2.5.5 release** is the source authority for source-cited Rust rewrites of
`libslic3r` and `libvgcode`. It replaces v2.5.0 as the only target. There is no switch,
no second code path for v2.5.0, and no old expectation kept. Historical v2.5.0 reference
artifacts remain valid only for previously pinned releases and comparisons that still use
that pin.

## Decision and immutable source identities

| Input | Commit | `resources/profiles` tree | `src/libvgcode` tree |
|---|---|---|---|
| Previous target v2.5.0 | `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` | `356aeec67e6eb11b0a756c48da789aa6c5f6c19a` | `dc9e02da638df56dc8ab1ed41a04de46fb3c9ceb` |
| Target v2.5.5 (2026-12-27) | `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a` | `e206338c46769f14040a7fb641beeec9253b27db` | `bf0bec086d60a36eef2dc597c819533b23ac1b49` |

All upstream paths and source boundaries below are relative to the
[v2.5.5 source tree](https://github.com/OrcaSlicer/OrcaSlicer/tree/3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a).
The release AppImage is `OrcaSlicer_Linux_AppImage_Ubuntu2404_V2.5.5.AppImage`
(SHA-256 `9b54233d2d9bea7f670a5a80db4b4c27c8368e9f07950832caf476ea811586d6`).
The complete `resources/profiles` tree is the config-owned input; 1605 profile files change
(+24584/-1485) between the two tags. Provision the complete release tree rather than only
the profiles used by smoke tests.

The endpoint diff between `v2.5.0` and `v2.5.5` for `src/libslic3r`,
`src/libvgcode` and `src/OrcaSlicer.cpp` is **83 changed files**
(80 `src/libslic3r` files, 2 `src/libvgcode` files, 1 `src/OrcaSlicer.cpp`),
with 3126 insertions and 1039 deletions. There are 329 commits between the tags;
117 touch these source boundaries. Rename detection is disabled for the inventory so
every path appears once.

The pin change includes the source-cited one-line behavioral slice from
`0f78da86b8d747e30dcba119cdd89e92f8459f8a` (commit `0f78da86`): in
`src/libslic3r/Fill/FillRectilinear.cpp:2796-2801`, preserve the original flow
spacing at 100% density when `_adjust_solid_spacing` leaves the integer spacing
unchanged. Its Rust destination is
`crates/ares-core/src/fill/rectilinear/surface.rs` (`fill_surface`); the upstream
witness is the solid-infill `;WIDTH`/E behavior at 100% density. All other
changed behavior is inventoried for its owning source package and is not claimed
ported by this baseline.

The upstream `95997277` dependency change removes the vendored expat copies and
pins expat 2.10.0 with its entity-amplification guard from the deps build. Reference
programs built from v2.5.5 must use that same expat version.

## Complete changed-file inventory

Rows are file-level ownership assignments, not claims that all touched behavior is
ported or a plan to port everything at once. Rust paths are relative to
`crates/ares-core/src/` unless another crate is named. Existing Ares scaffolding
that differs from a cited upstream concept remains a temporary compatibility shell,
not an Ares-owned pipeline design to extend.

| Upstream file | Source boundary | Rust destination or explicit deferral |
|---|---|---|
| `src/OrcaSlicer.cpp` | CLI and application entry | `crates/ares-cli` argument/project setup and `crates/ares-core/src/options`, `project`; desktop GUI/Wayland/log startup hooks remain deferred. |
| `src/libslic3r/AppConfig.cpp` | Desktop application settings | Deferred: native desktop settings, network and printer-agent state; no core filesystem or UI dependency. |
| `src/libslic3r/AppConfig.hpp` | Desktop application settings | Deferred with `AppConfig.cpp`. |
| `src/libslic3r/Arachne/SkeletalTrapezoidation.cpp` | Arachne walls | `crates/ares-core/src/arachne/trapezoidation.rs`, `arachne/skeletal.rs`. |
| `src/libslic3r/Arachne/WallToolPaths.cpp` | Arachne walls | `crates/ares-core/src/arachne/wall_toolpaths.rs`. |
| `src/libslic3r/Arrange.cpp` | Arranging | `crates/ares-core/src/arrangement/arranger.rs`, `arrangement/arrange.rs`, `plater/arrange_job.rs`. |
| `src/libslic3r/Arrange.hpp` | Arranging | Matching arrangement boundary. |
| `src/libslic3r/BeltGCode.cpp` | Belt | `crates/ares-core/src/project_slice/belt` and belt emission boundary; belt execution remains a separate port slice. |
| `src/libslic3r/BeltTransform.cpp` | Belt | `crates/ares-core/src/project_slice/belt` transform boundary; belt execution remains deferred. |
| `src/libslic3r/BeltTransform.hpp` | Belt | Matching belt transform boundary. |
| `src/libslic3r/BuildVolume.cpp` | Build volume | `crates/ares-core/src/print/validate`, `options/printer_options.rs`, `project_slice/belt`. |
| `src/libslic3r/BuildVolume.hpp` | Build volume | Matching build-volume validation boundary. |
| `src/libslic3r/CMakeLists.txt` | Build/dependency | Upstream build only: require expat 2.10.0 from deps (commit `95997277`); no Rust destination. |
| `src/libslic3r/ConnectedBodies.cpp` | Assemblies | `crates/ares-core/src/cad/assembly.rs`, `cad/subset.rs` connected-body boundary. |
| `src/libslic3r/CutUtils.cpp` | Cut | `crates/ares-core/src/plater/cut.rs` and `plater/cut/*`. |
| `src/libslic3r/DropOldestQueue.hpp` | Desktop/network helper | Deferred: Bambu liveview queue helper; not part of byte-oriented core. |
| `src/libslic3r/EdgeGrid.hpp` | Geometry | `crates/ares-core/src/geometry/edge_grid.rs`. |
| `src/libslic3r/Extruder.cpp` | Emission/retraction | `crates/ares-core/src/extrusions.rs` and `project_slice/gcode_emit` retraction/prime boundary. |
| `src/libslic3r/Fill/Fill.cpp` | Fill | `crates/ares-core/src/fill`, `project_slice/group_fills`, `project_slice/fill_entities`. |
| `src/libslic3r/Fill/FillAdaptive.cpp` | Fill | `crates/ares-core/src/fill/adaptive`. |
| `src/libslic3r/Fill/FillBase.cpp` | Fill | `crates/ares-core/src/fill.rs`, `fill/multiline.rs`, `project_slice/fill_entities`. |
| `src/libslic3r/Fill/FillBase.hpp` | Fill | Matching fill-base boundary. |
| `src/libslic3r/Fill/FillCornerSmoothing.cpp` | Fill | `crates/ares-core/src/fill/corner_smoothing.rs`, `fill/plane_path/smoothing.rs`. |
| `src/libslic3r/Fill/FillCornerSmoothing.hpp` | Fill | Matching corner-smoothing boundary. |
| `src/libslic3r/Fill/FillCrossHatch.cpp` | Fill | `crates/ares-core/src/fill/cross_hatch.rs`. |
| `src/libslic3r/Fill/FillHoneycomb.cpp` | Fill | `crates/ares-core/src/fill/honeycomb.rs`. |
| `src/libslic3r/Fill/FillLightning.cpp` | Fill | `crates/ares-core/src/fill/lightning.rs`. |
| `src/libslic3r/Fill/FillPlanePath.cpp` | Fill | `crates/ares-core/src/fill/plane_path.rs`, `fill/plane_path/*`. |
| `src/libslic3r/Fill/FillPlanePath.hpp` | Fill | Matching plane-path boundary. |
| `src/libslic3r/Fill/FillRectilinear.cpp` | Fill | `crates/ares-core/src/fill/rectilinear/*`; `0f78da86` lands in `fill/rectilinear/surface.rs`. |
| `src/libslic3r/Flow.cpp` | Flow/extrusion width | `crates/ares-core/src/project_slice/perimeters/flow.rs`, `perimeters/types.rs`. |
| `src/libslic3r/Format/bbs_3mf.cpp` | 3MF format | `crates/ares-core/src/project/load`, `project/archive`, `project/export`, `project/model_settings`; native backup callbacks remain deferred. |
| `src/libslic3r/Format/objparser.cpp` | OBJ format | `crates/ares-core/src/project/obj`, with locale-independent number parsing in `project/json_float.rs`. |
| `src/libslic3r/FramePacer.hpp` | Desktop/network helper | Deferred: Bambu liveview pacing helper; not part of core. |
| `src/libslic3r/GCode.cpp` | G-code emission | `crates/ares-core/src/project_slice/gcode_emit` (travel/lift, extrusion, towers, calibration, chamber/bed emission). |
| `src/libslic3r/GCode.hpp` | G-code emission | Matching exporter state boundary. |
| `src/libslic3r/GCode/ExtrusionProcessor.hpp` | G-code emission | `crates/ares-core/src/project_slice/gcode_emit` overhang/extrusion processing. |
| `src/libslic3r/GCode/GCodeProcessor.cpp` | G-code processor | `crates/ares-core/src/gcode_processor.rs`, `project_slice/gcode_emit/processor`. |
| `src/libslic3r/GCode/GCodeProcessor.hpp` | G-code processor | Core processor types and rendering-neutral `ares-vgcode` data; no Native viewer runtime. |
| `src/libslic3r/GCode/SeamPlacer.cpp` | G-code seams | `crates/ares-core/src/project_slice/seam_placement`. |
| `src/libslic3r/GCode/ToolOrdering.cpp` | Tool ordering | `crates/ares-core/src/project_slice/gcode_emit/tool_ordering`. |
| `src/libslic3r/GCode/ToolOrdering.hpp` | Tool ordering | Matching tool-ordering boundary. |
| `src/libslic3r/GCode/WipeTower.hpp` | Prime tower | `crates/ares-core/src/project_slice/gcode_emit/wipe_tower`. |
| `src/libslic3r/GCode/WipeTower2.cpp` | Prime tower | `crates/ares-core/src/project_slice/gcode_emit/wipe_tower`. |
| `src/libslic3r/GCode/WipeTowerEstimate.cpp` | Prime tower | `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/estimate`. |
| `src/libslic3r/GCode/WipeTowerEstimate.hpp` | Prime tower | Matching tower-estimate boundary. |
| `src/libslic3r/GCodeWriter.cpp` | G-code writer | `crates/ares-core/src/project_slice/gcode_emit/motion`, `gcode_emit/motion/travel`. |
| `src/libslic3r/IMEXHelpers.cpp` | IMEX/tool numbering | `crates/ares-core/src/arrangement/imex.rs`, `project_slice/gcode_emit/tool_ordering`. |
| `src/libslic3r/IMEXHelpers.hpp` | IMEX/tool numbering | Matching IMEX helper boundary. |
| `src/libslic3r/Layer.cpp` | Layers/bridges | `crates/ares-core/src/project_slice/region_slices`, bridge anchoring. |
| `src/libslic3r/Layer.hpp` | Layers/bridges | Matching layer boundary. |
| `src/libslic3r/LayerRegion.cpp` | Layers/bridges | `crates/ares-core/src/project_slice/region_slices`. |
| `src/libslic3r/LocalesUtils.cpp` | Locale helpers | `crates/ares-core/src/project/obj` number parsing and `project/json_float.rs`; locale-independent Rust parsing. |
| `src/libslic3r/LocalesUtils.hpp` | Locale helpers | Matching parsing boundary. |
| `src/libslic3r/MaterialType.cpp` | Filament materials | `crates/ares-core/src/options/filament_type.rs`. |
| `src/libslic3r/Measure.cpp` | Measuring tool | Deferred desktop measuring interaction; no core slicing destination. |
| `src/libslic3r/Model.cpp` | Model/project | `crates/ares-core/src/model.rs`, `project/domain`, `project/import`, `options/object_options`. |
| `src/libslic3r/Model.hpp` | Model/project | Matching model/domain boundary. |
| `src/libslic3r/ParameterUtils.cpp` | Configuration/presets | `crates/ares-core/src/options/update_printer_extruders.rs`, `options/project_variants.rs`, `profiles`. |
| `src/libslic3r/ParameterUtils.hpp` | Configuration/presets | Matching parameter-utility boundary. |
| `src/libslic3r/PerimeterGenerator.cpp` | Walls/perimeters | `crates/ares-core/src/project_slice/perimeters/classic`, `project_slice/perimeters`. |
| `src/libslic3r/Preset.cpp` | Presets | `crates/ares-core/src/profiles/catalog`, `profiles/composition`, `profiles/compatible`, `profiles/project_refresh`. |
| `src/libslic3r/Preset.hpp` | Presets | Matching preset data boundary. |
| `src/libslic3r/PresetBundle.cpp` | Presets | `crates/ares-core/src/profiles/catalog`, `profiles/import`, `profiles/composition`, `profiles/project_selection`; device/network publishing remains deferred. |
| `src/libslic3r/PresetBundle.hpp` | Presets | Matching bundle data boundary; publishing/device runtime deferred. |
| `src/libslic3r/Print.cpp` | Print validation/slicing | `crates/ares-core/src/print/validate`, `project_slice` (slices, shared layers, towers, shrinkage); IMEX/belt slices owned by their boundaries. |
| `src/libslic3r/Print.hpp` | Print validation/slicing | Matching bounded print state boundary. |
| `src/libslic3r/PrintApply.cpp` | Configuration apply | `crates/ares-core/src/print_apply`, `options/project_variants`, `project/effective_config`. |
| `src/libslic3r/PrintConfig.cpp` | Configuration definitions | `crates/ares-core/src/options/registry` and typed option modules; profile/resource values belong to the profile tree. |
| `src/libslic3r/PrintConfig.hpp` | Configuration definitions | Matching typed option definitions in `crates/ares-core/src/options`. |
| `src/libslic3r/PrintObject.cpp` | Print object | `crates/ares-core/src/project_slice/prepare_infill`, `project_slice/support_material`, `project_slice/region_slices`. |
| `src/libslic3r/PrintObjectSlice.cpp` | Print object slicing | `crates/ares-core/src/project_slice/region_slices`, `project_slice/compensation`. |
| `src/libslic3r/Slicing.cpp` | Slicing parameters | `crates/ares-core/src/project_slice/planning`, `project_slice/compensation`. |
| `src/libslic3r/Support/SupportCommon.cpp` | Supports | `crates/ares-core/src/project_slice/support_material` and tree support common helpers. |
| `src/libslic3r/Support/SupportCommon.hpp` | Supports | Matching support-common boundary. |
| `src/libslic3r/Support/SupportMaterial.cpp` | Supports | `crates/ares-core/src/project_slice/support_material`. |
| `src/libslic3r/Support/TreeSupport.cpp` | Supports | `crates/ares-core/src/project_slice/support_material/tree/non_organic`. |
| `src/libslic3r/Support/TreeSupport3D.cpp` | Supports | `crates/ares-core/src/project_slice/support_material/tree/organic`. |
| `src/libslic3r/TextureToColor/ColorUtils.cpp` | Texture/facets | `crates/ares-core/src/project/obj/colour.rs`, `project/facets_annotation` texture colour boundary. |
| `src/libslic3r/Utils.hpp` | Platform/CLI utilities | Deferred desktop WebKit/Wayland and logging helpers; core keeps no terminal/UI dependency. |
| `src/libslic3r/utils.cpp` | Platform/CLI utilities | Deferred desktop WebKit/Wayland and logging helpers; CLI adapter owns any terminal behavior. |
| `src/libvgcode/src/Layers.cpp` | libvgcode preview | `crates/ares-vgcode/src/layers.rs`, with G-code processor conversion in `crates/ares-core/src/gcode_processor`. |
| `src/libvgcode/src/Layers.hpp` | libvgcode preview | Matching `ares-vgcode` layer data boundary. |

## Upstream commits grouped by area

The commits below touch the cited core boundaries between `v2.5.0` and `v2.5.5`.
Historical source-citation comments elsewhere are not rewritten by this baseline;
new source citations use v2.5.5 hashes and line anchors.

### A. Configuration definitions and presets (PrintConfig, Preset, PresetBundle, ParameterUtils, MaterialType)

- `27ca4169` Fix filament sync showing a slot as another material (#17089) -- Preset.cpp +3/-3, Preset.hpp +2/-2; 4 window files
- `6b0d8048` Ignore a Print Sequence Count That Does Not Match Its Values (#17243) -- ParameterUtils.cpp +12/-4
- `4adf1e9f` Copy per-nozzle settings to every tool of a toolchanger, and choose which unsaved changes to keep (#17461) -- ParameterUtils.cpp +52/-0, ParameterUtils.hpp +4/-0, PrintConfig.cpp +2/-0; 6 window files
- `529d3b7f` Keep a filament's compatible printers when a project loads its edits (#17770) -- Preset.cpp +9/-0
- `d4d6d751` Keep a process's compatible printers when a project stores no list (#17833) -- Preset.cpp +2/-2, PresetBundle.cpp +7/-0
- `f397dfb7` Keep user filament presets when reopening multi-filament 3MF projects (#18277) -- OrcaSlicer.cpp +2/-6, GCode.cpp +1/-0, PresetBundle.cpp +222/-2, PrintConfig.cpp +30/-4, PrintConfig.hpp +3/-1
- `f83adfea` Copy the last physical filament when a filament is added -- PresetBundle.cpp +8/-3
- `97d9881a` Keep the flush multiplier when viewing a G-code file -- PresetBundle.cpp +19/-6
- `2c8b6cd2` Fix: nozzle variant pick does nothing on user printer profiles (#17659) -- PresetBundle.cpp +61/-0, PresetBundle.hpp +5/-0; 1 window files
- `c8573bb5` Load a user preset that inherits another user preset from the same directory (#17782) -- Preset.cpp +103/-35, Preset.hpp +8/-2
- `9219196c` fix: preserve invalid user preset files instead of deleting them on load error (#17936) -- Preset.cpp +3/-32, Preset.hpp +1/-4
- `2cbbc6ed` Back up what a linked preset folder holds instead of linking to it again (#18509) -- PresetBundle.cpp +34/-6
- `a27dea0d` Bring the out of range bundled profile values inside their option's range (#18020) -- PrintConfig.cpp +3/-3; 9 resource files
- `ead451c8` Add PrintaLot Sensaflex (TPS) profiles and the TPS filament type (#18221) -- MaterialType.cpp +1/-0; 6 resource files
- `66bd02fe` Stop Print Plate Aborting When a Multi-Nozzle Printer Has No Physical Extruder Map (#17664) -- IMEXHelpers.cpp +0/-25, IMEXHelpers.hpp +6/-18, PresetBundle.cpp +9/-0, PresetBundle.hpp +6/-0, PrintConfig.cpp +14/-0, PrintConfig.hpp +15/-0; 3 window files
- `d3d00931` Fix small support perimeter settings set on objects and modifiers (#18451) -- Layer.cpp +0/-1, Model.cpp +9/-4, PrintConfig.hpp +3/-2
- `d81a651e` Save each rack hotend's own diameter in slice_info (#18414) -- Format/bbs_3mf.cpp +1/-4, PrintConfig.cpp +15/-0, PrintConfig.hpp +5/-0
- `24752a2c` Fix the Crash When the Per-Extruder Printable Areas Do Not Overlap (#17439) -- Print.cpp +5/-1, PrintConfig.cpp +33/-35, PrintConfig.hpp +4/-1; 3 window files

### B. Command line (OrcaSlicer.cpp, PrintApply parts that only the command line reaches)

- `2dff8748` Write One Nozzle Volume Type per Nozzle From the CLI (#17440) -- OrcaSlicer.cpp +30/-32
- `7dd4bbb9` Fix CLI crash when filament presets set no diameter (#16911) -- OrcaSlicer.cpp +7/-0; 1 window files
- `862ded4b` Keep every object when the CLI moves a project's plates to a new bed (#17897) -- OrcaSlicer.cpp +11/-0
- `7bedd6b4` Read a filament the CLI filament map leaves out as nozzle 1 -- OrcaSlicer.cpp +3/-1
- `e64d6e79` Fix filaments after the first using filament 1's settings (#17779) -- OrcaSlicer.cpp +2/-0, PrintConfig.cpp +14/-0, PrintConfig.hpp +5/-0
- `eac1ffe2` CLI: default curr_bed_type from the printer, as the GUI does (#15598) -- OrcaSlicer.cpp +23/-0, Preset.cpp +3/-1
- `f0d47f3f` Fix a CLI crash when slicing with a self-contained multi-nozzle preset (#18511) -- OrcaSlicer.cpp +23/-14
- `8ad87f1b` Bound Out-of-Range filament_map and physical_extruder_map Values (#17476) -- OrcaSlicer.cpp +6/-0, GCode.cpp +4/-1, PrintApply.cpp +18/-0
- `22efbc52` Fix crash slicing after a printer switch leaves fewer filaments (#17774) -- PrintApply.cpp +6/-0; 1 window files
- `3de99348` Use WebKit's Shared-Memory Transport on Wayland Outside the Flatpak (#17399) -- OrcaSlicer.cpp +39/-23, Utils.hpp +5/-0, utils.cpp +28/-0; 2 window files
- `3337e95f` Fix startup crash when the log file cannot be opened (#18367) -- utils.cpp +24/-17; 1 window files

### C. Prime towers, tool ordering, tower and temperature checks (ToolOrdering, WipeTower*, Print.cpp checks, processor tower accounting)

- `135f383e` Join Precise-Z Sliver Layers to the Prime Tower Layer Below (#17204) -- GCode.cpp +28/-9, GCode.hpp +6/-1, GCode/ToolOrdering.cpp +48/-5, GCode/ToolOrdering.hpp +7/-0, Print.cpp +4/-4
- `8288976d` Fix gap infill printing with the outer wall filament with classic walls (#17229) -- GCode/ToolOrdering.cpp +3/-1
- `aadcff35` Check the prime tower requirements only when a tower is printed (#16999) -- Print.cpp +121/-75, Print.hpp +8/-0; 1 window files
- `a4faf61d` Keep the final wipe-tower unload for ramming printers when the tower stops short (#15917) -- Print.cpp +6/-3
- `0153b74f` Skip the Final Wipe-Tower Unload on Toolchangers When the Tower Stops Short (#17496) -- Print.cpp +7/-5
- `888e3151` Fix Crash (access violation) instead of the "empty first layer" (#17565) -- GCode/WipeTower2.cpp +2/-1
- `f207dfe7` Fix prime tower slicing failure in print by object mode with multi-instances (#17918) -- GCode/WipeTowerEstimate.cpp +2/-4, GCode/WipeTowerEstimate.hpp +3/-2, PrintApply.cpp +2/-2; 3 window files
- `6b94c488` Skip the double retract & unretract at the Type 2 wipe tower before a change without ramming (#18433) -- GCode.cpp +5/-2, GCode/WipeTower.hpp +2/-0, GCode/WipeTower2.cpp +3/-1
- `7c74e7d6` Put support-only filaments on the X2D's Bowden nozzle (#18154) -- GCode/ToolOrdering.cpp +40/-7, PrintApply.cpp +11/-0, PrintConfig.hpp +1/-2
- `767e4008` Fix incorrect prime tower filament use estimate for MMU3 and similar printers config. (#18260) -- GCode/GCodeProcessor.cpp +81/-12, GCode/GCodeProcessor.hpp +12/-0
- `b4f0b41b` fix: Toolchanger prime tower accounting (#18097) -- GCode/GCodeProcessor.cpp +1/-0
- `b8b5b1cc` Travel to the Type 1 tower when nothing else moves the head there (#18538) -- GCode.cpp +8/-5
- `ae457191` Stop Reading an Uninitialised Position When Routing Back to the Type 1 Wipe Tower (#17930) -- GCode.cpp +7/-1
- `43c34c8c` Slice with a bed temperature of 0 on printers other than Bambu Lab (#18109) -- Print.cpp +23/-23; 1 window files

### D. G-code emission (GCode.cpp, GCodeWriter, Extruder, SeamPlacer)

- `3eb2d3ca` Travel back from a lift at the lifted height, then descend (#16933) -- GCode.cpp +22/-26, GCodeWriter.cpp +16/-9
- `90979fda` Write the T command before filament start G-code when only the first filament prints (#14763) -- GCode.cpp +21/-11
- `ba381234` Fix overhang speeds measured against a stale layer after skipped layers (#16861) -- GCode.cpp +10/-13, GCode/ExtrusionProcessor.hpp +5/-5
- `ee9f41a5` Start the Last Fill Role Empty So a Top-Only Lift Never Lifts the First Travel (#17949) -- GCode.hpp +1/-0
- `a8478abf` By object: travel to the next object at the height a filament change lifted to (#18153) -- GCode.cpp +6/-1
- `35e3c42f` Only write chamber temperature commands when the printer supports it (#17353) -- GCode.cpp +3/-0, Print.cpp +1/-0; 112 resource files
- `ef8348ff` Omit bed_temperature_formula for non-BBL printers and add tests (#15067) -- GCode.cpp +5/-1
- `2e6c851d` Prime the Extra Length on Restart Only After a Retraction (#18062) -- Extruder.cpp +11/-4
- `eee08faf` Fix pressure advance being set to 0 on Anycubic's Klipper firmware (#18413) -- GCodeWriter.cpp +3/-1
- `90efeee3` Stop Staggered Inner Seams Hanging G-code Export at a Hairpin Corner (#17731) -- GCode/SeamPlacer.cpp +7/-1
- `d1a03c18` Write the pressure advance pattern's object definition in the printer's own flavor (#18459) -- GCode.cpp +14/-9, GCode.hpp +4/-0
- `d993aaf4` Define the pressure advance pattern's objects by the names its markers use (#18469) -- GCode.cpp +38/-35

### E. G-code processor and libvgcode

- `a6187a66` Show RepRapFirmware G10 temperature changes in the G-code preview (#17464) -- GCode/GCodeProcessor.cpp +15/-1
- `a6433c4e` Report the first layer time in the estimated-first-layer-time comment (#17328) -- GCode/GCodeProcessor.cpp +1/-1
- `f1957297` Fix: uninitialized Pressure Advance value in G-code preview (#17746) -- GCode/GCodeProcessor.cpp +1/-0
- `bf41994f` Time Bambu Lab Arcs as Smooth Moves (#17591) -- GCode/GCodeProcessor.cpp +30/-2, GCode/GCodeProcessor.hpp +12/-0
- `3ba8b24a` Process indented virtual commands and tags in G-code like unindented ones (#17993) -- GCode/GCodeProcessor.cpp +11/-2
- `04a79b69` Handle Klipper SAVE_GCODE_STATE / RESTORE_GCODE_STATE in the G-code preview (#18006) -- GCode/GCodeProcessor.cpp +73/-0, GCode/GCodeProcessor.hpp +19/-0
- `ea75bf0e` Fix the 0 °C preview temperature when start G-code turns off another tool's heater (#18391) -- GCode/GCodeProcessor.cpp +24/-15, GCode/GCodeProcessor.hpp +5/-0
- `e814fc2d` Keep M73 out of the G-code with several pauses when it is disabled (#18658) -- GCode/GCodeProcessor.cpp +3/-1
- `e12a90fa` Keep a layer's filament colors when its pause is part of a filament change (#18185) -- libvgcode/Layers.cpp +26/-2, libvgcode/Layers.hpp +9/-2

### F1. Walls, slices, shared layers, regions

- `7e5c60ff` Fix false spiral vase material error for height range overrides (#17143) -- Print.cpp +6/-12, PrintObjectSlice.cpp +0/-1
- `e2c63b71` Apply the Z shrinkage compensation to height ranges (#16491) -- PrintApply.cpp +18/-3, Slicing.cpp +1/-1
- `0b990553` Fix spiral vase slicing with height ranges (#17154) -- PrintObjectSlice.cpp +12/-6
- `26730619` Do not share slices between objects whose height ranges differ (#17279) -- Print.cpp +9/-0
- `65f51d61` Fix objects printing in the wrong place when identical objects share sliced layers (#17183) -- Print.cpp +4/-0
- `cb63c15a` Fix top surface printing over inner walls with only one wall on top (#17597) -- PerimeterGenerator.cpp +35/-43
- `838f86d9` Stop Arachne's Outline Simplification From Placing Vertices Metres Away (#17599) -- Arachne/WallToolPaths.cpp +3/-2
- `7ac89001` Skip Arachne Toolpaths When the Voronoi Diagram Cannot Be Repaired (#17600) -- Arachne/SkeletalTrapezoidation.cpp +7/-0
- `e0c162b3` Fix solid infill printed over Arachne walls on some layers (#18675) -- Arachne/SkeletalTrapezoidation.cpp +1/-4
- `765825fe` Fix "Line width too small" when the layer height equals the nozzle diameter (#17643) -- Flow.cpp +1/-1, Print.cpp +9/-2
- `62f4cf25` Allow spiral vase on a model painted all over with one filament (#17073) -- Model.cpp +8/-0, Model.hpp +2/-0, Print.cpp +19/-1
- `f929fe93` fix: use filament shrinkage on models painted all over with one filament (#18065) -- Print.cpp +22/-19, Print.hpp +1/-0, PrintApply.cpp +5/-3
- `01e2fb41` Fix first-layer bounding boxes for grouped print instances (#17885) -- Print.cpp +10/-6
- `02d4b383` Drop X/Y size compensation when fuzzy skin painting applies (#18136) -- PrintObjectSlice.cpp +25/-21
- `f6603413` Keep fuzzy skin off when its parameters are out of range -- PrintObject.cpp +3/-2
- `56ce5b92` Leave out the first cell of a grid line when it is outside the grid -- EdgeGrid.hpp +4/-2

### F2. Bridges, infill, supports

- `f61af3dd` Fix bridges in a different filament not anchored on their neighbours (#17382) -- Layer.cpp +206/-2, Layer.hpp +2/-0, LayerRegion.cpp +15/-5, PrintObject.cpp +27/-9
- `7268c554` Fix holes next to the extra internal bridge layer (#18011) -- PrintObject.cpp +17/-7
- `0f78da86` Fix solid infill slicing when line width equals layer height (#18543) -- Fill/FillRectilinear.cpp +4/-1
- `5863a8d3` Fix multiline infill paths that start mid-line and end on themselves (#17341) -- Fill/FillAdaptive.cpp +1/-0, Fill/FillBase.cpp +6/-0, Fill/FillBase.hpp +2/-0, Fill/FillCrossHatch.cpp +1/-0, Fill/FillHoneycomb.cpp +1/-0, Fill/FillLightning.cpp +1/-0, Fill/FillPlanePath.cpp +1/-0, Fill/FillRectilinear.cpp +3/-0
- `8eb8230a` Split smoothed infill corners no finer than 5 microns (#17630) -- Fill/FillBase.hpp +1/-1, Fill/FillCornerSmoothing.cpp +7/-0, Fill/FillCornerSmoothing.hpp +5/-2, Fill/FillPlanePath.cpp +2/-1, Fill/FillPlanePath.hpp +1/-0
- `1a2d5af0` Keep a modifier's sparse infill flow ratio on its own infill (#17994) -- Fill/Fill.cpp +10/-2, PrintObject.cpp +3/-2
- `efa35331` Fix crash in infill combination with a raft (#18279) -- PrintObject.cpp +3/-2
- `8bb4fe76` Regenerate the supports when the walls they depend on change (#18618) -- Print.hpp +2/-0, PrintObject.cpp +17/-2
- `ebff7f7c` Keep Tree Hybrid's Expanded First Layer on the Bed (#17700) -- Support/TreeSupport.cpp +1/-1
- `1c0c8bc9` Honor “On build plate only” for normal support enforcers (#18113) -- Support/SupportMaterial.cpp +10/-58
- `52329366` Fix grid support losing a fill line below another support (#18352) -- Support/SupportMaterial.cpp +2/-1
- `19c9bc44` fix: support interface ironing has no effect for Tree Slim/Strong/Hybrid (#15159) -- Support/SupportCommon.cpp +22/-18, Support/SupportCommon.hpp +15/-0, Support/TreeSupport.cpp +47/-5
- `aac68d37` Fix missing support on the first layer of oraginc trees (#18270) -- Support/SupportCommon.cpp +2/-1, Support/TreeSupport3D.cpp +26/-0

### G. Arranging, belt, IMEX, cut, formats, texture

- `8bb72a03` Arrange items almost as wide as the bed again (#17416) -- OrcaSlicer.cpp +2/-8, Arrange.cpp +127/-42, Arrange.hpp +4/-0, PrintConfig.cpp +15/-8; 1 window files
- `9f6874bb` Keep arranged objects clear of a compacted prime tower (#17304) -- Arrange.cpp +38/-0, Arrange.hpp +13/-0; 4 window files
- `5e713c6e` Fix belt printer G-code shifted by the plate spacing on second-row plates (#18602) -- BeltGCode.cpp +6/-5, Print.hpp +1/-0, PrintApply.cpp +5/-3, PrintObjectSlice.cpp +2/-1
- `cb966ef9` Let a Belt Printer's Infinite Y Axis Accept Parts Past the Bed's Far Edge (#17435) -- OrcaSlicer.cpp +2/-0, BeltTransform.cpp +16/-0, BeltTransform.hpp +10/-0, BuildVolume.cpp +2/-0, BuildVolume.hpp +28/-0, GCode/GCodeProcessor.cpp +12/-0, GCode/GCodeProcessor.hpp +4/-0, Print.cpp +1/-1, PrintConfig.cpp +2/-3; 5 window files
- `1239bdad` Number IDEX/IQEX tools from 1 like the sidebar (#16959) -- IMEXHelpers.cpp +6/-6, IMEXHelpers.hpp +1/-1, Print.cpp +3/-3, PrintConfig.cpp +2/-2; 4 window files
- `691b3ce3` Preserve each instance's Z rotation after a cut (#17995) -- CutUtils.cpp +20/-38
- `42f7edd3` Fix plate skirt start point not saved to 3mf (#17457) -- Format/bbs_3mf.cpp +13/-0
- `2517ca00` Fix text floating off copies of an object in Bambu Studio projects (#17942) -- Format/bbs_3mf.cpp +2/-1
- `d1e7e846` Fix OBJ import on macOS 13.3 to 14.0 when the UI language uses a decimal comma (#17851) -- Format/objparser.cpp +37/-37, LocalesUtils.cpp +13/-0, LocalesUtils.hpp +3/-0
- `140a77de` Speed up finding the connected bodies of assemblies with large islands (#17967) -- ConnectedBodies.cpp +69/-39
- `bde92819` Trace texture color boundaries without recursion -- TextureToColor/ColorUtils.cpp +22/-18
- `95997277` Pin expat to 2.10.0 and restore its entity-amplification guard (#17290) -- CMakeLists.txt +5/-0
- `e0ae5146` Fix: Result of mesh boolean not uses correct position (#18014) -- Model.cpp +13/-0, Model.hpp +3/-0; 1 window files

### H. Version identity, pins, profile tree, reference programs, CI, web data

- `79cdd048` Set the version to 2.5.1-rc

### Measuring

- `016d9aad` Fix Measure geometry after nonuniform scaling (#17549) -- Measure.cpp +1/-3; 2 window files

### -. No Ares counterpart (desktop, network, printer agents); only confirm in the inventory

- `6b754257` Trust the per-printer CA file for Bambu LAN connections (#17062) -- AppConfig.cpp +4/-0, AppConfig.hpp +4/-1; 7 window files
- `6b033d70` Keep Bambu LAN printers saved before printer agents in the Device tab (#17468) -- AppConfig.cpp +5/-0, AppConfig.hpp +1/-1
- `f7711ff0` Load startup plugins after the presets are loaded (#17873) -- PresetBundle.cpp +3/-2; 1 window files
- `3bb8a644` Don't call the backup callback after the main window cleared it -- Format/bbs_3mf.cpp +4/-3
- `818948ab` Announce backup tasks queued while the main window was rebuilt -- Format/bbs_3mf.cpp +3/-0
- `67dc0aab` Fix cloud features staying off after login when the setup wizard was closed (#15265) -- AppConfig.cpp +2/-2, AppConfig.hpp +5/-0; 1 window files
- `558bc7bb` Don't hang on exit when the backup thread died holding its lock -- Format/bbs_3mf.cpp +8/-0
- `81ed7328` Stop the Bambu Liveview From Falling Further Behind (#17477) -- CMakeLists.txt +2/-0, DropOldestQueue.hpp +71/-0, FramePacer.hpp +64/-0; 2 window files
- `8784144c` fix: correct Creality LAN host, Moonraker port and K2 model recognition (#18529) -- AppConfig.cpp +4/-0, AppConfig.hpp +6/-1; 11 window files
