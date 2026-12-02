# Web flushing volumes dialog

## Source boundary

This slice ports OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) GUI behaviour.
Paths are relative to `src/`, except `resources/`.

- The button. `Sidebar` creates "Flushing volumes" in the filament title bar
  (`slic3r/GUI/Plater.cpp:3330-3343`). It is shown with the Delete button: a single-extruder
  multi-material or BBL printer with more than one physical slot (`show_SEMM_buttons`, `:6583-6597`;
  `should_show_SEMM_buttons`, `:6574-6581`). `set_flushing_volume_warning` (`:6702-6709`) draws it
  with an orange (`#FF6F00`) border while `is_flush_config_modified` holds. A press runs
  `open_flushing_dialog` (`:3336-3337`).
- Modified. `is_flush_config_modified` (`slic3r/GUI/WipeTowerDialog.cpp:239-271`) holds when a
  nozzle's `flush_multiplier` is not 1. It also holds when a physical cell of the stored matrix
  differs from `CalcFlushingVolumes` times the multiplier.
- The dialog's data, `BuildTableObjStr` (`WipeTowerDialog.cpp:335-401`):
  - The table holds only physical slots (`physical_filament_config_indices`,
    `libslic3r/PresetBundle.cpp:4488-4495`). Mixed slots never flush.
  - Each nozzle's segment (`get_flush_volumes_matrix`, `libslic3r/PrintConfig.hpp:2690-2699`) is
    cut down to the physical p x p sub-matrix (`extract_physical_sub_matrix`, `:304-316`). The nozzle
    count is the `nozzle_diameter` count. `flush_multiplier` is resized to it with 1.
  - Each nozzle's defaults are `CalcFlushingVolumes(nozzle)` (`:620-682`), computed per pair:
    - 0 on the diagonal;
    - 230 into a support filament (`g_flush_volume_to_support`, `libslic3r/FlushVolCalc.cpp:13`);
    - otherwise the colour calculation from the source slot's minimum volume and the nozzle's
      `nozzle_flush_dataset`, raised to at least 700 out of a support filament (`:12`).

    This is the same per-pair volume as `auto_calc_flushing_volumes_internal`
    (`Plater.cpp:7029-7128`). The colours are the primary `filament_colour` values. The multi-colour
    list there is AMS state (`ams_multi_color_filment`), which the web does not have.
  - Each nozzle's minimum volume is the smaller of two values. One is the least of
    `get_min_flush_volumes` (`Plater.cpp:1252-1314`). The other is the dataset's
    `GenericFlushPredictor::get_min_flush_volume` (`libslic3r/FlushVolPredictor.cpp:195-200,
    349-354`), `INT_MAX` without a dataset.
  - The maximum is `g_max_flush_volume`, 20000 (`FlushVolCalc.cpp:15`). The multiplier range is
    [0, 3] (`WipeTowerDialog.cpp:236-237`).
- The page, `resources/web/flush/WipingDialog.html`.
  - The title is "Flushing volumes for filament change" (`WipeTowerDialog.cpp:459-462`). There is a
    tip panel, a "Re-calculate" button, and a nozzle select shown only with more than one nozzle.
  - The table. Each header and row swatch is the slot's colour numbered `index + 1`, with black text
    when the luminance is over 0.5. The corner reads "from/to".
  - Each cell is a number input showing `round(raw x multiplier)`, capped to [0, max]. A NaN shows 0.
    The diagonal is read-only 0.
  - An input stores `raw = round(display / multiplier)`, or 0 for multiplier 0. Untouched cells
    keep their stored raw value.
  - Colours. A cell outside [min, max] is red, and the range text turns to its warning style. A
    cell that differs from `round(default x multiplier)` is orange. The multiplier field is orange
    when it is not 1.
  - Texts. "Flushing volume (mm³) for each filament pair." The range text is "Suggestion: Flushing
    Volume in range [min, 900]" (`TYPICAL_MAX_FLUSH_VOLUME`, `updateVolumeRange`). Then "The
    multiplier should be in range [0, 3]." and the "Multiplier" field (step 0.1). A NaN multiplier
    becomes 1, and a value out of range is clamped.
  - "Re-calculate" (`updateMatrix`, `WipeTowerDialog.cpp:555-567`) replaces the current nozzle's raw
    matrix with `CalcFlushingVolumes`.
  - "OK" posts `storeData` with every nozzle's raw matrix and multiplier. "Cancel" and Escape post
    `quit` (`:585-587`, `:599-606`).
