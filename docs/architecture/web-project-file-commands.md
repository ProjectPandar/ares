# Web project file commands (OrcaSlicer 2.5.5)

Source: `Plater::save_project(bool saveAs)` (`Plater.cpp:16360-16420`), `Plater::new_project`
(`:16112-16199`), `Plater::close_with_confirm` (`:19265-19305`),
`ProjectDirtyStateManager.hpp/.cpp:10-130`, `MainFrame.cpp:1964-2008`, `:1440-1455`,
`Shortcuts.cpp:63-64`, `AppConfig.cpp` `save_project_choise`.

- **Dirty state** (`web/app/src/state/projectDirty.ts`, `undoRedo.ts`): the project is dirty
  when the undo stack is past its saved position (selection-only `!` snapshots do not count),
  the selected printer/process/filament preset names differ from the initial selection while
  the project has a file name, or the project config (setting edits, filament preset/slot
  edits, palette, flush data, plate type) differs from the initial config. The saved position
  is a state compared as `StackImpl::project_modified` (`UndoRedo.cpp:1302-1337`); dropped
  saved states follow `release_snapshots` (`:1153-1180`). Only `load_project` ends clean: an
  imported model takes an import snapshot and is changed; the file name exists only after
  Open Project or Save. An empty plate is up to date for the close question and page close
  (`Plater::up_to_date`, `:16678-16690`) but keeps the dirty title and Save enabled.
- **Title**: `*` precedes the project name while dirty; an opened project keeps its file name
  in the title until Save As renames it.
- **Save Project**: enabled only when a project can be saved and is dirty; without a project
  file name it behaves as Save As (`Plater.cpp:16364-16366`), including from the question's
  Yes and Ctrl+S. With a name it writes `<project name>.3mf` as a download. The browser has
  no File System Access API.
- **Save Project as…**: enabled whenever Save is possible; asks for the project name first
  (`Save file as` dialog, `Project name` field) and makes the chosen name the project name
  and the download `<name>.3mf`. A started download counts as saved.
- **New Project / Open Project**: `confirmUnsavedProject(secondCheck)` follows
  `close_with_confirm` (`Plater.cpp:19265-19305`): the second check runs also for a clean
  project with `false`, after `No` with `false`, and after a finished save with `true`; it
  stops everything when it answers no. The dialog asks
  `"The current project has unsaved changes. Would you like to save before continuing?"`
  with `Yes` (save then continue), `No` (discard and continue), `Cancel`, and the
  `Remember my choice.` checkbox persisted as `save_project_choise` in the browser config.
  A remembered `yes` whose save fails counts as `No` and continues; only an answer given in
  this dialog stops there when its save fails. New Project and Open Project both call it
  before closing or loading; the branch passes the existing single `mayReplaceProcess` call
  (W39's `confirmPresetChanges(leave, projectSaved)` replaces it in the batch).
- **Page close**: only the browser's own `beforeunload` question, and only when dirty.
- Changed-preset handling on New/Open stays a single `mayReplaceProcess` call so the W1
  preset dialog can replace it without a second rule.
