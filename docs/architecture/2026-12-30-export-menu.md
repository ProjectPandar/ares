# OrcaSlicer 2.5.5 export menus against the page

Base: `998f159e04` (`coord/join-10c-1230`). Reference: OrcaSlicer 2.5.5 sources
in the pinned oracle tree. Scope: the File > Export submenu and the object /
multi-selection export entries. Mesh Boolean stays with TODO 734; only the
export rows are compared here. The page already carries the STL variants,
Generic 3MF and toolpaths OBJ slices (`976d29a2f9`, `865297d2e4`,
`d482970bb0`); the remaining export gap is DRC, plus the separate Preset Bundle
dialog.

## Sources

- `OrcaSlicer/src/slic3r/GUI/MainFrame.cpp:3030-3181` (`init_menubar_as_editor`
  File > Export, lines 3142-3181); `:2034-2114` (`can_export_model`,
  `can_export_toolpaths`, `can_export_gcode`, `can_export_all_gcode`,
  `can_send_gcode`); `:3922-3945` (gcode-viewer menu, disabled in BBL builds);
  `:4012-4015` (`export_config`); `:2062-2096` for the sliced-file predicates.
- `OrcaSlicer/src/slic3r/GUI/GUI_Factories.cpp:1075-1115`
  (`append_menu_item_export_stl`, `append_menu_item_export_drc`);
  `:1436-1456` (`append_menu_item_more`); `:1728-1757`
  (`create_common_object_menu`); `:1805-1810` (object menu More submenu);
  `:2240-2265` (multi-selection menu More submenu).
- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:10507-10640`
  (`get_export_file_path`, `get_export_file`); `:19560-19645`
  (`export_gcode`); `:19660-19663` (`send_to_printer`); `:19666-19786`
  (`export_gcode_3mf`); `:19788-19794` (`export_core_3mf`); `:20151-20411`
  (`export_stl`, including `FT_DRC`); `:20845-20859`
  (`export_toolpaths_to_obj`); `:13983-13998` (`on_action_send_to_printer`).
- `OrcaSlicer/src/libslic3r/Format/DRC.cpp:127-177` (`store_drc`);
  `DRC.hpp:8-21`; `OrcaSlicer/src/slic3r/GUI/Preferences.cpp:1786-1795`
  (`drc_bits`); `OrcaSlicer/src/libslic3r/AppConfig.cpp:394-395`.
- `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:2589-2598`
  (`can_export_toolpaths`), `:2794-3110` (`ToolpathsObjExporter`,
  `export_toolpaths_to_obj`).
- Ares join tree: `web/app/src/shell/FileMenu.tsx:134-173`,
  `web/app/src/sidebar/ObjectMenuStlExport.tsx:1-65`,
  `web/app/src/state/exports.ts:50-190`,
  `web/app/src/state/toolpathExport.ts:1-45`,
  `crates/ares-core/src/plater/export.rs:1-42`,
  `crates/ares-core/src/plater/save.rs:30-130`,
  `crates/ares-core/src/project/drc.rs:1-125`,
  `crates/ares-wasm/src/toolpaths_obj.rs:1-85`, `Cargo.toml:21`.

## File > Export (MainFrame.cpp:3142-3181)

| Entry | Condition | File name rule / dialog | Options | Writes | Ares core today | Page today | Proposed slice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Export all objects as one STL... | `can_export_model`: plater exists and model has objects | `get_export_file(FT_STL)`: single full-object selection uses `object->get_export_filename()`, else project name, fallback selection / first printable / first object / `Untitled`; `.stl`; dialog "Export STL file:" | none; `export_stl()` defaults `extended=false, selection_only=false, multi_stls=false, file_type=FT_STL` | one binary STL of all objects, all instances, merged with model-part transforms; positive/negative CSG merge, warning and positive-only fallback if boolean fails | `PlaterSession::export_stl_all` (`window_stl/export_all`), wasm `PlaterSession.exportStl`; tests exist | implemented in FileMenu, enabled when `canExportModel`; downloads one STL | already present; no slice |
| Export all objects as STLs... | `can_export_model` | directory dialog "Choose a directory"; per object `get_save_file(dir, object->name)`: trim dots/spaces, strip known model extensions repeatedly, empty -> `object`, existing name -> `name(1)`; `.stl` | none | one STL per ModelObject (all instances merged, translated `-origin_translation`), written into the chosen directory | `PlaterSession::export_stl_all(..., multi_stls=true)` returns named entries; page wraps them in a zip | implemented; downloads `<stem>_STLs.zip` instead of a directory (browser single-download adaptation) | already present; keep zip adaptation |
| Export all objects as one DRC... | `can_export_model` | `get_export_file(FT_DRC)`: project name, else selection/first printable/first object/`Untitled` (FT_DRC has no FT_STL single-object special case); `.drc`; dialog "Export Draco file:" | `drc_bits` AppConfig (`DRC_BITS_DEFAULT=0` lossless, valid lossy 8..30 via Preferences "Quality level for Draco export"; no export-time dialog) | one Draco `.drc` mesh of all objects, same merged mesh path as STL; `store_drc(path, mesh, quality)` | DRC **decode** exists (`project/drc.rs`, `draco-core` decoder-only features); encoder API is in pinned `draco-core 2.6.0` but encoder features are off; no `store_drc` / wasm export | row shown disabled: "DRC export is not available yet." | **Slice A: DRC export** (File one/multi + object one/multi) |
| Export all objects as DRCs... | `can_export_model` | directory dialog; per object `get_save_file(dir, object->name)` with `.drc` | same `drc_bits` | one `.drc` per ModelObject, same per-object mesh as STLs | as above | row shown disabled | Slice A |
| Export Generic 3MF... | `can_export_model` | `get_export_file(FT_3MF)`: project filename `.3mf` or project name; dialog "Save file as" (title empty) | none; `export_3mf(path, SaveStrategy::Silence)`; no pictures/extra config | unsplit Generic 3MF (`3D/3dmodel.model`, no Orca extensions) | `PlaterSession::export_generic_3mf*` (`plater/save.rs`), wasm `exportGeneric3mf` | implemented in FileMenu, enabled when `canExportModel` | already present; no slice |
| Export plate sliced file... | `can_export_gcode`: plater/model nonempty, no export scheduled, current plate `is_slice_result_ready_for_print` | `background_process.output_filepath_for_project(project_filename(".3mf"))` with `.3mf` replaced by `.gcode.3mf`, folded UTF-8 to ASCII; dialog "Save Sliced file as:" | `SaveStrategy::Silence|SplitModel|WithGcode|SkipModel`, plus `WithStatistics` if `export_statistics`; current plate | `.gcode.3mf` with sliced G-code (current plate) | `PlaterSession::export_gcode_3mf_with_pictures` (`plater/save.rs`), wasm `exportSlicedFile` | implemented; `canExportSlicedFile(false)` uses slice readiness check; download `.gcode.3mf` | already present; note page name uses `<project>_plate_<n>.gcode.3mf` while native derives from filename template |
| Export all plate sliced file... | `can_export_all_gcode`: model nonempty, no export scheduled, all plate slice results ready for print | same project `.gcode.3mf` | same strategy; `plate_idx = PLATE_ALL_IDX` | `.gcode.3mf` containing all sliced plates | `export_gcode_3mf_with_pictures` with all plate ids/gcodes | implemented; `canExportSlicedFile(true)` checks every printable plate | already present |
| Export G-code... | `can_export_gcode` | `background_process.output_filepath_for_project` using `filename_format` template; default `{input_filename_base}_{filament_type[initial_tool]}_{print_time}.gcode`; folded ASCII; dialog "Save G-code file as:" (or "Save SLA file as:") | none; `export_gcode(false)` | current plate plain `.gcode` file (or SLA output) | core slice returns G-code; core `project_slice/gcode_emit/filename.rs` handles `filename_format` | implemented (`exportGcode`); downloads `<stem>_plate_<n>.gcode` | already present; page filename rule differs from native `filename_format` (track as filename follow-up, not an export gap) |
| Export toolpaths as OBJ... | `can_export_toolpaths`: FFF, preview shown, preview loaded, visible range has at least one extrusion vertex (`GCodeViewer::can_export_toolpaths`) | `get_export_file(FT_OBJ)`: generic selection/project/fallback name; `.obj`; dialog "Export OBJ file:"; writes sibling `<stem>.mtl` (`mtllib ./<stem>.mtl`) | none; `export_toolpaths_to_obj()`; GCodeViewer visible range (top-layer-only extends range start to full-range start); skips non-extrusion pairs; first/last/internal caps per `gcode_id`; per-vertex material colors; no dialog options | ASCII Wavefront OBJ (`v`/`vn`/`f`) plus MTL (`newmtl`, `Ka`, `Kd`, `Ks`) | `ares-vgcode::export_toolpaths_obj` + wasm `exportToolpathsObj` streaming deflate zip; `canExportToolpaths`; tests exist | implemented in FileMenu when preview shown, slice done and `canExportToolpaths`; downloads `<project>.obj.zip` containing `.obj` + `.mtl` | already present (TODO 733); no slice |
| Export Preset Bundle... | always (`[](){return true;}`); `export_config()` opens `ExportConfigsDialog` | dialog in `CreatePresetsDialog.cpp:3606-4345`: bundle/printer/filament/process cases; zip archives with selected presets and optional bed assets; user picks destination | export case, include bed assets, selected printer/profile; safe-field removal before writing | preset bundle zip/archive(s) | profile catalog parse/import exists; no preset-bundle archive export in core or wasm | row shown disabled: "Preset bundle export is not available yet." | separate slice after DRC (profile export, not model export); needs the four export cases from `ExportConfigsDialog` |
| Export &Toolpaths as OBJ... (gcode-viewer menu) | `can_export_toolpaths`; menu block is `#if 0` in BBL builds (`MainFrame.cpp:3922-3945`) | same as above | same | same | same | File > Export row above | covered by existing toolpaths OBJ slice |
| Send to Printer / Send G-code (toolbar, not File > Export) | `can_send_gcode`: plater/model nonempty and printer `print_host` nonempty (`MainFrame.cpp:2099-2114`); toolbar action opens `SendToPrinterDialog` or machine-select dialog | upload uses the current G-code file name (`gcodeFileName`) / plate selection | print host, upload job, current or all plates; local SD/network/cloud agents | sends G-code to printer/SD or uploads; not a local file export | `printHost.ts` and PrintHostDialogs in page; cloud send exists | page has Send to Printer dialog (cloud/network); no local SD path | not an export-menu gap; keep with print-host work |

