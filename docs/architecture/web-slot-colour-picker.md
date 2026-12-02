# Web filament slot colour picker

## Source boundary

This slice ports OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) GUI behaviour.
Paths are relative to `src/`.

- The button. `PlaterPresetComboBox` gives each filament row a 20 px swatch button, `clr_picker`,
  with the tooltip "Click to select filament color" (`slic3r/GUI/PresetComboBoxes.cpp:913-981`).
  A press opens `show_default_color_picker` (`:1618-1627`). The exception is a preset whose name
  starts with "Bambu", which opens `FilamentPickerDialog` first (`:925-972`). Then
  `EVT_FILAMENT_COLOR_CHANGED` is queued for the slot (`:977-979`). Only physical slots have this
  combo. Mixed slots are listed separately (`update_mixed_filament_list`).
- The value. `filament_color_picker_value` (`:90-104`) reads slot `i` of three keys in
  `PresetBundle::project_config`:
  - `filament_colour[i]`, the primary colour.
  - `filament_multi_colour[i]`, space-separated colours. It falls back to the primary colour.
  - `filament_colour_type[i]`: `"0"` is a gradient, `"1"` is a solid or multi-colour slot. A slot
    counts as a gradient only when it has more than one colour.

  The three keys are project options (`libslic3r/PresetBundle.cpp:125-131`). They are defined at
  `libslic3r/PrintConfig.cpp:3061-3085`, with defaults `#F2754E`, `""` and `"1"`.
- The dialog. `ColorPickerDialog` is opened with gradients and alpha allowed, and up to 7
  gradient colours (`slic3r/GUI/ColorPickerDialog.hpp:23-44`). Its value helpers are in
  `ColorPickerDialog.cpp:276-313`:
  - `filament_color_picker_selection`: the stored value as a selection. A solid has exactly one
    colour; a gradient has 2 to 7 colours in their stored order.
  - `filament_color_picker_initial`: the selection, else the first colour as a solid, else the
    primary colour, else black.
  - A multi-colour slot that is not a gradient cannot be shown as a selection, so the dialog opens
    with `preserve_multi_color` set.
  - `filament_color_picker_changed`: compares the encoded `#RRGGBBAA` bytes. An unchanged result
    is not written, so an unrepresentable multi-colour value is left as it is.
  - `filament_color_picker_result`: encodes the result in upper-case hex, and drops `FF` alpha to
    `#RRGGBB`.

  The page itself is `resources/web/dialog/ColorPickerDialog/` (`colorpicker-model.js` holds the
  pure helpers).
- The edit. `sync_colour_config` (`PresetComboBoxes.cpp:1629-1663`) resizes the three vectors to
  the slot. It sets slot `i` to the colours joined by spaces, the first colour, and `"0"`/`"1"`.
  It applies them to `project_config`, then calls, in order:
  - `update_project_dirty_from_presets`;
  - `export_selections` (`PresetBundle.cpp:4232-4292`), which stores `filament_colors`,
    `filament_multi_colors` and `filament_color_types` under the printer in the app config;
  - the combo's `update()`;
  - `Plater::on_config_change`.
- The plater follow-up.
  - `on_config_change` (`slic3r/GUI/Plater.cpp:21593-21602`) copies the colours into the plater
    config (`:21545-21555`) and schedules a 3D scene update. The object list and swatches are
    refreshed.
  - `filament_colour` invalidates only the G-code export step (`libslic3r/Print.cpp:273, 320`). The
    G-code config block (`GCode.cpp:8272-8382`) writes `filament_colour` and
    `filament_multi_colour`. Its `extruder_colour` line also prints `filament_colour`
    (`:8375-8376`). `filament_colour_type` is a banned key there (`:8357`), so it is not written.
  - `on_filament_color_changed` (`Plater.cpp:14082-14098`) clears the slot's AMS multi-colour
    entry. It updates the mixed list. With `auto_calculate_flush` other than `disabled` (the default
    is `all`, `libslic3r/AppConfig.cpp:536-537`), it runs `auto_calc_flushing_volumes(slot)`
    (`Plater.cpp:6988-7026`). That recomputes, for every nozzle, the slot's row and column of
    `flush_volumes_matrix` (`auto_calc_flushing_volumes_internal`, `:7029-7128`), then exports the
    selections again.
