# A filament pick shows its slot's recalculated flushing volumes

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The pick recalculates in its own event.** A filament combo's selection runs `Plater::priv::on_select_preset`.
  With `auto_calculate_flush` = all, the same handler calls `auto_calc_flushing_volumes(idx)`
  (`slic3r/GUI/Plater.cpp:13136-13138`). That recalculates the slot's transitions in the project config
  (`Plater.cpp:6988-7026`) and stores the selection (`export_selections`, 7020).
- **Nothing runs in between.** The event is synchronous on the GUI thread. No later state shows the new filament with
  the slot's previous flushing volumes: not the combo, the Flushing volumes dialog, Save Project or a slice.

## Current Ares shell

- `selectFilament` (`web/app/src/state/presets.ts:317-325`) commits the new filament with the previous flush data, and
  stores that selection. Only then does it await `recalculateFlushingVolumes` (`state/flushingVolumes.ts:103-128`).
  - That function asks the worker for the recalculation, then commits and stores the recalculated selection (`:121`).
  - For a 3MF session, it records the session's `Recalculate` edit afterwards (`:125`).
- Nothing marks that wait. The combo (`sidebar/FilamentSection.tsx:135`) calls `selectFilament` outside the section's
  `working` state, so the Flushing volumes button, Slice and Save Project stay enabled.
- In that window, the combo shows the new filament while the selection holds the slot's previous cells:
  - The button loads data for that selection. A press opens the dialog on the previous cells, and the open dialog keeps
    them (`web-flushing-volumes-dialog-current-data.md`). Seen as the flushRecalculation filament test reading the
    edited 100 where Re-calculate shows 115.
  - Save Project and a preset slice compose that selection. A preset slice prints the stored matrix in its header
    (`web-flush-recalculation.md`).
  - The remembered selection is stored twice, first with the previous cells.

## Included behaviour

- **The pick commits once, with its recalculation.**
  - `selectFilament` computes the slot's recalculation for the picked selection before committing anything.
  - It then commits the filament and the recalculated flush data in one state update, and stores that selection once.
  - For a 3MF session, the `Recalculate` edit goes to the worker in the same turn as the commit, so any reload the
    commit triggers reads the recalculated session.
  - The combo shows the new filament only once its slot is recalculated, as after upstream's event.
- **The section works while the pick recalculates.** It sets the same `working` state as an Add or Remove does. So the
  Flushing volumes button, Add/Remove, the slot menus and the colour buttons are disabled until the pick commits.
  - Slice and Save Project stay enabled. They see the selection from before the pick, a consistent state, like
    upstream before its event.
- **Picks apply in order.** The combos stay enabled, as they are during an Add. A pick made while an earlier one is
  recalculating starts from the earlier pick's result.
- **A replaced selection drops the pick.** A printer or process change, or a file load that replaces the selection,
  can still happen meanwhile. If one does, the pending pick commits nothing.
  - This is a behaviour change. Today the filament is committed and only its recalculation is dropped.
  - Upstream has no such window.
- **A failed recalculation keeps today's result.** If the worker reports an error, the pick commits the filament with
  the previous flush data, and the error propagates as it does today.
- **Unchanged.**
  - The recalculation itself (Rust, the wasm API and the catalog request), and which cells it writes.
  - The printer path.
  - The dialog, Add and Remove.

## G-code expectation changes

None. The slot's final flush data is the same as today. Only the intermediate state goes.

## Deferred

- **The printer pick.** `requestPrinterSelection` also commits the printer before `updateCompatible` and the
  recalculation (`presets.ts:182-230`).
  - "Filtering compatible presets…" stays up until the recalculation lands (`printerSelectionPending`).
  - The Flushing volumes button and Slice are not disabled in that window.
  - Making the printer change one commit means restructuring compatible filtering, so it gets its own slice.

## Verification

- **Browser E2E** (`web/e2e/flushRecalculation.spec.ts`, an STL with the X1C remembered):
  - After a dialog edit, the test holds, at the browser's Worker seam (init script, app unchanged), only the worker
    reply to the `recalculateFlushingVolumes` request. It then picks another filament for slot 2.
  - While that reply is held:
    - The slot 2 combo still shows the previous filament.
    - The Flushing volumes button is disabled.
    - Save Project still holds the previous matrix.
  - After the reply is released, the combo shows the new filament, and slot 2's transitions equal Re-calculate. The
    other cells keep the edit.
  - Save Project and the remembered selection hold the same matrix.
  - Before the fix, this fails on every run: while the reply is held, the combo already shows the new filament.
  - The rest of the spec, including the existing filament test, stays as guards. So does `presetSlice.spec.ts:30`.
- **Not compared with Native.** No G-code changes. The final values are the ones the existing tests already check.
