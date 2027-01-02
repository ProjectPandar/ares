# One owner for the opened-project state

Base compared: `origin/w36/batch10e-assemble-0101` `d7b2f7b5be` (10e, W8 batch10f).
Parallel route compared: `w1/todo754-opened-selection-1230` `4e4d790fc5` (W1).
Third route in flight: `w42/todo811-save-in-place-0101` (save in place / dropped and recent files).
Original: OrcaSlicer 2.5.5 `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`. No code in this note.

The store has no single owner of "a project became the open project". `importFile`, `newProject`,
`projectDirty`, `undoRedo`, `presetPersistence`, `applySessionConfig` and `engineRecovery` each
write overlapping parts of the same state. W1 changes the composition source (the plater's
`OpenedSelection`/`openedPresets` answer, `crates/ares-core/src/profiles/project_refresh/selection.rs:57`),
while the page still scatters the writes. The smallest fix is one `applyOpenedSession` writer
(section 3), not a new pipeline.

## 1. Store fields written by open, create, save, close, restore or drop

Base writers are in `web/app/src/state/actions.ts` (`importFile` 75-214, `newProject` 220-271),
`projectDirty.ts:91-116`, `undoRedo.ts:64-72`, `presetPersistence.ts`,
`sessionConfig.ts:36-69`, `engineRecovery.ts:10-37`, `loadFiles.ts:46-107,226-249`,
`saveProject.ts:64-104`, `recovery` uses `importFile`. W1 writers differ where noted
(`actions.ts:80-228`, `publishedProject.ts:77-105`, `projectNozzleTypes.ts:12-35`).
Original column cites the window counterpart for the state transition, not an Ares field.

