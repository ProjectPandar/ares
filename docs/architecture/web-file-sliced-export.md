# Window sliced-file export

Status: TODO 672 slice 3 specification. Target upstream: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Upstream boundary

The File > Export rows are the two `append_menu_item`/`append_shortcut_item`
entries in `MainFrame.cpp:3160-3170` (v2.5.5): `Export plate sliced file...`
(tooltip `Export current sliced file`, shortcut `Shortcuts.cpp:70`
`ExportSlicedFile` Ctrl+G) and `Export all plate sliced file...` (tooltip
`Export all plate sliced file`). Their predicates are
`MainFrame::can_export_gcode()` and `MainFrame::can_export_all_gcode()`
(`MainFrame.cpp:2062-2096`). Both call `Plater::export_gcode_3mf(bool export_all)`
(`Plater.cpp:19666-19749`), whose writer is `Plater::export_3mf`
(`Plater.cpp:20525-20817`) with `Silence | SplitModel | WithGcode | SkipModel`
plus `Zip64` and, for the current plate, the first-layer bbox JSON. The strategy
does not include `SkipAuxiliary`, so `bbs_3mf.cpp:6881,9183` writes every
regular file below the project's `Auxiliaries/` directory into the archive.

The readiness rules are:
- `PartPlate::is_slice_result_ready_for_print()` (`PartPlate.hpp:676-687`):
  valid slice result, non-null G-code result, `!toolpath_outside`,
  `gcode_check_result.error_code == 0`, and no first-layer filament printable
  conflict. A path conflict (`conflict_result`) is deliberately not a gate.
- `PartPlateList::is_all_slice_results_ready_for_print()`
  (`PartPlate.cpp:8293-8312`): skip empty plates and plates whose instances are
  all unprintable; any other unsliced plate blocks the row; at least one sliced
  ready plate is required.
- The web maps the current plate result and the per-plate `plateSlices` map to
  those predicates. `sliceReadyForPrint` plus `toolpathOutside` and nonempty
  G-code cover the current plate; the all-plates loop walks the scene plate
  records and skips empty/all-unprintable plates. The rows are rendered
  disabled (greyed) rather than hidden, with three ASCII dots in their labels.

## Session slice snapshots

The browser already has the sliced G-code and preview toolpaths, but not the
plate package facts. `slice_plater_plate` and `slice_plater_with_profiles`
now pass `ArchiveSource::saved(SavedArchiveConfig::Secure)` to
`slice_source_with_archive`, so the existing slicing pipeline's
`ArchivePlate` facts are captured without re-slicing. Immediately after a
successful slice, the wasm session takes one `WindowSliceSnapshot`
(`gcode_processor/archive.rs`): the `SlicedArchive` plate facts and the small
scalar summary fields that `slice_info.config` reads from `ProcessedGCode`
(time prediction, first-layer time, weight, timelapse warning code and G-code
check warnings). The G-code is no longer copied into the session; the page
already keeps it in `plateSlices[index].gcode`, and passes the chosen plates'
G-code (moved once from JS into wasm and then into the archive) at export.
The preview moves stay in the JS `SliceResult` and are not retained. The
snapshots live in `PlaterSession` keyed by 1-based plate id; a re-slice
overwrites the entry. Edits invalidate the JS `plateSlices` map, and the
export request only sends the ready plate ids, so a stale snapshot can never
be exported.

Snapshot vs project state audit (`Plater::export_gcode_3mf`, `Plater.cpp:19666-19749`):

| value | source at window export | why |
|---|---|---|
| G-code bytes | caller (`plateSlices[index].gcode`) | the page owns the ready slice text; moved into `Metadata/plate_<N>.gcode` without an extra clone |
| `custom_gcode_per_layer.xml` | current session project `plates_custom_gcodes` and current `machine_pause_gcode` / `template_custom_gcode` | original writes the current model, so a pause added on plate 2 after plate 1 was sliced is included |
| `plate_<N>.json`, `slice_info.config`, `filament_sequence.json`, `Metadata/plate_<N>.gcode.md5`, plate package vectors and statistics | `WindowSliceSnapshot` archive/summary | they describe that plate's finished slice and must stay paired with its G-code |
| project settings, embedded presets, model metadata, cut information, layer-height stored members, plate picture selection | current session project | serialized at export time through the shared Save Project writers |

