# Web flush recalculation events

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) GUI with `auto_calculate_flush = all`, the default
(`libslic3r/AppConfig.cpp:536-537`). The web has no Preferences setting for it (see
`web-flushing-volumes-dialog.md`, "Decision: no `auto_calculate_flush` setting").

- `Sidebar::auto_calc_flushing_volumes(filament_idx, extruder_id)` (`slic3r/GUI/Plater.cpp:6988-7026`):
  - runs `auto_calc_flushing_volumes_internal` for every nozzle (`extruder_id = -1`, the printer's extruder count)
    and for the slot, or for every slot with `filament_idx = -1`;
  - then runs `export_selections` (7020) and the dirty mark, and schedules the background process;
  - then sets the warning (7023-7024).
- `auto_calc_flushing_volumes_internal(modify_id, extruder_id)` (7029-7128):
  - It returns for a mixed slot (7032-7035) and skips mixed slots in its loop.
  - It starts from `project_config`'s matrix segment for the nozzle. For every other slot `i` it writes
    `[i -> modify_id]`, which is `g_flush_volume_to_support` (230) into a support slot.
  - It writes `[modify_id -> i]` only when `i` is not a support slot: the assignment sits in the `else`
    (7101-7125). A support source raises the volume to `g_min_flush_volume_from_support`.
  - It reads `nozzle_flush_dataset` and `get_min_flush_volumes` from `full_config`, and the colours from the plater
    config. The AMS multi-colour list is empty in the web. The multiplier is not touched.
  - With `filament_idx = -1` the loop over every slot rewrites every off-diagonal cell between physical slots.
- **Printer change.**
  - `Plater::priv::on_select_preset` keeps `old_preset_name` (13025).
  - It then runs `Tab::select_preset` and `on_config_change` (13027-13032).
  - With the default `remember_printer_config`, the printer selection runs `PresetBundle::update_selections` (`Tab.cpp:7739-7742`). That
    loads the matrix, vector and multiplier `export_selections` stored for the new printer, when it has them
    (`libslic3r/PresetBundle.cpp:3979-3993`).
  - Then, when `old_preset_name != preset_name`, it runs `auto_calc_flushing_volumes(-1)` (13035-13036). That
    recomputes every physical cell, so an earlier dialog or recolour edit of the matrix is discarded; upstream does
    not keep it. The multiplier is whatever `update_selections` left.
- **Filament preset change on slot `idx`.**
  - The combo runs `set_filament_preset` and `export_selections`.
  - When `filament_is_support` changes, it runs `auto_calc_flushing_volumes(idx)` (12994-12996).
  - It always runs it again at the end (13136-13137). The two runs give the same cells.
- **Slot added.**
  - `Sidebar::add_filament` grows the selection, and `update_multi_material_filament_presets` resizes the matrix.
    The resize copies the old cells and fills each new cell with `vector[2i] + vector[2j+1]`
    (`PresetBundle.cpp:8645-8669`, the new-cell fill at 8663-8666).
  - Then it runs `auto_calc_flushing_volumes(insert_pos)` (`Plater.cpp:6029`).
  - Because of the support rule above, `[added -> support]` keeps the resized value.
- **These recalculations do not depend on a model.** `on_select_preset` and the combo run them on the preset bundle
  with no model loaded, too.
- None of them takes an undo snapshot. `export_selections` stores the result under the printer.
- Ported elsewhere:
  - The colour change (14090-14093) is ported by the colour picker (`web-slot-colour-picker.md`).
  - The AMS sync (6445-6462) is not ported: the web has no AMS.

## Current Ares shell

- **Selection state.**
  - The selection route keeps the palette and flush data in `presetSelection.filamentProject`. Every slice, Save
    Project and dialog composition sends it as overrides.
  - An STL or STEP model reopens its plater session on every selection change (`state/stlSession.ts`), so
    the session's slot edits end there. The remembered selection keeps the palette.
  - A 3MF keeps its session across selection changes and replays its slot edits over the new composition.
- **No preset change touches the matrix.**
  - `updateCompatible` (`state/presets.ts:92`) only resizes it, through `normalizeFilamentSlots`.
  - `rememberedSelection` takes the printer's stored matrix, or keeps the current one.
  - `selectFilament` (`state/presets.ts:297`) changes only the name.
  - So after a printer or filament change, the dialog data, Save Project and the remembered selection show a
    matrix that upstream would have recalculated.
- **Add.** It initializes the new slot with `SlotTransitions::Added` (`options/flush_matrix.rs:186-196`), which also
  writes `[added -> support]` = 230 where upstream keeps the resized value.
- **G-code.** A selection slice runs the CLI preparation (`OrcaSlicer.cpp:3851-3949`), which rebuilds the whole
  matrix from the palette override. Its G-code therefore holds auto values for every cell, whatever the stored
  matrix says.

## Included behaviour

- **Core: a session-less recalculation on the catalog.**
  - The function is `PresetCatalogHandle::recalculate_flushing_volumes(selection, state, slot)`, next to
    `normalize_filament_slots`.
  - It composes the selected printer, process and filament presets with the state's palette and flush data, as the
    selection route composes them, and runs the recalculation: every slot with `slot = None`, one slot with
    `Some(slot)`.
  - It shares `initialize_slot(.., Recoloured)` with the recolour, for every nozzle, and returns the state with the
    new matrix.
  - It applies directly: there is no session and no undo entry. This is the path with no model loaded, matching
    upstream's model-independent recalculation, and the path for an STL or STEP model, whose reopened session
    composes the result.
- **Core: `FilamentSlotEdit::Recalculate { slot: Option<i32> }` for a session that outlives the selection
  change (a 3MF).**
  - It is recorded as a slot edit without its own undo snapshot, and replays in order with the other slot edits.
  - A recalculation after a dialog or recolour edit therefore overwrites that edit's cells, as upstream does.
  - A printer change records `Recalculate(None)`, which discards every earlier matrix edit
    (`Plater.cpp:13035-13036`, after `update_selections` reloaded the stored matrix).
  - The multiplier and colour edits are kept.
  - It writes only the matrix (`Plater.cpp:7127`), so it never marks the session's slots as edited: the sidebar
    and the slice keep the selection's slot list and palette. A slot the session's own project lacks (the
    selection can have more slots than the 3MF) recalculates nothing there.
- **Core: Add** resizes with `vector[2i] + vector[2j+1]` (`PresetBundle.cpp:8663-8666`), then runs
  `initialize_slot(.., Recoloured)` for the new slot (`Plater.cpp:6029`), instead of `Added`. The `Added` variant
  is removed.
- **Web.**
  - **Printer change.** `applyPrinterSelection` recalculates every slot after `updateCompatible`, when the new
    printer differs from the previous selection's printer. A first selection with no printer counts as a change,
    because the GUI always has an edited printer. Startup restore (`restoreSession`, `load_selections`) does not
    recalculate. The selection's `filamentProject` takes the catalog result, and a held 3MF session also records
    `Recalculate(None)`.
  - **Filament change.** `selectFilament` recalculates its slot the same way, with `Recalculate(Some(slot + 1))`
    for a held 3MF session. The pick commits only with its recalculation, as upstream's single event does: see
    `web-filament-pick-flush-recalculation.md`.
  - Both then store the result under the printer (`export_selections`, 7020), as `rememberSlotEdit` does.
  - **Model load.** Loading a file other than a 3MF with project presets keeps the selection's `filamentProject`:
    `load_files` loads a project config only from a 3MF carrying one (`Plater.cpp:9451, 9622`), and an STL adds
    its model only (`Model::read_from_file`, 9835). Before, the web reset the palette and flush data to the
    defaults on such a load.
  - **Model load over an opened project.** The browser's import replaces the scene, where the plater adds the model
    to the open project. When the replaced scene was opened with its project config (a 3MF that carries one), the
    selection's palette and flush data came from that config, and they go with its scene. This follows the web's
    `newProject`: the selection stays, and `filamentProject` is dropped, so `updateCompatible` rebuilds it as with no
    project open. That is the default `flush_volumes_vector` cut to a load/unload pair per filament
    (`update_multi_material_filament_presets`, `PresetBundle.cpp:8623-8643`). This matches the STL reference the
    preset slice already uses for a model loaded after a 3MF, the CLI slice of the model with no project open
    (`2026-11-15-loaded-project-filament-multi-colour.md`). A geometry-only 3MF import keeps the selection as before.
- **G-code: toolpaths unchanged.** The slice-time rebuild above stays, so the CLI is byte-identical. A preset slice
  prints the stored `flush_volumes_matrix` in its config header, which now holds the recalculated values after a
  printer or filament pick, as the GUI's saved project does.

## Not yet in G-code: explicit selections

With a preset selection, a dialog edit, and any matrix that differs from the auto values, reaches the dialog data,
Save Project and the remembered selection, but not the G-code. The slice composes through the CLI preparation, which
rebuilds the matrix (see "Current Ares shell"). That gap is owned by the explicit-selection GUI slice: the plater
slicing `project_config` as stored (`PresetBundle::full_fff_config`; the matrix changes only on GUI edits,
`Plater.cpp:7041-7128, 21755-21785`). See `web-flushing-volumes-dialog.md`, Deferred. That slice depends on these
recalculations: once the events keep the stored matrix right, slicing it as stored follows Native. This slice does
not change the slice composition.

## Deferred

- The AMS sync recalculation (`Plater.cpp:6445-6462`). The web has no AMS.
- The colour and palette parts of `update_selections` for a held 3MF session. A printer change keeps the session's
  colour edits, where upstream loads the new printer's stored palette. This is pre-existing and unchanged here.
- The dirty mark (`update_project_dirty_from_presets`). The web has no unsaved-project state.

## Verification

- **Rust, through public APIs, on the selection route (`GuiProfileSliceRequest`):**
  - **Catalog.**
    - `recalculate_flushing_volumes(None)` equals the dialog's defaults on every physical cell and keeps the
      mixed cells.
    - `Some(slot)` changes only that slot's row and column, and keeps `[slot -> support]`.
    - A support slot gets 230 into it and at least 700 out of it.
    - A two-nozzle printer recalculates both segments.
  - **Session (3MF).**
    - After a dialog edit, `Recalculate(Some(1))` changes only slot 1's row and column. `Recalculate(None)`
      discards the whole edit and keeps the edited multiplier.
    - The dialog data and Save Project show the result.
    - Undo and redo of an earlier edit keep the order of the recorded edits.
  - **Add** next to a support slot keeps the resized `[added -> support]`, and recalculates the new slot's other
    cells.
  - **CLI and slices.** The CLI profile and flush parity cases are untouched. No expected G-code changes.
- **Browser E2E**, with a remembered printer selection, after a dialog edit:
  - choosing another filament preset for slot 2, and choosing another printer, each give the recalculated matrix in
    the dialog, in Save Project and in the stored selection;
  - with no model loaded, a printer change stores the recalculated matrix under the printer;
  - after a slot is added, the new cells match upstream's;
  - loading an STL keeps the selected printer's remembered colours and flushing volumes;
  - loading an STL over a 3MF opened with a longer `flush_volumes_vector` saves one load/unload pair per filament,
    the no-project value.
- **Native.** The preset-select probe's printer pick also runs the recalculation `on_select_preset` runs
  (`Plater.cpp:13035-13036`): `tools/chain-probe/preset-select-flush.hpp` carries `auto_calc_flushing_volumes`
  (6988-7020), its internal step (7029-7128) and their GUI helpers verbatim, and calls `get_min_flush_volumes` and
  `FlushVolCalculator` directly. The printer-switch G-code comparison therefore includes the recalculated header.
  The filament change and add steps are checked by the Rust cases above.