- The labels. `BuildTextObjStr` (`WipeTowerDialog.cpp:403-457`) names the select's first option
  after extruder 1 (`DEPUTY_EXTRUDER_ID`) and the second after extruder 0 (`MAIN_EXTRUDER_ID`,
  `slic3r/GUI/DeviceCore/DevDefs.h:101-102`). The names are looked up by printer type, the vendor
  model's `model_id` (`libslic3r/Preset.cpp:1034-1048`).
  - The lookup is `get_toolhead_display_name`
    (`slic3r/GUI/DeviceCore/DevConfigUtil.cpp:379-435`). It reads `tool_head_display_names` from
    `resources/printers/<type>.json`. Three types ship it, each with "Auxiliary"/"Main":
    - `N6`: `N6.json:99-110`;
    - `O1C`: `O1C.json:85`;
    - `O1C2`: `O1C2.json:89`.
  - Other printers fall back to "Left extruder" for extruder 1 and "Right extruder" for extruder 0.
- OK (`storeData`, `WipeTowerDialog.cpp:568-593`, then `open_flushing_dialog` `:273-290`).
  - Each nozzle's raw cells are clamped to [0, max / multiplier].
  - The p x p matrices are written back into a copy of each full segment
    (`ExpandToFullMatrix`/`expand_physical_to_full_matrix`, `:320-333, 693-705`), so mixed cells
    keep their stored values.
  - The result is set as `flush_volumes_matrix` and `flush_multiplier`. The data is stored whether
    or not it changed.
  - It then runs `set_flushing_volume_warning`, `export_selections` (which stores both keys,
    `libslic3r/PresetBundle.cpp:4279-4292`) and `update_project_dirty_from_presets`, and schedules a
    background slice.
  - `flush_volumes_matrix` invalidates the wipe tower (`libslic3r/Print.cpp:573, 603`).
    `flush_multiplier` is not listed, so it invalidates every step (`:642-645`).
  - The G-code applies the multiplier when it writes the matrix (`GCode.cpp:8275-8293`).
- Undo. The dialog takes no undo snapshot (see the decision below).

## Current Ares shell

The base is `web/slot-colour-picker` at fc8a33052, so this item reuses:

- `options/flush_matrix.rs::initialize_slot`, the per-pair volume (`SlotTransitions`), with
  `dataset` and `minimum_volumes`;
- the session's slot edits (`SlotEdit`, `plater/slot_colour.rs`), replayed after the selection's
  overrides on slice and save (`project/domain/slot_options.rs:37`);
- the slot view's `palette`, which `recolourSlot` exports verbatim;
- `transform.rs::scaled_flush_matrix` in the G-code export.

The web has no flushing-volumes button or dialog. The colour picker doc defers two things to this
item:

- exporting the recomputed matrix;
- the `auto_calculate_flush` setting.

## Included behaviour

- Core: `PlaterSession::flushing_volumes()`, the dialog's data. Its `nozzles` each carry:
  - the label;
  - the physical p x p raw matrix;
  - the defaults (`CalcFlushingVolumes`, through the same per-pair volume as `initialize_slot`);
  - the multiplier (resized with 1);
  - the minimum and maximum.

  It also returns the physical slots' numbers and colours. The labels port
  `get_toolhead_display_name` with the three shipped `tool_head_display_names` tables, keyed by the
  vendor model's `model_id`. The predictor's minimum (`get_min_flush_volume`) is added next to
  `predict`.
- Core: `FilamentSlotEdit::Flush { matrices, multipliers }`, the dialog's OK.
  - It rejects a matrix or multiplier count that does not match the nozzles, a matrix that is not
    p x p, a non-finite value, and a multiplier outside [0, 3].
  - It clamps the cells as `storeData` does. It expands each matrix over the stored segment,
    keeping mixed cells, and writes `flush_volumes_matrix` and `flush_multiplier`.
  - It is recorded as `SlotEdit::Flush` with the full values, so slice, Save Project and reopen see
    it, in order with the colour and Add/Delete edits. A later recolour recomputes only its slot's
    transitions over the edited matrix, as upstream does.
  - It is taken with its own undo snapshot (see the decision below).
  - It returns the slot view.
