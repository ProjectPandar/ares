# Export file names (2.5.5)

Status: table for the window export names; target upstream OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). The core/page slices that make
Ares use the finished name are recorded at the end of this table.

## The original rule

`Plater::export_gcode` (`Plater.cpp:19560-19612`), `Plater::export_gcode_3mf`
(`Plater.cpp:19666-19749`) and `Plater::send_gcode_legacy`
(`Plater.cpp:21073-21283`) all ask
`BackgroundSlicingProcess::output_filepath_for_project`
(`BackgroundSlicingProcess.cpp:213-219`) for the suggested path. For a saved
project it passes the project directory and project stem; for an unsaved
project it passes an empty path, so the object placeholders use the first
object's input file or name (`PrintBase.cpp:37-79`). The chain is:

1. `Print::output_filename` (`Print.cpp:5746-5776`) puts `num_filaments`,
   `num_extruders`, `plate_name`, `plate_number` (two digits), `model_name`
   and `filament_name` (the first extruder's `filament_settings_id` before
   `@`) on the config, then calls
   `PrintBase::output_filename(filename_format, ".gcode", filename_base, &config)`.
   Once the slice is finished, the statistics config holds the real values
   (`PrintStatistics::config`, `Print.cpp:5920-5940`: `print_time` and its
   normal/silent aliases through `short_time` at `Utils.hpp:578-621`, used
   filament/volume/weight/cost/toolchange values); before finishing it holds
   the literal `{key}` placeholders (`PrintStatistics::placeholders`,
   `Print.cpp:5943-5951`).
2. `PrintBase::output_filename` (`PrintBase.cpp:81-103`) adds `version`,
   `timestamp`, `user` and the object placeholders, lets `filename_base`
   replace `input_filename`/`input_filename_base`, uses
   `input_filename_base + ".gcode"` when `filename_format` is empty, appends
   the default extension when the result has none, and reports
   `Processing of the filename_format template failed.` on a template error.
   The default `filename_format` is
   `{input_filename_base}_{filament_type[initial_tool]}_{print_time}.gcode`
   (`PrintConfig.cpp:5909-5914`).
3. `PrintStatistics::finalize_output_path` (`Print.cpp:5954-5968`) applies the
   real statistics again to the stem of the actual export/upload path
   (`BackgroundSlicingProcess.cpp:862,940,1005`).
4. `Plater.cpp` folds the suggested path through `fold_utf8_to_ascii` for the
   G-code dialog (`:19590`), the sliced-file dialog (`:19697`) and the print
   host dialog (`:21116`). `ASCIIFolding.cpp:1949-1972` folds Latin accents
   (`ü` -> `u`, `ß` -> `ss`) and leaves characters without a folding entry
   (for example Chinese characters) in place. The G-code dialog also loops
   over FAT-illegal filename characters (`Plater.cpp:19614-19624`); the
   sliced dialog instead appends `.3mf` when the chosen path does not end in
   `.3mf` (`Plater.cpp:19713-19716`).

## Window entries and Ares today

