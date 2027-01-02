# An empty project is a project

Pinned original: OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
The original always owns a `Plater` with a `Model` and at least one empty `PartPlate`:
the `PartPlateList` constructor creates plate 0 (`PartPlate.cpp:5999-6030`), `new_project`
reuses that model and selects plate 0 (`Plater.cpp:16064-16188`). Ares currently sets
`file`, `scene` and `plater` to null on New Project (`web/app/src/state/actions.ts:212-249`)
and renders the Prepare canvas without a project (`web/app/src/prepare/PreparePage.tsx:11-16`).

## Main window in an empty project

| Element | Original 2.5.5: visible / enabled / text | Source | Ares today | To do |
| --- | --- | --- | --- | --- |
| Project and plate | Always a project with one empty plate, project name `Untitled`. The plate has no objects and no name (the plate label falls back to `Untitled`). | `Plater.cpp:16064-16188`; `PartPlate.cpp:5999-6030`, `4317-4319` | No project: `newProject()` sets `file`, `scene`, `plater` null. Prepare shows the hint `Drag a 3MF project or STL model here / or use Import in the top bar`; status bar says `Import a 3MF project or STL model to begin`. | Create and keep an empty session (`platerCreateEmptyWithProfiles`) so `scene`/`plater` always exist. |
| Title bar | `Untitled`; `*Untitled` after New Project because the New Project snapshot marks the plater changed, and clean `Untitled` after opening an empty saved project. | `Plater.cpp:16170-16184`, `14503-14520`; `ProjectDirtyStateManager.cpp:23-64` | `Ares` (no project name) when no project is loaded. | Title from the empty project (`Untitled`), star from the normal dirty state. |
| When an empty project is dirty | New Project starts dirty (`*Untitled`); adding a plate, locking/renaming a plate, changing the bed type/print sequence or editing a preset marks it changed; opening an empty 3MF is clean. `up_to_date` treats an object-less model as up to date, so closing does not ask to save the model, but preset changes still ask. | `Plater.cpp:16678-16687`, `16113-16136`, `19265-19305`; `ProjectDirtyStateManager.cpp:39-64` | No state to dirty; title has no star. | Keep the normal dirty state; do not treat empty as "no project". |
| New Project / Open Project / close questions | New Project and Open Project ask about modified presets (`Creating a new project` / `Load project`); an empty object-less project does not ask to save the project, but an object-less project with preset edits asks about presets. Closing an empty project with no preset edits does not ask. | `Plater.cpp:16113-16136`, `19265-19305`; `MainFrame.cpp` close path | New Project/Open already use `confirmUnsavedProject`/`confirmPresetChanges`; because `isProjectUpToDate` returns true for `!scene`, the project-save prompt is skipped and only preset prompts remain. | Keep the same prompts; `isProjectUpToDate` must keep the object-less shortcut when the empty session is present. |
| Save an empty project | `Save Project` is enabled only while dirty (`*Untitled`); `Save Project as…` is enabled. Saving writes a valid `.3mf` with an empty model, plate 0 and the project settings; reopening it in the original shows the empty project. | `MainFrame.cpp:1983-1995`, `3085-3099`; `Plater.cpp:20460-20520` | `saveProjectBlocker` returns `Open or import a model to save a project.` when `!file || !scene`; Save/Save As are disabled. | Allow Save/Save As with the empty session; write the empty project and reopen it. |
| Main toolbar: Add | Visible and enabled unless slicing; opens the model file picker (`can_add_model`). | `GLCanvas3D.cpp:7660-7670`; `Plater.cpp:24050` | No toolbar at all because `editable && plater` is false (`ViewportView.tsx:414`). | Show the toolbar with the empty session. |
| Main toolbar: Add plate | Visible and enabled while plate count < 36 (`can_add_plate`); adds an empty plate and selects it. | `GLCanvas3D.cpp:7675-7685`; `Plater.cpp:15103-15106` | Missing. | Enable up to `MAX_PLATES` (36) through the existing `addPlate`. |
| Main toolbar: Auto orient / Arrange | Visible, grey (disabled): `can_arrange` is `!model.objects.empty() && worker idle`; both callbacks use it. | `GLCanvas3D.cpp:7686-7705`; `Plater.cpp:15184-15187` | Missing. | Show disabled; enable with the first object. |
| Main toolbar: Add/Remove instance, Split to objects/parts | Visible, grey: require a selected object (`can_increase_instances` / `can_decrease_instances` / `can_split`). | `GLCanvas3D.cpp:7706-7725`; `Plater.cpp:15151-15182` | Missing. | Show disabled; enable with a selection. |
| Main toolbar: Variable layer height | Visible, grey: `can_layers_editing` requires a selected object. | `GLCanvas3D.cpp:7726-7740`; `Plater.cpp:15198-15201` | Missing. | Show disabled. |
| Assembly View toolbar | Visible, grey: `has_assmeble_view` walks model objects, so false on an empty model. | `GLCanvas3D.cpp:7730-7778`; `Plater.cpp:14915-14933` | Missing (PlaterToolbar hardcodes Assembly View disabled). | Show disabled; it already exists in the toolbar. |
| Gizmo bar | Visible, nothing selected: Move/Rotate/Scale/Cut/Mesh Boolean/Support/Seam/Fuzzy/Color/Texture/Emboss/Measure/Assemble/Brim Ears all grey; tooltips ask to select an object. | `GLGizmosManager.cpp:243-260`; `GLCanvas3D.cpp:7830-7961` | Missing. | Render the same disabled gizmo bar from the empty session. |
| Plate number, name, icons | Plate 0 shows `01` in orange and `Untitled` in red; the icon column (delete, orient, arrange, lock, filament grouping on dual BBL, edit name, move to front, plate settings) is visible but grey/inactive on the empty plate. Lock, Edit Plate Name and Customize Plate still open their actions; delete is a no-op on the only plate; orient/arrange do nothing without objects. | `PartPlate.cpp:2586-2760`, `23411-23625`; `PartPlate.cpp:4317-4319` | No plate number, name, icon column or plate settings. | Draw the plate overlays from the empty plate and keep the same enabled/disabled rules. |
| Add plate and several empty plates | After Add plate: `*Untitled`, plate `01` and `02` both empty and named `Untitled`, the new plate is current; both have the grey icon column. Delete plate becomes enabled with more than one plate. | `Plater.cpp:15103-15111`; `Plater.cpp:23411-23625`; observed `after-add-plate` capture | No Add plate button or plate list. | Support 1..36 empty plates with the same selection, naming, lock and delete rules. |
| Right-click on the plate | Plate context menu: `Select All`, `Select All Plates`, `Delete All` grey (no objects); `Arrange`, `Auto Rotate`, `Order By`, `Modify` grey; `Edit Plate Name` enabled, `Lock` enabled, `Delete Plate` grey on one plate; `Add Primitive` submenu enabled, `Add Handy models` submenu enabled, `Add Models` enabled; `Reload All` grey; `Replace all with 3D files...` grey. | `GUI_Factories.cpp:1974-2098`, `2347-2353`; `Plater.cpp:14317-14321` | No plate menu; right-click on the empty canvas only reaches the small default menu (see next row). | Show the plate menu on the plate with the same enabled states. |
| Right-click on free space | Default menu: `Add Primitive` submenu enabled, `Add Handy models` submenu enabled, `Add Models` enabled, separator, `Show Labels` check item enabled. | `GUI_Factories.cpp:1708-1727`; `Plater.cpp:14252-14263` | `DefaultMenu` exists (`ViewportView.tsx:137-150,424`) but only renders Add Primitive and Add Models; Add Primitive returns silently because `primitiveSize.ts:82` needs `plater && scene`; no Add Handy models or Show Labels. The empty-page capture `menu.png` shows no menu. | Reuse the full default menu with the empty session; Add Primitive and Add Models then use the normal path. |
| Keys Ctrl+V, Ctrl+A, Del and others | Paste is enabled only when the clipboard has a compatible object; Select All/Delete Selected/Delete All need objects/selection; arrow/nudge, zoom and view keys work on the empty plate; Del does nothing. | `Plater.cpp:24085-24106`, `MainFrame.cpp:3188-3350`; `Plater.cpp:14252-14313` | With `plater`/`scene` null most state guards return early (`undoRedo.ts:195-199`, `clipboard.ts:16-20`, `plates.ts:23`); Select All/Delete are unavailable; viewport camera still works. | Keep existing guards with the empty session; paste with a compatible clipboard should add the first object to the empty plate. |
| Slice plate / Print / Export buttons | Prepare: Slice plate grey on the empty plate (`get_enable_slice_status` checks `can_slice`), Print/Export grey (no slice result). Preview of the empty project: plate strip shows plate `1` with a blank thumbnail, the plate is empty, no legend; observed `Slice plate` enabled and Print/Export grey. | `MainFrame.cpp:2528-2575`, `2580-2640`; `PartPlate.hpp:628-631`; `Plater.cpp:12688-12705` | Slice disabled because `!scene`; output disabled because `slice.status !== "done"`. | Keep Slice/Print disabled on an unsliced empty project; Preview shows the empty plate strip, not the "Nothing to preview" hint. |
| Preview page of an empty project | Preview tab is selectable; empty plate strip (`1`), empty plate canvas, no legend/sliders; Slice plate button state as above; Print/Export grey. | `PreviewPage.tsx` original `Preview::reload_print` empty path; observed `preview` capture | Preview shows `Nothing to preview. Import a model` link (`PreviewPage.tsx:190`) and no plate strip. | Use the same empty project scene in Preview so the plate strip and empty plate render. |
| File menu | New Project, Open Project, Recent files (when any), Save Project as…, Import, Quit enabled; Save Project enabled only while dirty (`*Untitled`); Publish 3MF, Export STL/DRC/3MF, Export sliced/G-code/toolpaths grey (no objects/slice); Export Preset Bundle enabled. | `MainFrame.cpp:3030-3183`; `MainFrame.cpp:1978-2117`; observed `file-menu` capture | New/Open/Import/Configs/New Window enabled; Save/Save As disabled by `saveProjectBlocker` (`!file || !scene`); Export model/sliced/toolpaths disabled; no empty project to save. | Allow Save/Save As for the empty project; keep all object/slice exports disabled. |
| Edit menu | `Duplicate Current Plate` enabled (always true); Undo/Redo grey (no user edit); Cut/Copy/Delete Selected/Delete All/Clone Selected grey; Paste depends on clipboard; Select All/Deselect All grey. | `MainFrame.cpp:3195-3350`, `3260-3275`; `Plater.cpp:24132-24133`; observed empty `file-menu` | Undo/Redo blocked by `!plater` (`undoRedo.ts:195-199`); Duplicate Current Plate is enabled in the menu but returns immediately because `!plater` (`plates.ts:162-165`); Cut/Copy/Paste/Delete disabled; Select All disabled. | With the empty session, Duplicate Current Plate works, Undo restores the empty plate after the first object, and the rest keep their object/selection guards. |
| Object list | Shows the plate row(s) (`Plate 1`, empty) with no object rows. | `ObjectList.cpp` plate rows; `Plater.cpp:16064-16188` | Sidebar shows `No objects` and no plate row (`ObjectList.tsx:401`). | Show plate rows from the empty session; object rows stay empty. |
| Printer / Filament / Process settings | Editable in an empty project: printer, filament and process presets and their fields work; changing settings can mark the project changed. | `Sidebar` / `TabPrint`; `ProjectDirtyStateManager.cpp:39-64` | Already editable with `presetSelection`/`sessionSettings`; `ProcessSection` disables only when `!scene` (`ProcessSection.tsx:61`), `ProcessSettings.tsx:47-49` blocks `!scene`. | Allow with the empty session; remove the `!scene` blocks that mean "no project". |
| Status bar and empty plate texts | `Ready to slice`/empty-project status; the plate itself has only the plate name `Untitled`, number `01` and icon column; no object or geometry text. | `StatusBar.cpp`; `PartPlate.cpp:2586-2760`, `4317-4319` | `Import a 3MF project or STL model to begin` (`StatusBar.tsx:54-62`). | Show the normal empty-project status instead of the import hint. |