## Object menu (GUI_Factories.cpp:1075-1115, 1436-1456, 1728-1810, 2240-2265)

`create_common_object_menu` adds Export as one STL and Export as one DRC for a
single object; `create_extra_object_menu` also adds the More submenu whose
`export_op` includes the same rows. Multi-selection menus add More with
`export_op=true` (full objects) or `false` (part/volume selection), so only full
objects/instances get export rows. A wipe tower is refused by `export_stl`
(`Plater.cpp:20189-20192`).

| Entry | Condition | File name rule | Options | Writes | Ares core today | Page today | Proposed slice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Export as one STL... | `selection.is_single_full_instance()` or `is_single_full_object()` (multi-selection: `is_multiple_full_instance()` / `is_multiple_full_object()`); volume selection excluded; wipe tower excluded | `get_export_file(FT_STL)` with single full object -> `object->get_export_filename()`, else selection/project fallback; `.stl`; dialog "Export STL file:" | none | selected object/instance mesh (single) or merged selected instances/objects (multi, `multi_stls=false`) | `PlaterSession::export_stl_selection`, `stlSelectionKind`; page `ObjectMenuStlExport`; tests exist | implemented directly in object/multi menu; disabled for volume/partial selection | already present |
| Export as STLs... | multiple full objects/instances only (`is_multiple_full_*`); absent for single selection | directory dialog; per object `get_save_file` `.stl` | none | one STL per selected object (multi_stls=true) | `export_stl_selection(..., multi_stls=true)`; page zip download | implemented for multiple full objects; zip adaptation | already present |
| Export as one DRC... | same single/multiple full-object selection predicates as STL | `get_export_file(FT_DRC)`: generic project/selection fallback (FT_DRC has no FT_STL special case); `.drc`; dialog "Export Draco file:" | `drc_bits` AppConfig | selected object/instance or merged selection as Draco mesh | decoder only (`project/drc.rs`); encoder available in `draco-core` behind features; no wasm export | **missing**: `ObjectMenuStlExport` has no DRC rows, enabled or disabled | Slice A |
| Export as DRCs... | multiple full objects/instances only | directory dialog; per object `get_save_file` `.drc` | `drc_bits` | one `.drc` per selected object | as above | **missing** | Slice A |

`Mesh Boolean` is a Modify/mesh entry in 2.5.5, not an export row; it stays with
TODO 734 as instructed. The page's object menu puts the STL rows directly in
the menu rather than under More; the export predicates match.

## DRC encoder row (extra detail)