| Entry | 2.5.5 rule | Ares today | Proven window example |
|---|---|---|---|
| Export G-code (current plate) | `Plater::export_gcode` `Plater.cpp:19560-19612`; default `output_filepath_for_project` `:19580-19581`; fold `:19590`; dialog `:19603-19626`; written through `finalize_output_path` `BackgroundSlicingProcess.cpp:862,937-978` | Page: `gcodeFileName` `web/app/src/state/gcodeExport.ts:8-12` (`<project>_plate_<n>.gcode`); `exportGcode` `:27-30`; `exports.ts` / `FileMenu.tsx:161` use it. Core: `filename::render` `crates/ares-core/src/project_slice/gcode_emit/filename.rs:5-82`; statistics keys are literal `{key}` strings at `:52-71`; called at `orchestration.rs:227-229`; CLI only when output is a directory (`gcode_file_sink.rs:225-275`, `slice_plates.rs:197-202`, `direct_project.rs:255-260`) | `测试_grusse_PLA_10m31s.gcode` (Bambu X1C, saved project `测试_grüße.3mf`); `cube10_PLA_11m21s.gcode` (unsaved `cube10.stl`) |
| Export all G-codes | No separate window row: `MainFrame.cpp:3168-3170` exports the current plate. `get_export_gcode_filename(..., export_all)` (`Plater.cpp:14443-14480`) is used for print-host/send names (`SendToPrinter.cpp:1566-1573`, `SelectMachine.cpp:5488-5494`) | Page `TopBar.tsx:185-191` ("Export all") calls `exportAllGcode` `gcodeExport.ts:33-36`, one `gcodeFileName` per sliced plate | Not a window export; page only |
| Export plate sliced file (Ctrl+G) | `Plater::export_gcode_3mf(false)` `Plater.cpp:19666-19749`; default `:19684-19686`; `replace_extension(".gcode.3mf")` `:19696`; fold `:19697`; dialog `:19704-19716`; writer flags `:19730-19733` | Page `exports.ts:159-190`: current name `gcodeFileName(currentPlate).replace(/\.gcode$/, ".gcode.3mf")` `:183`; bytes from `plater.exportSlicedFile` `:179`; wasm `crates/ares-wasm/src/plater/export.rs:94-130`; core `project/export/sliced/window.rs` writes bytes with no finished name | `测试_grusse_PLA_10m31s.gcode.3mf`; Anycubic Kobra 3 0.4 nozzle: `kobra-0.4_PLA_0.16_6m58s.gcode.3mf`; unsaved: `cube10_PLA_11m21s.gcode.3mf` |
| Export all plate sliced file | Same `Plater::export_gcode_3mf(true)` `Plater.cpp:19666-19749`; `export_all` only changes the plate index `:19728-19729`; the suggested filename is still the current plate's `output_filepath_for_project` + `.gcode.3mf` | Page `exports.ts:181-183`: `${stem(selectedFile.name)}.gcode.3mf`; core `exportSlicedFile` receives every ready plate | `测试_grusse_PLA_10m31s.gcode.3mf` (same as current plate; no `_all`) |
| Send to printer / print host | `Plater::send_gcode_legacy` `Plater.cpp:21073-21283`; default `output_filepath_for_project` `:21106-21107`; fold `:21116`; `.gcode.3mf` when `use_3mf` `:21118-21119`; dialog `:21140-21260`; upload path finalized `BackgroundSlicingProcess.cpp:1005,1024`; SendToPrinter/SelectMachine use `get_export_gcode_filename` `Plater.cpp:14443-14480` | Page `printHost.ts:44-53`: Moonraker uses `gcodeFileName()` (`<stem>_plate_<n>.gcode`); Bambu uses `exportPlateSlicedFile` with filename `${project.stem}.3mf` and uploads `${project.stem}.gcode.3mf` `:51-53`; core wasm entry `crates/ares-wasm/src/lib.rs:122-139` | Not saved; dialog default follows the sliced-file example above |
| Export all objects as one STL / as STLs / DRC | `MainFrame.cpp:3144-3156` -> `Plater::export_stl` `Plater.cpp:20151-20450`; `get_export_file` `:10555-10650`, `get_export_file_path` `:10507-10552`; `get_save_file` strips model extensions and appends `.stl`/`.drc` plus `(n)` on collision `:20315-20342`; selected single object uses `ModelObject::get_export_filename` `Model.cpp:2618-2640` | Page `exports.ts:54-81`: single uses core `result.names[0]`; multi STLs ZIP `${stem(selectedFile.name)}_STLs.zip` `:72`; core `project/export_stl.rs:147,253` + `project/export_stl/geometry/mesh.rs:183-194` produce `obj_<index>_<name>.stl`; DRC is not available (`FileMenu.tsx:146-147`) | Not measured here |
| Export Generic 3MF | `Plater::export_core_3mf` `Plater.cpp:19788-19793`; `get_export_file(FT_3MF)` `:10555-10650` (project filename, else object/project suggestion) and `.3mf` replacement `:10595-10600` | Page `exports.ts:84-123`: download `${stem(selectedFile.name)}.3mf` `:117`; wasm returns bytes only | Not measured here |
| Save Project / Save Project as | `Plater::save_project` `Plater.cpp:16360-16400`: existing project filename `.3mf`, Save As uses `get_export_file(FT_3MF)` `:16368`; `get_project_filename` `:14433-14441` | Page `saveProject.ts:80-96,115-123`: `${projectStem(name ?? projectName, "Untitled")}.3mf`; `projectStem` `state/fileNames.ts:2-5` | Not measured here |
| Publish 3MF | `Plater::export_published_3mf` `Plater.cpp:19814-19829`; `get_export_file(..., published=true)` replaces extension with `.published.3mf` `:10595-10604` | Shortcut registry entry only (`web/app/src/shortcuts/shortcutTable.ts:75-77`); no File menu action yet | Not measured here |

## Proven examples