- The swatch. `get_extruder_color_icons` (`slic3r/GUI/wxExtensions.cpp:572-603`) draws a slot with
  one colour as a plain swatch. A multi-colour slot is drawn as colour bars, and a gradient slot as
  a gradient.
- Undo. Neither the colour edit nor the filament Add/Delete takes an undo snapshot
  (`Plater.cpp:5826-6029`).

## Current Ares shell

- The sidebar swatch (`web/app/src/sidebar/FilamentSection.tsx:95-101`) is a plain `span`. It shows
  `filament_colour[i]` from `filamentPalette` (`state/filamentAssignment.ts:9-16`), and nothing
  edits it.
- The palette lives in two places:
  - The selected-preset route keeps the three keys in `PresetSelection.filamentProject`. Slices
    and Save Project send them as overrides (`state/presetSlice.ts:63-73`, `state/saveProject.ts`),
    and `saveSelection` exports them (`state/presetPersistence.ts:33-62`).
  - The core `PlaterSession` holds the project's slots. Its edits (`FilamentSlotEdit`,
    `crates/ares-core/src/plater/physical_slots.rs`) are kept as `slot_changes`. Slices and saves
    replay them after the overrides (`project_slice/profile_entry.rs:136`, `plater/save.rs`). Once
    a slot has been edited, the web palette is the session's slot view (`edited`).
- `options/flush_matrix.rs::initialize_added_slot` already ports
  `auto_calc_flushing_volumes_internal` for one slot. It is used when a slot is added.
- `docs/architecture/web-physical-filament-slots.md` defers "palette/colour editing".

## Included behaviour

- Core. A new `FilamentSlotEdit::Colour { slot, colours, gradient }` edits a physical slot through
  `PlaterSession::edit_filament_slots`.
  - It is taken with its own undo snapshot (see the decision below).
  - It rejects a mixed or missing slot. It also rejects a selection the dialog cannot produce: one
    colour for a solid, 2 to 7 for a gradient, each `#RRGGBB` or `#RRGGBBAA`. It stores colours as
    `filament_color_picker_result` writes them: upper case, with `FF` alpha dropped.
  - It writes the three keys as `sync_colour_config` does, with the vectors resized as there.
  - It then recomputes the slot's flush row and column for every nozzle. This reuses the
    `initialize_added_slot` calculation, generalised to any physical slot, from the primary colours
    (`get_extruder_colors_from_plater_config`; the multi-colour list there is the AMS one).
    Upstream leaves a cell from the edited slot to a support filament unchanged: its write is inside
    the non-support branch (`Plater.cpp:7101-7125`). The recolour keeps that cell; Add keeps its
    current behaviour.
  - It is recorded as a slot change, so the slice, Save Project and reopen all see it. Replaying it
    after the selection's overrides gives the same project config as the session.
  - It returns the slot view.
- Slot view. `FilamentSlot` also carries the slot's colours and whether it is a gradient, so the web
  can draw upstream's swatch without parsing config.
- wasm/JS: an `editFilamentSlots({ kind: "colour", slot, colours, gradient })` request. It returns
  the layout as Add/Delete do.
- Web button and dialog.
  - The slot swatch becomes a button labelled "Click to select filament color" for physical slots.
    It is disabled while a slice or arrange runs.
  - It opens a modal colour dialog seeded with `filament_color_picker_initial`. As on the page, it
    has a solid/gradient switch and a spectrum (hue across, lightness down) with a saturation
    slider. It has a hex field (`RRGGBBAA`), an opacity percent field, and the HSL and RGB fields.
    It shows 2 to 7 ordered gradient stops with add/remove, the original and current colour
    previews, and OK and Cancel buttons.
  - The pure helpers are ported from `colorpicker-model.js` and `ColorPickerDialog.cpp:276-313`.
  - OK commits only when the encoded selection changed. Cancel commits nothing.