| Item | 2.5.5 source / value | Port and parity |
| --- | --- | --- |
| Encoder call | `Plater::export_stl(..., FT_DRC)` reads `drc_bits` (`Plater.cpp:20158-20165`, default `0` from `DRC.hpp:8-10` / `AppConfig.cpp:394-395`; Preferences label "Quality level for Draco export", range 8..30, tooltip says 0 = lossless, 8..30 = lossy, `Preferences.cpp:1786-1795`) and calls `Slic3r::store_drc(path, &mesh, bits)` (`Plater.cpp:20409-20410`, `20384-20385`, `20401-20402`) | `store_drc` in `Format/DRC.cpp:127-177`: creates `draco::Mesh` with one `POSITION` attribute (`DT_FLOAT32`, 3 components, stride 12, not normalized), point count = mesh vertices, face count = mesh faces, `SetFace` in triangle order; then `Encoder encoder; encoder.SetSpeedOptions(speed, speed)` with `speed = DRC_SPEED_DEFAULT = 0` (`DRC.hpp:13`), `encoder.SetAttributeQuantization(POSITION, bits)`, `encoder.EncodeMeshToBuffer`; no normals/tex/generic attributes, no metadata, no explicit encoding-method/version/prediction option |
| Effective Draco settings | speed (0, 0) = highest compression; default EdgeBreaker method at speed 0 (valence traversal for speed < 5 in the Rust port; `draco-core` README/SUPPORT_MATRIX); quantization bits = `drc_bits` (0 lossless, 8..30 lossy); default bitstream version | `draco-core` 2.6.0 is already pinned in `Cargo.toml:21`, but Ares enables only `decoder`, `edgebreaker_valence_decode`, `legacy_bitstream_decode`; encoder path exists in the same crate behind `encoder`, `edgebreaker_valence_encode`, `legacy_bitstream_encode` |
| Rust port size | Upstream C++ 1.5.7 path is the Draco encoder chain (`compression/encode.*`, `compression/mesh/mesh_encoder.*`, `compression/mesh/mesh_edgebreaker_encoder*`, `compression/mesh/traverser/*`, `compression/attributes/*`, `attributes/attribute_quantization_transform.*`, `compression/bit_coders/*`, `compression/entropy/*`, `mesh/mesh.*`, `point_cloud/point_cloud.*`); OrcaSlicer does not vendor the source (`deps/Draco/Draco.cmake` downloads the 1.5.7 zip) | Already ported: `draco-core 2.6.0` has 28 encoder-related Rust files / 19,648 lines (whole crate: 86 files / 49,927 lines); no new Draco port is needed. Proposed Ares work is the ~100-line `store_drc`/options wrapper in `ares-core` plus wasm/page plumbing |
| Byte equality or round-trip | Draco is a compressed third-party bitstream; `store_drc` writes it and `load_drc` reads it (`DRC.cpp:39-124`) | `draco-core` targets byte-exact parity with C++ Draco 1.5.9; a 1.5.7 vs 1.5.9 `draco_encoder` check on a tetrahedron (`-qp 0 -cl 10`) produced identical 131-byte files. **Acceptance should be byte-for-byte against OrcaSlicer 2.5.5 native fixtures** (same positions/faces/options); if a fixture differs, first align speed/quantization/default-version options, and use decoded geometry equality only as a diagnostic — do not silently weaken the gate |

## Proposed slices

1. **Slice A — DRC export (File and object menus).** Enable the existing
   `draco-core` encoder features in `Cargo.toml`, add `store_drc` beside
   `project/drc.rs` using `EncoderOptions` speed 0 (`set_compression_level(10)`
   or explicit `encoding_speed=0`/`decoding_speed=0`), position quantization
   `drc_bits`, and `MeshEncoder`; add wasm `exportDrc`/selection methods with
   the same full-object predicates and `get_save_file` naming; enable the two
   File rows and add the two object-menu rows; add native-vs-Orca 2.5.5
   fixtures at `drc_bits` 0, 8 and 30, plus multi-object DRCs, checking bytes
   first and decoded geometry as the secondary check.
2. **Preset Bundle export (separate slice).** `ExportConfigsDialog` cases
   (bundle/printer/filament/process, safe-field stripping, optional bed
   assets, zip layout) are a profile-system feature, not a mesh export; keep
   the File row disabled until that slice.
3. Already implemented on this base and needing no new slice: STL variants
   (File and object menu), Generic 3MF, plate sliced files, G-code, toolpaths
   OBJ. The page's G-code/sliced filename rules differ from native
   `filename_format`; track that separately if exact filename parity is
   required.
