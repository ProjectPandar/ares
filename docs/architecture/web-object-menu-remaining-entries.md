# Object/plater menu entries still missing after TODO 789

Sources are OrcaSlicer v2.5.5 (`3c88cf761`). The canvas menus are the existing
`DefaultMenu` (empty bed) and `PlateMenu` components; no second menu component is added.

| Entry | Menu | Shown / greyed | Source | State in Ares |
| --- | --- | --- | --- | --- |
| `Add Handy models` | `DefaultMenu` (empty bed right click) and `PlateMenu`, after `Add Primitive` and before `Add Models` | Always shown (`[](){return true;}`); no selection requirement; not greyed by source | `MenuFactory::handy_models` `GUI_Factories.cpp:645-663`, `load_handy_model` `:665-712`, `append_submenu_add_handy_model` `:714-724`; default menu `:1711-1716`; plate menu `:2076-2082`; command palette `NativeCommands.cpp:430-441` | Implemented in `AddHandyModelsMenu.tsx`, `state/handyModels.ts`, the shared `resourceAssets(folder)` Vite plugin (`calib` and `handy_models` copied beside the page; missing source fails with its path; dev server serves the folder) and the existing `DefaultMenu`/`PlateMenu`; only the chosen model is fetched on click, fetch failures use the tool error notice, load takes its own `Load File(s)` snapshot through `addGeometryBatch` and, for the two flagged models, `arrange()` takes a separate `Arrange` snapshot as in `Plater.cpp:22275-22282` (two undo steps); Orca String Hell asks the original question with Yes/No and sets `min_width_top_surface` to `0` on Yes. |
| `Precise Seam Type` | Part menu and multi-selection menu, inserted directly after `Change Type` | Shown only when the selection is non-empty and every selected item is a volume or a settings row whose parent is a volume, and every resolved volume is Precise Seam (`is_precise_seam`); otherwise the submenu is absent, not greyed. Six check items (`Seam Center`, `Seam Left`, `Seam Right`, `Seam Enforced`, `Seam Blocked`, `Seam Neutral`); every subtype present in the selection is ticked (multiple ticks for mixed subtypes). Items enabled; click sets every selected volume to that subtype with `preserve_ps_subtype = false` | `MenuFactory::append_menu_item_precise_seam_submenu` `GUI_Factories.cpp:1458-1584`; calls `:2173` (part menu) and `:2286` (multi-selection menu); `ObjectList::set_volume_type` `GUI_ObjectList.cpp:5977-6193`, snapshot `:6146` (`Change part type`) | | Implemented in `ObjectMenuPreciseSeam.tsx` after `Change Type`; `PartType` gained the six subtype targets and `PartVolumeType` the matching strings, so the existing `setPartType` path (snapshot `Change part type`) applies them. Verified all six wire names remain through the core model (`precise_seam.rs`, `export/xml.rs:161-167`, `load/volume_metadata.rs:90-108`, `load/assemble/prusa/config.rs:65-90`). |
| `Show Labels` | `DefaultMenu` check item after a separator following `Add Models`; also MainFrame `View > Show Labels` | Default-menu item shown when `plater()->is_view3D_shown()`; checked when `are_view3D_labels_shown()` (current panel is the 3D view and labels enabled+shown). Labels are enabled only on the 3D view canvas, not Assemble/Preview; drawing is skipped while a gizmo is running | `GUI_Factories.cpp:1723-1725` (default menu); `Plater.cpp:7397-7403` `show_view3D_labels`; `GLCanvas3D.cpp:1762` load `show_labels`; `GLCanvas3D.cpp:879-1020` `Labels::render`; `GLCanvas3D.hpp:472-486,1416-1417`; `AppConfig.cpp:419-420` default `false`; `Shortcuts.cpp:156` Ctrl+E `ShowLabels`/`show_labels`; `MainFrame.cpp:3550-3553` | W39 branch already draws this: `web/app/src/viewport/objectLabels.ts`, `Viewport.setObjectLabels`, the View menu row and Ctrl+E (`6388b2bae1` plus follow-ups). Do not add a second overlay; when the branches are merged only the `Show Labels` check item in `DefaultMenu.tsx` is missing (noted for the merge). Drawing in the original is an ImGui overlay: for each current-plate instance, project the world bounding-box centre to screen and draw a text box with the object name (` (n)` suffix when the object has several instances), an optional `Sequence#: <arrange_order>` line, and an orange border when selected (grey otherwise); selected labels draw last, off-screen labels are skipped. No 3D geometry is added. |

## `Add Handy models` models (`resources/handy_models`, 5,107,999 bytes total)

| Label | Files | Bytes | Behaviour |
| --- | --- | --- | --- |
| `Orca Cube` | `OrcaCube_v2.drc`, `OrcaPlug_v2.drc` | 111,475 | arrange after import |
| `OrcaSliced Combo` | `OrcaSliced.3mf`, `OrcaCube_v2.drc`, `OrcaPlug_v2.drc` | 3,282,377 | arrange after import |
| `Orca Badge` | `OrcaBadge.3mf` | 817,091 | — |
| `Orca Tolerance Test` | `OrcaToleranceTest.drc` | 95,413 | — |
| `3DBenchy` | `3DBenchy.drc` | 583,198 | — |
| `Cali Cat` | `calicat.drc` | 5,536 | — |
| `Autodesk FDM Test` | `ksr_fdmtest_v4.drc` | 75,214 | — |
| `Voron Cube` | `Voron_Design_Cube_v7.drc` | 20,956 | — |
| `Stanford Bunny` | `Stanford_Bunny.drc` | 190,569 | — |
| `Orca String Hell` | `Orca_stringhell.drc` | 37,645 | suggests setting `min_width_top_surface = 0` after import when `only_one_wall_top` is on and `min_width_top_surface > 0` |

OrcaSlicer ships these models without a licence text of their own (no licence file or
embedded licence/copyright note exists beside them in `resources/handy_models`); the
repository has only the top-level `LICENSE.txt`. All loading goes through the normal
add-model path on demand (not part of the initial download); the original lower-level call
is `pl->load_files(input_files, LoadStrategy::LoadModel)` and the default-menu/plate-menu
entries are always enabled.
