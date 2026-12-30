# The selected presets' filament slots

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761`). Paths are relative to `src/`.

- **One list.** `PresetBundle::filament_presets` holds a preset name per slot and `project_config` the colours, the
  flush data, the per-filament maps and the mixed slots. Every edit changes them in place: the add, delete and merge
  (`slic3r/GUI/Plater.cpp:5826-5895`), the colour (`PresetComboBoxes.cpp:1629-1663`), the Flushing volumes dialog
  (`WipeTowerDialog.cpp:273-290`), the mixed filaments (`Plater.cpp:5042-5343`), a filament pick
  (`Plater.cpp:13036-13180`) and a nozzle flow switch (`Tab.cpp:2604-2609`).
- **Stored per printer.** Each edit ends in `export_selections` (`libslic3r/PresetBundle.cpp:4465-4560`): the print, the
  filament names, the bed type, the palette, the flush data and `filament_is_mixed` with the `filament_mixed_*` options.
- **A printer choice loads that printer's slots.** `Tab::select_preset` (`Tab.cpp:7782-7793`) runs `update_selections`
  (`PresetBundle.cpp:4147-4250`). A printer without stored mixed options has no mixed slot (`:4066-4145`).
- **Events do not overlap.** Each runs to its end on the GUI thread.

## Model

- The page's `presetSelection` is the one list: `filaments` and `filamentProject`, with the optional mixed options.
  Every slice, save, export and dialog composes it.
- The plater session still makes the edit, because it renumbers the objects' filaments and the plates' maps and orders.
  It records the edit and replays it over any composition.
- `takeOverSlots` (`web/app/src/state/flushingVolumes.ts`) then reads the edited slots (`FlushingVolumes.stored`) into the
  selection, clears the session's record (`FilamentSlotEdit::TakenOver`) and stores them for the printer. Both changes
  happen in one turn, so no request holds an edit twice.
- **Over an opened project** the selection supplies every filament value, joined in slot order
  (`PresetBundle.cpp:5924-5952, 6028-6069`). The window starts from the option defaults; only the command line starts from
  the project and keeps the slots past the loaded filaments (`OrcaSlicer.cpp:3738-3773`).
- **An opened project's own presets** (no selection) keep the edits in the session. `LeaveProject` sets them aside when a
  printer is chosen over them and `ReturnToProject` brings them back. They are stored for the project's printer.
- **Order.** `queueFilamentEdit` runs filament picks, slot edits, flow switches and printer choices one after another.
  A slice, Save Project and Export Generic 3MF wait for the queue, as upstream's events run after these.
- An edit past the selection's slots is refused with an error. It used to end the engine.
- A filament pick drops the plates' slices, as every other preset change does.

## Exports

With a selection, Export Generic 3MF and Export plate sliced file compose the selected presets like Save Project:
`Plater::export_3mf` writes the same `full_config_secure` into all three (`Plater.cpp:20547`).

## Deferred

- The Hub's AMS sync of a selection with a mixed slot is refused. Upstream takes the mixed slots out for the sync and puts
  them back (`PresetBundle.cpp:4960-5000`).
- New Project drops the palette, the flush data and the mixed slots with the project's config. Upstream keeps them.
- `extruder_ams_count` is not stored: the page has no AMS list of its own.

## Verification

- `crates/ares-core/tests/plater_selected_filament_slots.rs`: the saved project is the same before and after the selection
  took the slots over, for every kind of edit; a pick after an edit changes its slot only; an opened project's edits wait.
  A selection with fewer, equal or other filaments composes the same config over an opened project as over an empty one.
- `web/e2e/selectedFilamentSlots.spec.ts`: an add and a delete, each followed by a pick; printer switches with a mixed
  slot, across a reload; an opened project's edits before, during and after another printer.
- `web/e2e/presetSwitchSlice.spec.ts`: a pick after a finished slice. `web/e2e/fileSlicedExport.spec.ts`: both exports.
