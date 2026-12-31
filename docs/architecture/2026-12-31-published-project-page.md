# Published project open page

Browser page slice for opening a published 3MF. The core overlay computes the
receiver presets and the project settings; the wasm bridge exposes that result,
the opened-preset snapshot and the project-local preset documents; the page
only renders them through the existing preset, draft and settings-dialog paths.

| Piece | 2.5.5 source | Browser behaviour |
|---|---|---|
| Open flow keeps receiver printer/process/filaments selected | `Plater.cpp:9519-9530`, `Plater.cpp:9656-9690` | `from_import_with_presets` applies the published overlay onto the receiver selection; `openedPresets()` marks the edited options as `dirty`/`dirty_options`. |
| Overlay values shown as modified preset edits | `Preset.cpp` `Preset::label`, `GUI_App.cpp:8823` (`"* "` suffix) | `publishedDrafts` turns dirty opened process/printer/filament values into the existing draft maps, so edited rows are marked and can be reverted per row or per page. Preset boxes keep their alias text without a star; the window draws the modified name only in the title. |
| Detached project filaments stay project presets | `Plater.cpp:9450-9519`; `Preset.cpp:3697`; `PresetBundle.cpp:1473-1535` | The core returns project-local presets as finished preset documents (`version` parsed from the 2.5.5 version, `from: project`); the page passes those documents to its catalog. `currentThreeMfRequest` only returns receiver external profiles with the request; `preparePublishedImport` parses them and the detached documents before the stale check, then `applyPublishedPresetFiles` applies the external presets together with the import after the stale check, replacing the old embedded imports in the same state update. An ordinary project open only clears project imports; its lists stay the opened-project selection. |
| Published project is a new project named `Untitled` | `Plater.cpp:16280-16316`, `Plater.cpp:9684-9690`; `MainFrame.cpp:1985-1990`; `Preset.hpp:905`; `ProjectDirtyStateManager.cpp:110-127` | Title is `Untitled - Ares` (or `*Untitled - Ares` when overlay edits differ from the receiver), no file is attached, the first Save asks for a name, Save follows `is_project_dirty`, and the opened file enters Recent files. |
| Notices and pending publish selection | `Plater.cpp:9684-9690`, `Plater.cpp:19994-20005` | `PublishedOpenReport.notifications()` is appended to the load warning; `pending_published_keys`/`pending_material_keys`/`pending_legacy_process` remain in the core report for S5. |
| Next ordinary project leaves no published state | `Plater.cpp:10876-10882` | The published report, published drafts and notices are cleared/replaced by the ordinary project's own state; only added geometry keeps the pending selection. |
