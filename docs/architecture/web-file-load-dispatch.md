# Web file load dispatch and ProjectDropDialog

Source: `Plater::load_files` (`Plater.cpp:18815-18975`), `Plater::add_file`
(`:19055-19160`), `Plater::open_3mf_file` / `determine_load_type` and
`ProjectDropDialog` (`:18656-19045`), `Plater::priv::load_files` and
`load_model_objects` (`:8980-10510`), `MainFrame::File` menu (`MainFrame.cpp:3122-3134`).

- `web/app/src/state/loadFiles.ts` is the one dispatcher for File > Open Project,
  File > Import, Add Models, the toolbar Add and drag and drop. It resolves
  OpenSCAD ZIP/folder inputs through `scadImport`, filters supported model endings,
  sorts dropped files by name and classifies them into the five `LoadFilesType`
  cases: `Single3MF`, `Multiple3MF`, `Multiple3MFOther`, `MultipleOther`,
  `SingleOther`.
- `Single3MF` and the first 3MF of `Multiple3MF`/`Multiple3MFOther` go through
  `openThreeMf(file, importing)` and `threeMfLoadAction` (the 716
  `project_load_behaviour`, default `ask_when_relevant`); `importing` is true for
  Import/Add/drop and false for File > Open Project. Remaining 3MFs add as
  geometry (`LoadModel`). Other files add to the open plater; they never replace
  the project.
- `ProjectDropDialog` (`shell/ProjectDropDialog.tsx`) is the 2.5.5 dialog: title
  `Drop project file`, filename, radio `Open as project` / `Import geometry only`
  with geometry selected first, OK and Cancel. Choosing a project runs
  `withUnsavedProjectConfirm` and replaces the project; choosing geometry adds
  objects to the current model and keeps its settings, presets, plates and
  filename. Snapshot names follow upstream: `Import Object` for 3MF geometry,
  `Import Objects: <names>` for File > Import / Add Models, `Load File: <name>` /
  `Load Files: <names>` for drag and drop, and the project reset for
  `Load Project`.
- Geometry add uses the wasm layer added for the open plater: read the parsed
  value once (`readModelFileGeometry`, `readStepGeometry`, `readThreeMfGeometry`),
  ask the zero-volume/unit/multi-part questions, call
  `prepareGeometryFiles`, ask every `Object too large` entry from
  `PreparedGeometry.questions()` (one-button Yes for `scaleMesh` / ratio > 10000;
  Yes/No for ratio > 10 scaling the instance), then `addGeometryFiles` with one
  answer per question. Batches containing a 3MF are prepared and added one file
  at a time (`Plater::priv::load_files` `one_by_one`); other multi-file batches
  ask the multi-file question with Auto-Drop. Added objects become the selection;
  undo returns to the snapshot.
- Empty projects first open the normal session path for a single model/STEP/3MF;
  File > Import of a named model/STEP or several pasted files adds as above when
  a plater is open. STEP keeps `StepMeshDialog` when enabled and uses its add
  path after OK. Multi-3MF batches add their remaining entries after the first
  file's choice.
- Left out for now: `FileArchiveDialog` entry selection and the File > Import ZIP
  Archive menu action (ZIP drops/imports still resolve through the existing
  OpenSCAD extractor); SVG emboss, G-code drops, GLB/GLTF/FBX, and the recent
  model list (`recent_models`).

## Slice B corrections (2.5.5 `Plater.cpp:18875-19160, 9806-10150`)

- Cancel in `ProjectDropDialog` returns only that file: `open_3mf_file`'s result is
  ignored, so `[p.3mf, a.stl]` with Cancel still adds `a.stl`; `[p.3mf, a.stl, b.stl]`
  loads both STL files in one `load_files(..., false)` call (no multi-file question),
  and the remaining 3MF files of a multiple-3MF batch stay one by one (`one_by_one`).
- Per file the questions are zero-volume, unit, multi-part. The
  `An object with multiple parts was detected` question comes after all files were read
  and only when more than one object came out; closing it adds the objects separately
  with the Auto-Drop box as it stands (only Yes merges).
- A file that cannot be read reports its error and the rest of the batch still loads.
- STEP files in a batch ask their own awaited `StepMeshDialog` when enabled; Cancel
  leaves only that file out. The same lists work on an empty page.
- Snapshot names use only supported endings in input order; dropped files are then
  sorted by plain bytes (`B.stl` before `a.stl`). Only `add_file`/`add_model` of
  non-3MF files give an unnamed project the first file's stem; drops and geometry-only
  imports leave it unnamed/Untitled.
- The zero-volume notice is caption `The volume of the object is zero` and text
  `Objects with zero volume removed`. The load questions live in
  `state/modelFileQuestions.ts` and are shared with `modelImport.ts`.