- Slot view.
  - `FilamentSlots.flush_modified` is `is_flush_config_modified`.
  - `palette` also carries the session's `flush_volumes_matrix`, `flush_volumes_vector` and
    `flush_multiplier`, so `export_selections` stores them verbatim after a dialog OK and after a
    recolour (`Plater.cpp:7020`). This closes the colour picker doc's deferred export.
- wasm/JS: `flushingVolumes()`, and `editFilamentSlots({ kind: "flush", matrices, multipliers })`.
- Web button.
  - A "Flushing volumes" button in the filament title bar, shown on the Delete button's condition
    and disabled while a slice or arrange runs.
  - It has the warning border while `flushModified` holds.
- Web dialog. A modal that ports `WipingDialog.html`'s behaviour listed above, with the page's
  texts:
  - the table and its colouring;
  - the per-nozzle select;
  - the multiplier;
  - "Re-calculate" from the data's defaults. These match a fresh `CalcFlushingVolumes`, because the
    dialog is modal and nothing changes the config while it is open.
  - OK, Cancel and Escape.

  The page's own slips are not ported: `handleExtruderSelect` passes ranges to
  `updateFlushMultiplier`. OK sends the edit even when nothing changed, as upstream stores it.
- Web follow-up after OK:
  - apply the returned layout;
  - drop the slice result;
  - `saveSelection` with the view's `palette`, as `recolourSlot` does.

## Architecture decision: a flush edit is undoable

**Context.** Upstream's dialog takes no undo snapshot (`open_flushing_dialog`,
`slic3r/GUI/WipeTowerDialog.cpp:273-290`), and undo does not restore `project_config`. In Ares the
flush edit is one of the session's slot edits, which the undo snapshot restores (`plater/snapshot.rs`).
A flush edit taken without its own snapshot would be dropped when an earlier slot edit is undone.

**Decision (user, 2026-12-02).** A flush edit takes its own snapshot (`takeSnapshot`), the same as the
colour edit (`docs/architecture/web-slot-colour-picker.md`). Undo reverts it and redo restores it. This
deliberately diverges from upstream, where undo leaves the flushing volumes alone.

## Decision: no `auto_calculate_flush` setting

The web has no Preferences dialog (`slic3r/GUI/Preferences.cpp:1885`). It keeps following the default
`all`, and the setting is left for a Preferences item. The tip panel drops its last sentence ("You
could disable the auto-calculate in Orca Slicer > Preferences"), which would point at a setting that
does not exist.

## Deferred

- The project dirty mark (`update_project_dirty_from_presets`). The web has no unsaved-project
  state.
- `NozzleListTable.html` and the AMS multi-colour flush colours.
- `flush_multiplier_fast` (prime volume mode Fast). The dialog edits `flush_multiplier` only, as
  upstream.

## Verification

- Rust, through the public `PlaterSession`, on a SEMM project with a mixed slot and on a two-nozzle
  printer:
  - The data:
    - physical-only colours and numbers;
    - each nozzle's p x p matrix cut from its segment;
    - defaults equal to `initialize_slot`'s per-pair volume;
    - a missing multiplier resized with 1;
    - the minimum, the maximum and the labels (fallback and a `tool_head_display_names` type).
  - The edit:
    - mixed cells kept;
    - cells clamped to max / multiplier;
    - the multiplier stored;
    - invalid counts and values rejected without change;
    - `flush_modified` before and after.
  - The edit is seen through save and reopen, through the profile slice's composed config, and in
    the G-code's `flush_volumes_matrix` (`round(raw x multiplier)`) and `flush_multiplier`.
  - A recolour after the edit changes only its slot's transitions.
- Browser E2E (`web/e2e/flushingVolumesDialog.spec.ts`):
  - The button appears with two physical slots and is gone with one.
  - Edit a cell and the multiplier, then press OK. Assert:
    - the warning border;
    - the downloaded G-code's `flush_volumes_matrix` and `flush_multiplier` lines;
    - the saved 3MF's keys;
    - the stored selection.
  - Cancel and Escape leave the bytes unchanged.
  - Undo reverts the edit, and redo restores it.
  - "Re-calculate" restores the defaults, and an out-of-range cell turns red.
  - With a wipe tower, compare the browser download byte for byte with the native slice of the
    saved 3MF. The edited matrix enters the tower, so this checks the whole route.