- Web follow-up.
  - A commit applies the returned layout and invalidates the slice result (G-code step only).
  - With a preset selection it calls `saveSelection` (`export_selections`) with the session's
    stored `filament_colour`, `filament_multi_colour` and `filament_colour_type` (the view's
    `palette`) over the selection's palette. They are written verbatim, as upstream does
    (`PresetBundle.cpp:4264-4273`). Only the edited slot's values change, so an empty multi-colour
    entry or a one-colour type "0" in another slot stays as it is. `filamentProject` itself is not
    written: once a slot is edited the session's view is the palette, so an undo that clears the
    session's slot edits also restores the earlier palette.
  - Swatches in the sidebar, object list and viewport follow the returned palette. They show bars
    for multi-colour slots and a gradient for type `"0"`.

## Architecture decision: a colour edit is undoable

**Context.** Upstream keeps colours in `project_config`, which undo does not restore. Ares stores
slot edits in the session's undo snapshot (`plater/snapshot.rs`, user decision of 2026-11-23 in the
physical-slots doc). A colour slot change taken without its own snapshot would be dropped when an
earlier, unrelated edit is undone.

**Decision (user, 2026-12-02).** A colour edit takes its own snapshot (`takeSnapshot`), like the
other slot edits, so undo reverts it and redo restores it. This deliberately diverges from upstream,
where undo leaves colours alone: in Ares, undo never loses a later slot edit.

## Deferred

- `FilamentPickerDialog`, the official filament picker for "Bambu" presets. It needs the
  downloaded `filaments_color_codes.json` and the network agent's ID mapping. The web uses the
  default picker for every preset.
- Dialog extras: the named palettes and search (`palettes.js`), favourites in the app config
  `color_picker` section, and the screen eyedropper.
- `ams_multi_color_filment` clearing (AMS) and the mixed-filament list refresh. Mixed authoring is
  deferred, and mixed slots get no picker.
- The project dirty mark (`update_project_dirty_from_presets`). The web has no unsaved-project
  state.
- The flush matrix in the app-config export. Upstream exports the recomputed matrix
  (`Plater.cpp:7020`). The returned layout has no flush data, so the stored matrix stays the
  selection's until the flush dialog item; the slice and Save Project use the recomputed one.
- The `auto_calculate_flush` setting. The web follows the default `all` and recomputes on every
  colour change. A setting to disable it belongs to the flush dialog item.

## Verification

- Rust, through the public `PlaterSession`:
  - Set slot 2 of a two-slot SEMM project to a gradient, and slot 1 to a solid with alpha.
  - Assert the three keys, the per-nozzle flush row and column against `initialize_added_slot`'s
    calculation, and that every other transition is unchanged.
  - Assert the same through save and reopen, and through the profile slice's composed config.
  - Assert that a mixed slot, a missing slot and an invalid colour count are rejected without
    change.
- Browser E2E (`web/e2e/slotColourPicker.spec.ts`):
  - Open the picker on slot 2 and set a hex colour, then switch to a two-stop gradient and press OK.
  - Assert the swatch's drawn colours, the saved 3MF's three keys, and the downloaded G-code's
    `filament_colour`, `filament_multi_colour` and `extruder_colour` lines, and that there is no
    `filament_colour_type` line.
  - Cancel and an unchanged OK leave the bytes unchanged.
  - A single-extruder case compares the browser download byte for byte with the native slice of an
    independent archive that holds the picked colour. With no wipe tower, flush does not enter the
    G-code, so the colour route is compared on its own. There is no Native reference for the
    GUI-only flush recomputation; the Rust test covers it against the existing port.