## Ares places that ask `scene === null` or `plater === null`

| Place | What the null check means today | Still meaningful with an empty session? |
| --- | --- | --- |
| `web/app/src/state/actions.ts:212-249` (`newProject`) | Clears the project to nothing. | No: replace with a new empty session. |
| `web/app/src/prepare/PreparePage.tsx:11-16` | "Nothing loaded" hint. | No: the empty plate replaces it. |
| `web/app/src/preview/PreviewPage.tsx:190` | "Nothing to preview" link. | No: show the empty plate strip/plate. |
| `web/app/src/shell/TopBar.tsx:201` | Slice disabled when no scene. | Partly: keep disabled for engine not ready/slicing/printer pending; empty scene still has no objects so Slice stays disabled. |
| `web/app/src/state/saveProject.ts:14-35` | `!file || !scene` blocks Save. | No for scene/plater; allow an empty project with no file yet (Save As). |
| `web/app/src/shell/FileMenu.tsx:64-69,145-166` | Save blocker and object/slice export checks. | Save/Save As become available; exports stay disabled without objects/slice. |
| `web/app/src/shell/EditMenu.tsx:66-97` | Undo/Redo/Paste/Delete/Select All use selection/stack; Duplicate is always shown. | Keep object/selection checks; Duplicate Current Plate needs the empty plater. |
| `web/app/src/state/undoRedo.ts:195-199` | `!plater` blocks undo/redo. | No with the empty session; snapshot restore must handle an object-less plate. |
| `web/app/src/state/plates.ts:23,147,162,176` | `selectPlate`, `addPlate`, `duplicatePlate`, `deletePlate` need a plater. | No: these are the empty-plate commands. |
| `web/app/src/viewport/ViewportView.tsx:414,137-150,424` | Toolbar needs `editable && plater`; right-click menu is wired only to the default menu. | No for the toolbar; the plate menu still needs the plate hit path. |
| `web/app/src/viewport/PlaterToolbar.tsx:160-320` | `plates = scene?.plates.length ?? 0`; all object actions use `scene?.objects`; Add plate checks `plates < MAX_PLATES`. | Yes: with an empty scene these already evaluate to the original disabled states, except Add/Add plate which become enabled. |
| `web/app/src/state/primitiveSize.ts:82` | Add Primitive returns when `!plater || !scene`. | No with the empty session. |
| `web/app/src/state/loadFiles.ts:84`, `loadGeometry.ts:198,319` | Add geometry creates a new session when `!plater || !scene`. | No: add into the existing empty session. |
| `web/app/src/sidebar/ObjectList.tsx:401` | `!scene` shows `No objects`. | No: show plate rows; `scene.objects` empty still gives no object rows. |
| `web/app/src/sidebar/ProcessSection.tsx:61`, `ProcessSettings.tsx:47-49` | Settings disabled when `!scene`. | No with the empty session. |
| `web/app/src/state/flushingVolumes.ts:26`, `layerTicks.ts:20-42`, `layerHeight.ts:21`, `clipboard.ts:16-190` | Need `plater`/`scene` for their data. | Yes: the empty scene has no objects/selection, so the existing guards keep these commands disabled; flushing dialog still needs the project session. |
| `web/app/src/state/actions.ts:255-280` | Slice/All stats return without `scene`. | Yes for no objects; the empty session still returns without slicing. |
| `web/app/src/shell/Shell.tsx:167-170` (engine not ready/loading), `usePlacedScene.ts:26-44` (no file) | Engine loading and STL placement. | Still meaningful: engine not ready and loading a file remain separate from "empty project"; `usePlacedScene` only needs to open an STL session when a model file is present. |

