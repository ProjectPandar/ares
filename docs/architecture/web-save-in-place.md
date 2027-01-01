# Save into the opened project file

`Plater::save_project(false)` writes the project's own file without asking (`Plater.cpp:16360-16430`).
Chrome and Edge expose the File System Access API, so Ares writes the opened file directly.
Firefox and Safari cannot write files; Save keeps downloading a copy there.

| Situation | Original | Ares |
|---|---|---|
| Open Project | Native open dialog | File System Access picker in Chrome/Edge; hidden file input elsewhere |
| Save with an opened file | Writes the same file | Writes the same file in Chrome/Edge; downloads a copy elsewhere |
| Save without a file / Save As | Asks for a path | Browser save picker in Chrome/Edge; name dialog and download elsewhere |
| Permission refused / cancelled | No write | Closed dialog: nothing written, project stays changed. Refused permission: same message as a failed write |
| Write fails | `Failed to save the project...` (`Plater.cpp:16385-16388`) | Same notice, file unchanged, project stays changed |
| Edit during write | Later edit stays unsaved | Later edit stays unsaved; save point taken before writing |
| Engine crash | Restart reopens the project | Handle kept in recovery; Save asks permission again for the same file |
| Drop a project | Opens it with its path | Keeps the file in Chrome/Edge |
| Recent files | Opens the path as it is on disk | Opens the kept file in Chrome/Edge, stored copy elsewhere |
| Export | Exports a separate file | Still a download |

The handle lives in the store beside `projectFile` and in the recovery record for an engine restart
(a `FileSystemFileHandle` can be stored in IndexedDB). A browser restart loses it; the next Save is
Save As. Permission is requested inside the Save click; the browser asks again after a reload.

Recent files, Import and reload from disk are not part of this slice.
