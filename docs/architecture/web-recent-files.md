# Web recent files (OrcaSlicer 2.5.5)

Source: `MainFrame::FileHistory` and the Recent files submenu (`MainFrame.cpp:412, 458,
3055-3079, 4485-4640`), `Plater::set_project_filename` (`Plater.cpp:14554-14555`),
`Plater::load_project` (`:16306-16314`), `MainFrame::open_recent_project` (`:4590-4618`).

- Copies of opened/saved projects live in IndexedDB (`ares-recent`): `entries` holds
  `{ id, filename, savedAt }` and `files` maps the same id to the project bytes. At most **18**
  entries, newest first (`savedAt` monotonic). Starting the app reads only `entries`. Adding
  is one transaction that puts the new entry and file, removes an older entry of the same
  name and entries beyond 18; opening reads one file; removing/clearing touch only the
  records involved. Opening a project starts its copy when the project is shown without
  waiting; Save starts its copy after the download.
- When the store is full (quota or the 18-entry cap) the **oldest entry and its file** are
  deleted and the write retried; no other record is touched. A failed copy reports its error
  in the Error dialog instead of being hidden.
- The File > Recent files submenu lists the copies newest first; choosing one runs
  `open_recent_project`: the existing `close_with_confirm` question (`confirmUnsavedProject`
  with the preset second check) runs first, then the stored bytes load as a project
  (`Load Project`, strategy 30).
- A missing copy removes the entry and shows the Error dialog `The project is no longer
  available.` (`open_recent_project` missing-file branch, `MainFrame.cpp:4600-4615`).
- Browser difference: the last submenu entry is `Clear Recent Files` and deletes all stored
  copies; the desktop list is a path history and has no such command.
