# A plate's filament grouping

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The plate icon.** On a BBL printer with two extruders (`is_bbl_vendor() && get_printer_extruder_count() == 2`),
  each plate draws a filament-map icon with the tooltip "Filament grouping" (`slic3r/GUI/PartPlate.cpp:2648-2656`).
  A left click makes the plate current and posts `EVT_OPEN_FILAMENT_MAP_SETTINGS_DIALOG` with 0 ("not from gcodeviewer",
  `slic3r/GUI/Plater.cpp:23498-23505`).
- **The dialog's inputs** (`Plater::open_filament_map_setting_dialog`, `Plater.cpp:23269-23296`):
  - the plate's real maps (`get_real_filament_maps`: its own, else the global `filament_map`), resized to the filament
    count with 1;
  - the plate's own mode (`get_filament_map_mode`);
  - the filaments the plate uses (`get_extruders(true)`);
  - the machine sync status;
  - `show_default = false`.
- **The dialog** (`FilamentMapDialog.cpp:217-378`). The title is "Filament grouping".
  - **Pages.** Two capsule buttons, "Auto" and "Custom". "Same as Global" is never built, because `show_default` is false
    (`:259-263`); no caller in this revision shows it.
  - **The opening page.** A mode below Manual opens Auto. Manual or Nozzle Manual opens Custom. `fmmDefault` selects no
    page (`:246-256`, `update_panel_status` `:420-450`).
  - **Auto** (`FilamentMapPanel.cpp:690-698`).
    - "Filament-Saving Mode", and "Convenience Mode", which is disabled without machine sync.
    - The mode shown is Auto For Flush unless the plate's own mode is Auto For Match and Match is available (`FilamentMapDialog.cpp:280-282`).
  - **Custom** (`FilamentMapManualPanel`, `FilamentMapPanel.cpp:300-420`).
    - "We will slice according to this grouping method:".
    - A "Left Nozzle" and a "Right Nozzle" list of the plate's used filaments only. A map entry of 1 is left, anything
      else is right.
    - A switch button that swaps the two lists (`:477-500`), and drag between them.
    - The tip "Tip: You can drag the filaments to reassign them to different nozzles."
  - **OK / Cancel / Escape.** OK reads the maps only from the Custom page (`:408-416`). `get_mode` returns the Auto
    panel's mode on Auto, and `fmmManual` on Custom (`:373-378`).
- **Applying OK** (`Plater.cpp:23298-23330`).
  - **Mode.** A changed mode goes through `set_filament_map_mode`. That clears the plate's maps when the real mode
    changes (`PartPlate.cpp:5790-5803`).
  - **Maps.** Custom stores the dialog's maps (`set_filament_maps`) and volume maps on the plate.
  - **Invalidation.** It runs when the mode, the real maps or the volume maps changed. The current plate's slice result
    becomes invalid (`update_slice_result_valid_state(false)`), the project becomes dirty, and the plater updates.
    Opened from the G-code view, it re-slices instead.
  - **Snapshot.** The handler takes no undo snapshot. The plate's config (`m_config`) is part of every snapshot
    (`PartPlate.hpp:736-759`).
- **A plate's mode.**
  - The constructor sets Auto For Flush (`PartPlate.cpp:264`), and a 3MF load applies only the keys present
    (`bbs_3mf.cpp:4674-4682`).
  - Save writes the plate's mode, and `filament_maps` when the plate holds maps (`bbs_3mf.cpp:8507-8530`).
  - A slice applies the plate's config over the project config (`get_real_filament_map_mode`, `PartPlate.cpp:409-420`).

## Current Ares shell

- **Plate rows.** The plate rows (`web/app/src/sidebar/ObjectList.tsx:170-215`) carry the Arrange, Lock and Delete icons.
  There is no grouping icon. `isDual` (`web/app/src/state/extruders.ts:16-19`) is the same BBL dual-extruder condition.
- **The sidebar panel** `FilamentMapPanel.tsx` writes the global `filament_map_mode`/`filament_map`. Upstream's
  equivalent, the slice button's pop-up, writes the plate. That is queued after this slice and unchanged here.
- **The core session.**
  - A session plate (`crates/ares-core/src/plater/plate_list.rs:52-59`) holds its origin, instances, `source` and lock.
  - A session slice replays `EditedPlate` (`project/domain/plater_edits.rs:116-150`). Each plate's `model_settings`
    metadata is copied from its source plate, and the slice applies it over the project
    (`project/domain/plate_selection.rs:85-101`).
  - Save writes the source plate's metadata (`project/export/scene.rs:211-222, 281-311`).
  - Nothing can change a plate's grouping.
- **Used filaments.** `get_extruders(true)` is already ported (`plater/plate_list/extruders.rs:76`).
- **Invalidation.** The web's only slice invalidation drops every plate's result (`invalidatedSlices`,
  `web/app/src/state/store.ts:41-44`).