| Store field | Base writer(s) | W1 writer(s) | Reader(s) | Original counterpart |
| --- | --- | --- | --- | --- |
| `engine`, `engineError`, `engineCrash` | startup `actions.ts:63-71`; worker crash/recovery `engineRecovery` | same | Shell, status | `GUI_App.cpp:3713`; `BackgroundSlicingProcess.cpp:110-112` |
| `configDefs`, `optionScopes`, `typedSettings` | startup; `importFile:126,173`; `newProject` null | same | sidebar, presets | `PresetBundle::load_presets` (`PresetBundle.cpp:2723`), `PrintConfig` defs |
| `file` | `importFile:171` (`single`); `loadGeometry` (`stl-batch`/`model`/`step`); `newProject:237` null; `engineRecovery:29-36` | same | all loads, title, save, recovery | `Plater::load_files` (`Plater.cpp:18950-19005`), `set_project_filename` (`Plater.cpp:14540-14556`) |
| `scene`, `sessionSettings`, `plater` | `importFile:172-175`; `addGeometryBatch:200-260`; `createPlaterSessionEmptyWithProfiles`; `newProject:238-240` null; `emptyProject` (822); `applyConfigChange` refresh | W1 `publishedProject.publishedImport` + `apply` path; same defaults | viewport, ObjectList, presets, save, slice | `Model`, `PartPlateList` (`Plater.cpp:7935-7937, 16064-16200`) |
| `currentPlate` | `importFile:184` 0; `newProject:236` 0; `selectPlate`, undo redo | same | Preview, plate rows | `PartPlateList::select_plate(0)` (`Plater.cpp:16177`) |
| `arrange`, `arrangeError`, `plateTicksError` | `importFile:129,185`; `newProject:234-235`; `loadArrangeSettings` | same | layout, timeline | `Plater::arrange_settings` (`Plater.cpp:14080`) |
| `plateSlices`, `plateErrors`, `slice`, `allPlatesStats` | `importFile:187-192`; `newProject:243-252`; `gcodeExport`/slicing; `undoRedo` invalidates | same | Preview, status | `PartPlateList::update_slice_context` (`Plater.cpp:10858-10960`) |
| `plateThumbnails`, `plateGrouping*`, `flushingVolumesDialog`, `plateSequencesDialog` | `importFile` resets; dialogs/actions | same | Preview, dialogs | `Plater::load_project` (`Plater.cpp:16205-16290`) |
| `overrides` | `importFile:174` (`geometry` keeps, project clears); `newProject` keeps (see `new-project-state.md`); edits; `undoRedo` | same; `publishedImport` drafts | settings, save, slice | `PresetBundle::project_config` (`PresetBundle.cpp:4232-4292`) |
| `processDraft`, `printerDraft`, `filamentDrafts` | `importFile:145` clears for project presets; `newProject` clears on selection change; edits; `setPrinter`; `undoRedo`; W1 `publishedDrafts` | W1 writes via `publishedImport:86-87`; base writes via edits/`selectPrinter` | sidebar dirty marks, save, warnings | `Tab::load_config` (`Plater.cpp:9451-9622`), `update_project_dirty_from_presets` |
| `presetSelection` | `importFile:146` null for project presets, else kept/`withoutProject`; `emptyProject`; `selectPrinter` (`presets.ts:323-338`); `updateCompatible`; `applySessionConfig`; 822 `projectPresetSelection`/`storedPrinterSelection` (`actions.ts:224-263`) | W1 `publishedImport:84` (`presetSelection` from `OpenedSelection` answer); `selectPrinter`; edits | every preset UI, slice, save | `PresetBundle::load_selections` (`PresetBundle.cpp:2723`), `load_project` embedded presets (`PresetBundle.cpp:1473-1535`), `export_selections` (`4232-4292`) |
| `compatible`, `printerPanel`, `nozzleCount`, `nozzleVolumeTypes` (inside selection) | `importFile:145-146`; `emptyProject`; `updateCompatible`; `updatePrinterPanel`; `seedNozzleCount`; `resetProjectNozzleTypes` | W1 `projectNozzleTypes.ts:12-35` after open; `publishedImport` | sidebar combos, filters | `PresetBundle::update_compatible` (`PresetBundle.cpp:8650-8673`), `Tab::update_selected_preset` |
| `publishedOpen` | absent on base | W1 `importFile:87,151`; `newProject:267` null; `publishedProject.ts:87` | `projectDirty.ts:55-60`, title | published 3MF overlay (`bbs_3mf.cpp`, W41) |
| `projectName`, `projectFile`, `projectDirty`, `undoModified` | `importFile:212-213`; `markProjectClean` (`projectDirty.ts:91`); `saveProjectNamed` 70-74; `newProject`; `projectDirty` subscriber 104-114; `undoRedo` 50-72 | W1 same + `publishedOpen` baseline `projectDirty.ts:55-60` | title, File menu, close questions | `Plater::set_project_filename` (`Plater.cpp:14540-14556`), `ProjectDirtyStateManager.cpp:23-128` |
| `recentFiles`, `recentError` | `importFile:206`; `saveProjectNamed:74`; `openRecentProject`; W42 recent/dropped file handle | W1 same | File menu | `MainFrame::add_to_recent_projects` (`MainFrame.cpp:1453`) |
| `selectedObject`, `selectedInstance`, `filamentSelection`, `layerRangeSelection`, `layerRangeHint`, `optionJump`, `objectInfoLoad` | `importFile:193-199`; `newProject:231-235`; `selection.ts`; `layerRanges.ts`; `undoRedo` restore | same | ObjectList, gizmo, properties | `Selection` (`Selection.cpp:998-1010,2317-2455`), `ObjectList::update_selection` |
| `loadError`, `saveError`, `exportError`, `loadWarning`, `invalidValues`, `importMessage`, `loadWarning` | `importFile:127-130,195-198`; `newProject:254-258`; `saveProjectNamed:77`; `publishedNotice` (W1) | W1 merges `publishedNotice` into `loadWarning` (`actions.ts:108-118`) | status, notices | `Plater::load_files` substitution/error dialogs (`Plater.cpp:9630-9680`) |
| `wipeTowerNotices`, `cgalFinishedNotice`, `paintingRemovedNotice`, `exportNotices`, `plateInfoNotice`, `exportFinishedNotice` | `importFile:197-200`; `newProject:254-258`; edits/exports | same + `fixModelNotices` (W1) | status bar, notifications | `Plater::clear_warnings` (`Plater.cpp:10900`), `NotificationManager` |
| `spiralVasePrompt`, `simplify*`, `textureImportDialog`, `partMessage`, `modelFilePrompt`, `archivePrompt`, `stepImport`, `pendingImportFile`, `projectPresetWarning`, `unsavedDialog`, `closeProjectPrompt` | open/import paths; dialogs; `projectClose.ts`; `unsavedProject.ts`; `projectPresetWarning.ts` | same, no warning module on W1 | dialogs, shell | `Plater::close_with_confirm` (`Plater.cpp:19265-19305`), `show_notice`/`MessageDialog` |
| `calibrationDialog`, `flushingVolumesDialog`, `plateGroupingDialog`, `plateSequencesDialog`, `cloneDialog`, `renameDialog`, `plateNameDialog`, `activeGizmo`, `gizmoReset`, `layerHeightOverlay`, `clipboardKind`, `processSettingsClipboard` | edit/app actions; reset by `importFile`/`newProject` | same | dialogs, gizmo | `GLGizmosManager::reset_all_gizmos` (`Plater.cpp:10890`) |
| `recovery record` (IndexedDB `ares-recovery`), not a store field | `engineRecovery.restartEngine:14` saves only when `file`; `recoverSession:23-37` takes it then `importFile` | same | startup recovery | `Plater::trigger_restore_project` (`Plater.cpp:8350-8395`), `has_restore_data` |
| `wizard`, `installedPrinters`, `vendors`, `presetImports`, `presetLoadNotice`, `systemPrinters`, `printerModels`, `installedFilaments` | startup/preset import/save; open installs vendors (`importFile:123`) | same; W1 published import adds preset imports | sidebar, presets | `PresetBundle` installed vendors (`PresetBundle.cpp:1979-1984`) |