All runs used the 2.5.5 window through `~/ares-evidence/w35/todo752/gui-probe-752`
(`GUI_PROBE_DISPLAY` `:220-:223`, CPUs 48-51), with the template datadir and
`--project` set to the absolute project path. Screenshots and `result.json`
are under `~/ares-evidence/w35/todo752/runs/<run>/screenshots/`.

- `names-gcode` (`测试_grüße.3mf`, copied from `tests/parity/seam-paint/x1c-plain.3mf`,
  Bambu Lab X1 Carbon 0.4 nozzle, `filename_format` =
  `{input_filename_base}_{filament_type[0]}_{print_time}.gcode`):
  `Export G-code...` suggested `测试_grusse_PLA_10m31s.gcode`
  (`screenshots/gcode-dialog.png`); `Export plate sliced file...` suggested
  `测试_grusse_PLA_10m31s.gcode.3mf` (`screenshots/sliced-dialog.png`); the
  all-plates sliced dialog suggested the same name
  (`screenshots/all-sliced-dialog.png`). The project title kept `测试_grüße`;
  the filename folding turned `ü` into `u` and `ß` into `ss` and kept `测试`.
- `names-umlaut` (same project): `Export plate sliced file...` suggested
  `测试_grusse_PLA_10m31s.gcode.3mf`
  (`runs/names-umlaut/screenshots/sliced-dialog.png`); the Export submenu
  screenshot is `screenshots/export-submenu.png`.
- `names-kobra` (`kobra-0.4.3mf`, copied from
  `tests/parity/validation/kobra3-centered/0.4.3mf`, Anycubic Kobra 3 0.4
  nozzle, `filename_format` =
  `{input_filename_base}_{filament_type[0]}_{layer_height}_{print_time}.gcode`):
  `Export plate sliced file...` suggested
  `kobra-0.4_PLA_0.16_6m58s.gcode.3mf`
  (`runs/names-kobra/screenshots/sliced-dialog.png`). The template datadir
  only installs the BBL bundle; the Anycubic presets come from the project,
  and the window still uses the project's format and finished statistics.
- `names-unsaved` (`cube10.stl`, copied from
  `tests/parity/cli-explicit-machine-limits/cube10.stl`, opened without a
  project file): `Export plate sliced file...` suggested
  `cube10_PLA_11m21s.gcode.3mf`
  (`runs/names-unsaved/screenshots/sliced-dialog.png`). With no project path,
  `input_filename_base` comes from the object input file (`cube10`), not
  `Untitled`.

The template datadir has only the BBL bundle; the Kobra run proves the
non-BBL format with `{print_time}` and `{layer_height}`. The X1C project
proves the BBL format with `{print_time}` and the umlaut/Chinese folding.

## Implemented core/session slices

- `crates/ares-core/src/project_slice/gcode_emit/filename.rs::render` builds the
  config, plate/object and source placeholders, then `render_template` is the
  one renderer for both statistics kinds: literal `{key}` strings before
  emission (`placeholder_name`) and finished `PrintStatistics` values for the
  window name. It applies the default extension and `fold_utf8_to_ascii`.
  The `print_time` aliases use `short_time` (`Utils.hpp:540-645`).
- `crates/ares-core/src/project_slice/gcode_emit/orchestration_finish.rs::finish_export`
  attaches `finished_filename` and `finished_sliced_filename` to
  `GCodeProcessorResult`; a template error is stored in
  `finished_filename_error` with `PrintBase::output_filename`'s message
  (`Processing of the filename_format template failed.`). The command-line
  name cell (`SlicerContext::gcode_filename`) keeps its pre-emission placeholder
  name; `OrcaSlicer.cpp:7259,7285` opens the directory output before the
  statistics exist and does not fold it.
- `PlaterSession`'s wasm slice methods pass the source filename and return
  `SliceOutput.filename` / `SliceOutput.slicedFilename` / `filenameError`; the
  JS `SliceResult` carries them. `gcodeExport.ts`, `exports.ts` and
  `printHost.ts` use the finished fields for downloads and the print host,
  show a filename error in the export notice and export nothing; the page's
  `slicer.sliceStl` fallback branch was removed because loaded STL/model/STEP
  files have a plater session opening (`stlSessionOpened`) and 3MF imports
  return one from `importThreeMf`.
- Tests: `crates/ares-core/tests/window_export_filename.rs` (real statistics,
  command-line placeholder cell, custom format, folding, broken template);
  the unit test in `filename.rs` renders the four proven window names;
  `web/e2e/exportFileNames.spec.ts` (download and sliced-file names,
  umlaut/Chinese fold, broken template notice and no downloads); existing e2e
  name assertions now expect the finished names.