`Show Labels` is not in this batch: W25's `viewMenuState.labels` (stored as `showLabels`) and W39's
`objectLabels.ts` bring it, and the free-area menu row then uses that state.
`projectPresetSelection` and `storedPrinterSelection` are only needed while an opened project has
`presetSelection = null`; both functions are deleted when 754 is merged.
A model added to the empty project slices with the window's composition (the whole configuration,
not `--load-settings` on a bare STL).

## Design: the empty session

Create one empty `PlaterSession` with `platerCreateEmptyWithProfiles` once the engine and
printer selection are ready, and again after New Project. Store its `Scene`, `PlaterSession`,
and selected presets in the same store fields as an opened project; from then on `scene` and
`plater` are non-null and the special empty Prepare/Preview branches go away. The empty
session has plate 0 with no objects, and the existing `PlaterToolbar`, `DefaultMenu`,
`PlateStrip`, plate icon overlays and plate menu read it exactly like a project with objects.

- **Startup time and page use.** The session is created from the already loaded catalog and
  selection; it is a worker round trip like `createPlaterSessionEmptyWithProfiles` (the
  STL/empty path). Keep the engine-ready gate and an `openingStlSession`-style flag: render
  the shell with the empty plate disabled or a short loading state until the session
  resolves, then publish `scene`/`plater` together. Commands that need the session are
  disabled while it is pending, so no command races the first session.