## 2. Fields with two writers, or differing between opened and created-saved-opened

These are the collision points; the rest of the table only has one lifecycle writer (edits aside).

1. **`presetSelection`** — base writes `null` on a project-presets open then `selectPrinter(null)`
   (`actions.ts:146,196`); W1 writes the `OpenedSelection` answer through `publishedImport`
   (`publishedProject.ts:84`); 822 adds `projectPresetSelection`/`storedPrinterSelection` on
   `newProject` only as a fallback for the same missing answer. An opened project's value is
   the project's embedded selection; `created -> saved -> opened` gets the suffix name or
   stored-printer name.
2. **`scene.settings` / `sessionSettings` / `curr_bed_type` / `inherits` / nozzle stats** —
   written on open (`importFile:172-173`), by `applySessionConfig` (`sessionConfig.ts`), by
   `newProject` + `ensureEmptyProject`, and by `projectDirty` baseline reads. Opened project
   settings carry project embedded `curr_bed_type`, `inherits`, `nozzle_volume_type` and
   `extruder_nozzle_stats`; created-then-saved project writes the window composition
   (`bbl_use_printhost`, `default_bed_type`, `extruder_variant_list`, `extruder_ams_count`,
   `filament_multi_colour`, `filament_settings_id` suffix), seen in presetSlice's STL save.
3. **`processDraft` / `printerDraft` / `filamentDrafts`** — `importFile` clears, W1
   `publishedImport` fills from `OpenedSelection` dirty values, `selectPrinter`/edits write,
   `newProject` clears only on printer change, `projectDirty` baseline keeps. Opened dirty
   values are read-only drafts; created-then-saved drafts are re-derived from the saved config.
4. **`presetSelection.nozzleVolumeTypes` / `extruder_nozzle_stats`** — base
   `resetProjectNozzleTypes` (`actions.ts:473`) writes after open; W1 `projectNozzleTypes.ts:12`
   writes it from the plater answer; `selectPrinter` and `applyPrinterSelection` also write
   selection pieces. Opened uses project `nozzle_volume_types`, created-saved uses window
   `nozzle_volume_types`/`extruder_nozzle_stats`.
