# Web recent files (OrcaSlicer 2.5.5)

Source: `MainFrame::FileHistory` and the Recent files submenu (`MainFrame.cpp:412, 458,
3055-3079, 4485-4640`), `Plater::set_project_filename` (`Plater.cpp:14554-14555`),
`Plater::load_project` (`:16306-16314`), `MainFrame::open_recent_project` (`:4590-4618`).

- Copies of opened/saved projects live in IndexedDB (`ares-recent`, store `recent`), keyed by
  an auto-increment id; at most **18** entries, newest first (`savedAt` monotonic). Opening a
  project or saving a project (Save Project / Save Project as…) writes a copy; saving again
  under the same filename moves it to the front.
- When the store is full (quota or the 18-entry cap) the **oldest copies go first**: the oldest
  record is deleted and the write retried until it succeeds.
- The File > Recent files submenu lists the copies newest first; choosing one runs
  `open_recent_project`: the existing `close_with_confirm` question (`confirmUnsavedProject`
  with the preset second check) runs first, then the stored bytes load as a project
  (`Load Project`, strategy 30).
- A missing copy removes the entry and shows the Error dialog `The project is no longer
  available.` (`open_recent_project` missing-file branch, `MainFrame.cpp:4600-4615`).
- Browser difference: the last submenu entry is `Clear Recent Files` and deletes all stored
  copies; the desktop list is a path history and has no such command.