- **Printer change in an empty project.** Changing the printer while there are no objects
  recreates the empty session with the new profiles (the same call as New Project with the
  new selection), preserving empty plates' names, locks and order when the printer supports
  them; if the project has no objects there is no model to lose. If there are objects the
  existing `selectPrinter`/`applySessionConfig` path stays. The recreation starts from the
  new selection's project config, so bed type/print sequence follow the new printer, as in
  the original preset switch.
- **Undo of the first added object.** Keep the empty session as the base snapshot: the first
  Add Model/Add Primitive takes the normal `TakeSnapshot` of the empty scene, and Undo
  restores that snapshot (the plater session remains, `scene.objects` becomes empty, plate
  state is restored). New Project's initial snapshot is the project separator, so a fresh
  empty project has the same Undo/Redo semantics as the original (no user edit to undo yet).
- **Auto backup and crash recovery.** An object-less project is up to date for the close
  prompt (`up_to_date`), but the session still exists for recovery: write the same recovery
  record as today with zero objects, and do not create an autosave `.3mf` until the first
  object or edit; reopening recovery of an empty record restores the empty plate without a
  "no project" page. New Project clears the old backup path and sets a fresh recovery entry.
- **Drop when the empty project has changes.** Keep the existing project/preset questions:
  an empty object-less project is up to date for the project-save prompt, while modified
  presets still use `confirmPresetChanges`; a dropped model adds the first object through
  the normal geometry-add path into the empty session, and a dropped project replaces the
  session after the same confirmations. Dropping a `.gcode` still enters the preview-only
  path. No special empty-page drop handler remains.