5. **`overrides`** — `importFile:174` clears for project, keeps for geometry; `newProject` keeps
   in base; W1 `publishedImport` drafts; undo/redo restores. Opened project keeps project
   `project_config`; empty-created keeps window defaults.
6. **`projectFile` / `projectName` / `projectDirty` / `undoModified`** — `importFile` sets,
   `markProjectClean`, `saveProject` sets projectFile/name and marks saved, `newProject` clears,
   `projectDirty` subscriber rewrites `projectName/projectFile` when `file` changes, W42 save in
   place updates the stored file of a dropped/recent project. Opened saves in place; created-saved
   gets `Untitled`/chosen name; drop gets the dropped handle.
7. **`loadWarning` / `invalidValues` / `importMessage` / `fixModelNotices`** — `importFile`
   composes substitution warning, invalid-values warning and (W1) published notice; `newProject`
   clears; model import clears. Multiple writers can drop one notice when two paths run together.
8. **`publishedOpen`** — W1-only state written by open, cleared by new project and read by
   `projectDirty`; base has no field, so a published project opened in base falls into the
   project-presets branch (two lifecycle meanings).
9. **`published` / drop / recovery** — `importThreeMf` + `publishedProject` (W1), `dispatchFiles`
   drop (`loadFiles.ts:226-249`), and `recoverSession -> importFile` all call the same open path
   but write different subsets (`projectFile` null on published, `file` handle on drop, no
   recovery record for an empty project); created-saved-opened and opened-dropped differ in
   `projectFile` and `file` handle.

## 3. Smallest change: one writer per lifecycle field

1. Add `web/app/src/state/openedProject.ts` with one writer `applyOpenedSession(snapshot)`.
   Snapshot is produced by `importFile`/`importThreeMf` (including W1 `OpenedSelection` /
   published overlay), `ensureEmptyProject`, `recoverSession`, or the drop dispatcher, and
   holds only: `plater`, `scene`, `sessionSettings`, `file`/`projectFile`/`projectName`,
   `selection` or `null` (plus drafts for W1), `geometry`, `loadWarning/invalidValues`,
   `arrange`, `typedSettings`, and `dirtyBaseline: "clean" | "changed"`.
   `applyOpenedSession` is the sole writer of all session-plumbing fields
   (`plater`/`scene`/`sessionSettings`/`file`/`projectFile`/`projectName`/`currentPlate`/
   `arrange`/`typedSettings`/slices/all plate flags/selection reset/overrides/drafts/notices/
   warnings); callers stop calling `useApp.setState` for those. This removes 822's
   `projectPresetSelection`/`storedPrinterSelection` once 754 supplies the answer, and keeps
   one place for `curr_bed_type`/`inherits`/nozzle stats.
2. `applySessionConfig` (`sessionConfig.ts`) remains the only writer of settings changes after a
   preset/printer change (`scene` refreshed, `sessionSettings`, `arrange`); it never writes
   `file`/project name/dirty. `applyOpenedSession` calls it for a non-empty selection and W1's
   `publishedImport` drafts are passed in, not written separately.
3. `projectDirty.ts` becomes read-only over the baseline; `saveProject.ts` alone calls
   `markProjectSaved` (and, with W42, updates the stored file handle in the same function).
   `undoRedo.ts` alone restores selection/overrides from snapshots; `projectDirty` and
   `presetPersistence` stop writing `projectName`/`projectFile`/`file`.
4. `engineRecovery` only stores/reads the recovery record and calls `applyOpenedSession` after
   `importFile`; no separate field writes. Drop (`loadFiles.ts`) and `openRecentProject` (W42)
   construct the same snapshot with the file handle and call `applyOpenedSession`.
5. Tests to pin the single writer: a field-writer test (spy `setState` keys from open/new/
   save/reopen/drop/recovery) and the three parity cases already named by W1 (`curr_bed_type`,
   `inherits`, nozzle stats) compared on open vs created-saved-opened.
