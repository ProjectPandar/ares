# Web ZIP archive import (TODO 721 slice E)

## Upstream boundary
- `Plater::import_zip_archive` (`Plater.cpp:18175-18185`) opens the ZIP picker and feeds the selected file to `load_files(wxArrayString)`.
- `Plater::load_files(wxArrayString)` (`Plater.cpp:18918-18932`) runs `handle_zips`: every `.zip` path is removed and passed to `Plater::preview_zip_archive`.
- `Plater::preview_zip_archive` (`Plater.cpp:18482-18647`) lists entries, shows `FileArchiveDialog::FileArchiveDialog` (`FileArchiveDialog.cpp:192-283`), extracts only the selected entries with duplicate-name `(1)`, `(2)` renaming, then routes the extracted files:
  - exactly one project file (`.3mf`/`.amf`): project file through the normal `load_files` dispatch (`Single3MF` -> `open_3mf_file`) followed by the other selected files as geometry;
  - zero or several project files: all project files as geometry (`LoadStrategy::LoadModel`), then the other files as geometry.
- `FileArchiveDialog` (`FileArchiveDialog.cpp:192-425`) shows `Archive preview`, the `filename` column, only entries ending `.stl`, `.obj`, `.amf`, `.3mf`, `.step` or `.stp`, skips entries without an extension and paths starting `__MACOSX`, builds folder rows from sorted entry paths, preselects everything only when exactly one leaf was shown, and has `All`, `None`, `Open` and `Cancel`. Checking a folder toggles all descendants; unchecking a row clears its ancestor folders; `Open` returns the checked leaves in tree order (an empty selection returns without loading anything).

## Web implementation
- Core: `crates/ares-core/src/project/archive.rs` adds `ZipArchiveReader` and `ArchiveBrowseEntry`. `open` runs the same preflight and limits as the project archive (`ArchiveLimits::PROJECT`), lists `index`, decoded `name` and uncompressed `size` without expanding any entry; `read(index)` expands one chosen entry with the declared-size limit and CRC check.
- Worker/WASM: `crates/ares-wasm/src/zip_archive.rs` exposes `openZipArchive/zipArchive.entries()/zipArchive.read(index)`; `web/packages/ares-wasm-js` keeps the handle in the worker (`openZipArchive`, `readZipArchiveEntry`, `closeZipArchive`). The page receives only the listing and reads chosen entries one at a time; archive bytes never unpack into the page and are freed when the dialog closes.
- Page state: `web/app/src/state/zipArchive.ts` builds the tree, selection rules, `All`/`None`, single-entry preselection, duplicate output names and chosen-entry reads. `web/app/src/shell/FileArchiveDialog.tsx` only renders the tree and buttons.
- Dispatcher: `web/app/src/state/loadFiles.ts` (`importZipFiles`/`importZipFile`) opens both File > Import > Import ZIP Archive and a dropped or picked `.zip`. An open error shows `Loading of a ZIP archive on path <name> has failed.`; an entry read error shows `Failed to unzip file to <final name>: <reason>` and the remaining chosen entries still load. Cancel or an empty selection closes the archive and changes nothing. Chosen entries go through `dispatchArchiveFiles`: one 3MF uses `openThreeMf`, models are added with `addGeometryBatch` (no multi-file question, no project naming); several 3MF files are added as geometry one by one plus the models.

## OpenSCAD ZIP route (Ares extension)
Ares predates this slice with an OpenSCAD route for `.zip` and folder inputs (`state/scadImport.ts`). It is taken exactly when an imported item is a `.scad` file, or when any dropped/picked `.zip` contains at least one entry whose name ends in `.scad` (outside `__MACOSX`). Only then `resolveScadProjectInputs` expands the ZIP and compiles the `.scad` entrypoints; a ZIP without `.scad` uses the `FileArchiveDialog` flow above, never the old bulk-unzip model extraction. If a batch mixes a `.scad` file with a `.zip`, the whole batch takes the OpenSCAD route.

## Browser differences
- The native dialog extracts selected entries into a temporary directory; the web names the same final base names (`(1)`, `(2)` for duplicates) directly in memory. Folder entries are flattened by basename as in the native temporary directory.
- Native `Open` extracts entries into temp files and deletes them after loading; the web keeps no temp files.
- Native `Failed to find unzipped file at ...` cannot occur without a filesystem; an expansion/CRC failure reports the `Failed to unzip file to ...` text.