The first implementation slice should create/replace the empty session and route the
Prepare toolbar, plate overlays, default/plate menus, Save/Save As, Preview plate strip and
Add Primitive through it; the existing object/slice guards stay in place.

## Window captures

Original 2.5.5 captures: `822-empty-original-start.png` (empty saved project, `Untitled`,
toolbar and plate `01`, grey icons, Slice/Export grey), `822-empty-original-new-project.png`
(New Project `*Untitled` from the earlier run), `822-empty-original-plate-menu.png`
(right-click on the plate: Select All/All Plates/Delete All grey, Arrange/Auto Rotate/Order
By/Modify grey, Edit Plate Name/Lock enabled, Delete Plate grey, Add Primitive/Add Handy
models/Add Models enabled, Reload All/Replace grey), `822-empty-original-default-menu.png`
(free-area default menu), `822-empty-original-add-plate.png` (after Add plate: `*Untitled`,
plates `01` and `02` both empty), `822-empty-original-file-menu.png` (File menu: Save grey
while clean, Save As enabled, Export grey, Import enabled), `822-empty-original-preview.png`
(Preview empty: plate strip `1`, empty plate, no legend). Ares today captures:
`822-empty-ares-first.png`, `822-empty-ares-x1c.png`, `822-empty-ares-menu.png` (Ares title,
sidebar settings editable, `No objects`, plate grid without toolbar/plate number/icons, no
plate menu).
