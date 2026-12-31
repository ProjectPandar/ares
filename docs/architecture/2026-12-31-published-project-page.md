# Published project open page

Browser page slice for opening a published 3MF. The core
overlay computes the receiver presets and the project settings; the wasm
bridge exposes that result and the opened-preset snapshot; the page only
renders them through the existing preset, draft and settings-dialog paths.

| Piece | 2.5.5 source | Browser behaviour |
|---|---|---|
| Open flow keeps receiver printer/process/filaments selected | `Plater.cpp:9519-9530`, `Plater.cpp:9656-9690` | `from_import_with_presets` applies the published overlay onto the receiver selection; `openedPresets()` marks the edited options as `dirty`/`dirty_options`. |
| Overlay values shown as modified preset edits | `Preset.cpp` `Preset::label`, `GUI_App.cpp:8823` (`"* "` suffix) | `publishedDrafts` turns dirty opened process/printer/filament values into the existing draft maps, so combos show `* name`, edited rows are marked and can be reverted per row or per page. |
| Detached project filaments stay project presets | `Plater.cpp:9450-9519` | `installPublishedPresets` adds `project_embedded` opened filaments as project presets; ordinary project loads clear them. |
| Published project is a new project named `Untitled` | `Plater.cpp:16280-16316`, `Plater.cpp:9684-9690` | Title is `Untitled - Ares`, no file is attached, the first Save asks for a name, and the opened file enters Recent files. |
| Notices and pending publish selection | `Plater.cpp:9684-9690`, `Plater.cpp:19994-20005` | `PublishedOpenReport.notifications()` is appended to the load warning; `pending_published_keys`/`pending_material_keys`/`pending_legacy_process` remain in the core report for S5. |
| Next ordinary project leaves no published state | `Plater.cpp:10876-10882` | The published report, published drafts, project presets and notices are cleared/replaced by the ordinary project's own state. |