`export_gcode_3mf_with_pictures` borrows the stored snapshots rather than
cloning them, and `sliced_member_snapshot` moves the caller's G-code into
`SlicedMembers`.

Password/private print-host fields and plugin-manifest cleanup are not taken
from the CLI archive settings. The export reloads the session project with the
same slot/tower edits as Save Project and serializes
`full_config_secure` through `write_secure_project_settings` (the same
`write_secure` path as Save Project and Generic 3MF). This makes the three
CLI-added process bookkeeping keys (`compatible_process_expression_group`,
`different_settings_to_system`, `inherits_group`) match the original window
export config instead of the CLI `--export-3mf` config.

## Package writer and names

`project/export/sliced/window.rs` builds a `SavedModel` from the session
project, then calls the existing `write_package` with `skip_model: true` and
`split_model: true`:

- root `3D/3dmodel.model` keeps the production namespace/required extensions
  and has empty resources/build, no `3D/Objects/*.model` and no
  `3D/_rels/3dmodel.model.rels`;
- `Metadata/model_settings.config` has plate records and no object/part/
  assemble/model_instance records;
- each selected plate contributes `Metadata/plate_<N>.json`,
  `Metadata/plate_<N>.gcode`, `Metadata/plate_<N>.gcode.md5`, its
  `slice_info.config` `<plate>` block, `filament_sequence.json` entry and the
  `Metadata/_rels/model_settings.config.rels` gcode relationship;
- all plate records remain in the archive for a current-plate export; only the
  selected plate gets slice/gcode members. `Export all plate sliced file...`
  includes every ready sliced plate (empty/all-unprintable plates have no
  gcode members);
- project settings, embedded project presets, custom G-codes, layer-height
  stored members, cut information and model metadata reuse the same serializers
  as Save Project. Thumbnail/plate picture members come from the same rendered `PlatePictures` payload as Save Project and Generic 3MF;
- the session's opened `Auxiliaries/` files are copied into the archive before
  `_rels/.rels`, in the same relative paths (`bbs_3mf.cpp:9147-9200`). They are
  the files loaded from the project archive and retained by the session, the
  same set Save Project writes (`plater/save.rs::save_with_config`).

The requested names come from the core's finished `Print::output_filename`
with `Plater::export_gcode_3mf`'s `.gcode.3mf` replacement: the session slice
returns `filename` and `slicedFilename` in `SliceResult`, and both sliced rows
download the current plate's `slicedFilename`. The download is one `.gcode.3mf`
archive for both rows. `Export G-code...` uses the same finished `filename`,
`Ctrl+G` runs `ExportSlicedFile` (current plate), and the legacy print-host
upload path (`exportPlateSlicedFile`) uses the finished names as well.

## Tests

`crates/ares-core/tests/window_sliced_custom_gcode.rs` slices plate 1, adds a
pause on plate 2 through the current model, slices plate 2 and checks the
all-plate sliced export carries the plate 2 pause from the current project
state rather than the first snapshot. `crates/ares-core/tests/window_sliced_auxiliaries.rs`
opens `tests/parity/seam-paint/x1c-plain.3mf` with `Auxiliaries/notes.txt` and
`Auxiliaries/Others/readme.txt`, slices plate 1 and compares the session's
sliced export member list and auxiliary bytes with the 2.5.5 window's file
(`~/ares-evidence/w35/todo752/runs/probe5/work/window-sliced.gcode.3mf.3mf`,
made by `gui-probe-752 --orca 2.5.5 --project two-auxiliaries-x1c.3mf
--steps steps-probe4.json --run-id probe5`). `web/e2e/fileSlicedExport.spec.ts` loads
a saved project, checks both rows are disabled before slicing, slices once,
and checks the current/all downloads:
names, member list/order, G-code bytes equal to the preview G-code download,
project settings bytes equal to `Export Generic 3MF...`, empty root model
resources/build, and plate-only model settings. `fileMenu.spec.ts` and
`shortcuts.spec.ts` cover the enabled rows, the moved Ctrl+G shortcut and the
new labels.