- **Not in this slice.** The core reads a plate with no key as the global mode, not Auto For Flush
  (`project/plate_config.rs:105-120`), and the writer omits a plate's mode unless the plate already has one. Both are
  fixed in a separate core change. This slice keeps the global mode at Auto For Flush wherever it compares with Native,
  and is sound either way.

## Included behaviour

1. **The icon.** Each plate row shows a "Filament grouping" icon when `isDual` holds.
   - A click makes the plate current and opens the dialog for that plate.
   - It is disabled while slicing, like the other plate icons.
2. **The dialog.** "Filament grouping", with the Auto and Custom capsules, OK and Cancel. Escape cancels.
   - **The opening page** follows the plate's own mode. A plate with no mode of its own is Auto For Flush
     (`PartPlate.cpp:264`), so it opens on Auto.
   - **Auto** shows Filament-Saving Mode selected. Convenience Mode is disabled: the web has no machine sync.
   - **Custom** shows the description, then the Left Nozzle and Right Nozzle lists of the plate's used filaments, placed
     by the plate's real map. The switch button swaps the lists, and a filament can be moved to the other list. Then the
     tip.
3. **OK** applies the dialog as `Plater.cpp:23298-23330`, through one plater-session plate edit.
   - **Mode.** The mode is stored when it changed. A change of the real mode clears the plate's maps.
   - **Maps.** Custom stores the plate's mode as Manual and its maps. A filament not on the plate keeps its entry.
4. **Invalidation.** When the mode or the real maps changed, only that plate's slice result is dropped, and the project
   is dirty. Cancel, or OK with nothing changed, changes nothing.
5. **The slice and Save.**
   - The grouping lives on the session plate. The slice replay writes it into that plate's metadata, so the slice
     applies it over the project.
   - Save writes `filament_map_mode`, and `filament_maps` for Manual, on that plate.
   - A plate whose grouping was never edited keeps its source keys, as today.
6. **Undo.** The edit takes no snapshot of its own. The plate's grouping is part of the session's snapshots, as `m_config`
   is part of PartPlate's.

## Deferred

- The G-code view's grouping link, which re-slices (`GCodeViewer.cpp:3768-3780`, `Plater.cpp:23273`).
- The pre-slice pop-up `try_pop_up_before_slice` and its "Don't remind me again" (`FilamentMapDialog.cpp:127-215`,
  `MainFrame.cpp:2400-2408`).
- The printable-error notification's grouping link (`GLCanvas3D.cpp:12665-12670`, `NotificationManager.cpp:3620-3640`).
- Nozzle volume maps and the manual map's volume check (`filament_volume_maps`, `wxEVT_INVALID_MANUAL_MAP`), the
  high-flow markers, and "Set the physical nozzle count...". A plate's `filament_volume_maps` stays as loaded.
- Nozzle Manual (`filament_nozzle_map`).
- Convenience Mode, which needs a synced machine.
- "File Saving" and the smart-filament section, which need a filament track switch.
- Writing the auto result back to the plate after a slice (`BackgroundSlicingProcess.cpp:264-279`) and saving it.
- **The sidebar panel's target**, specified in `web-sidebar-filament-grouping-target.md`. It should write the
  current plate, or every plate under Slice all, as `FilamentGroupPopup::SetFilamentMapMode` does
  (`FilamentGroupPopup.cpp:330-345`).
- **The core's no-key read and plate-mode write.** A separate core change.
- **"Same as Global".** No caller in this revision offers it. `fmmDefault` never enters or leaves a file: "Default" is not
  in the enum's key map (`PrintConfig.cpp:734-739`).

## Verification

Public-API browser E2E (`web/e2e/plateFilamentGrouping.spec.ts`) on an H2D project with two plates, both filaments
used on plate 1, and the global mode Auto For Flush:

- **The icon.** It shows on the H2D's plate rows, and not on a single-extruder printer's.
- **Custom on plate 1.**
  1. Open plate 1: it opens on Auto.
  2. Choose Custom, move filament 2 to the Left Nozzle, OK.
  3. Reopening shows Custom with both on the left. Plate 2 still opens on Auto.
  4. Save Project holds `filament_map_mode` Manual and `filament_maps` "1 1" on plate 1 only.
- **Invalidation.** With both plates sliced, OK with a change drops plate 1's result and keeps plate 2's. Cancel, and an
  OK without a change, keep both.
- **Undo.** Undo after the edit and a later move restores the state each snapshot holds.
- **Native.** Plate 1's browser G-code is compared with Native OrcaSlicer on the saved bytes, through the parity oracle
  env and the parity comparator.
  - This needs an `ares-cli` parity test that takes the browser capture and the saved project from the environment,
    as `ksrProject.spec.ts` does with its fixed project.
  - The Native witness: a plate's Manual "1 1" on this project removes the nozzle change that the default grouping makes.

Each new test fails on the current shell at the missing "Filament grouping" icon.
