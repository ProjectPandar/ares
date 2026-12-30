# Web unsaved preset dialogs (TODO 719)

Browser presentation of `UnsavedChangesDialog.cpp:898-1955`, `Tab.cpp:7532-7683`,
`Tab.cpp:7864-7945`, `GUI_App.cpp:9358-9490`, `Plater.cpp:16113-16136,
16205-16240`, `PresetComboBoxes.cpp:1066-1085` and
`ConfigValueFormatter.cpp:73-319`.

## Core boundary

`ares-core` owns the decisions and raw values:

- `preset_change_rows`: deep dirty rows, hidden search-less keys removed,
  `extruders_count` row added for a changed nozzle count. Each row carries
  `key`, `old_value` and `new_value` as raw config values (`null` for a missing
  option). `preset_transfer` returns the target config after the ticked rows
  moved and `transferable` / `no_transfer_variant` reasons.
- `preset_saved_config` puts unticked rows back to the old values before a save;
  `preset_keep_config` keeps the ticked whole rows for a new project.
- `unsaved_header`, `project_preset_prompt`, `remembered_preset_action`,
  `save_needs_name_dialog` and `transfer_missing` own texts, action lists and
  remembered-choice masks.
- The browser never recomputes dirty diff or transfer applicability. It sends
  the edited overrides to the catalog and renders the returned rows.

## Value text (browser, beside `fieldValue.ts`)

`presetValueText.ts` formats a raw old/new value with the option definition,
matching `ConfigValueFormatter.cpp::get_string_value`:

- missing option or nil vector element: `N/A`; indexed element beyond the list:
  `Undefined`.
- enum/index values use `enum_labels` (falling back to `enum_values`), including
  the fill-pattern lists.
- integers without an index join with commas; booleans, percents, floats and
  enums without an index show entry 0. A scalar/entry percent is a whole number
  with `%`; floats use at most four decimals, trailing zeroes dropped.
- `compatible_printers` / `compatible_prints`: one name per line, `All` when
  empty; `gui_flags == "serialized"` strings join with `;`.
- points are `[x,y]` (`printable_area`, `thumbnails`, `head_wrap_detect_zone`
  and `wrapping_exclude_area` use the `%ix%i, ...` thumbnail form;
  `bed_exclude_area` uses its serialized points).

The formatter is tested against the pinned C++ source with a small standalone
program, then by unit cases over every option kind.

## Dialog rules

- Every option row has a check box; type (`Process settings`, `Material
  settings`, `Printer settings`), page/category and group headers have boxes
  with indeterminate state when partly ticked. Rows are grouped by preset type,
  then page, then group, in settings layout order.
- Preset switch (process, filament, printer tab or programmatic printer
  selection): title `Transfer or discard changes`; header
  `unsaved_header(name, transferOffered)`; buttons Transfer (when the target
  name exists/can be loaded; filament type must match; the printer's own preset
  never transfers), Discard, Save, Cancel. Incompatible targets keep Transfer.
  No remember box; never uses `save_preset_choise`.
- Printer change asks each dirty dependent preset (process then filament) in
  its own dialog. Cancel stops the switch only when that preset is not
  compatible with the new printer; a compatible preset keeps its edits and
  continues. Dirty incompatible edits are dropped after the answer. With
  `no_transfer_variant` (old/new `printer_extruder_variant` differ) Transfer
  stays, ticked `key#index` rows are dropped and the source `Use Modified
  Value` OK dialog is shown.
- Another process with a dirty filament asks the filament dialog too with the
  same compatibility Cancel rule. A transferred filament draft applies to the
  filament preset selected after the switch.
- Filament slots: one edited filament preset at a time; all slots naming it see
  the draft. With several filament slots a sidebar pick asks nothing; the
  question comes when the editor opens for a slot with another preset. With one
  slot the pick asks at once.
- New project: first the general question `The current project has unsaved
  changes. Would you like to save before continuing?` (Yes / No / Cancel,
  remembered in `save_project_choise`), then one dialog for all dirty presets
  (rows grouped by type) with Transfer (Keep), Discard and Save only if the
  project was not saved just now, and `Remember my choice.`.
- Open project: same first question; if not saved just now, one dialog with
  Discard, Save and `Remember my choice.`, no Transfer.
- Close page: the browser only exposes its general close question; documented
  difference from the desktop dialog.
- Save: user/project presets overwrite their own name directly; system, default
  and bundle presets open the save dialog. One save dialog asks all needed
  names; Cancel returns to the unsaved dialog. Unticked rows are put back to the
  old value before saving.
- Remembered answer: `save_preset_choise` stores action 1 Transfer, 2 Discard,
  3 Save, used only when the matching button is offered (Transfer needs
  Transfer, Discard needs Save, Save always). A remembered Save still opens the
  dialog and fills names (documented fix of the original's empty-name bug).
  Project remember values are `yes` / `no`.
- Delete has no edited-values question; after deletion the parent, else the
  next visible preset behind, else before is selected; deleting an own root
  printer also deletes its process/filament presets.

## Browser state and wiring

- `unsavedChanges.ts` drives the global dialog and action application for
  process, filament and printer selections. Process draft stays `processDraft`;
  filament drafts are keyed by the edited preset name and only one edited
  filament preset is kept; sidebar multi-slot picks do not prompt.
- `save_preset_choise` and `save_project_choise` are stored in `ares.config`
  (`StoredConfig`), so remembered choices survive reload.
- The dialog is mounted once in `Shell.tsx`; dialogs use native `<dialog>` with
  role/name, checkboxes with indeterminate mixed state, and accessible labels
  (`Settings`, `Old Value`, `New Value`, `Remember my choice.`).

## Differences from the desktop dialogs

- A printer change asks for dirty process and filament presets before the new printer is selected. Cancel stops the
  printer change even when the old preset would be compatible with the new printer: the desktop applies the new printer
  first (`update_selections`) and loses those edits, so this page keeps them instead.
- On a process change with a compatible filament, Discard and Transfer act on the filament as their labels say; the
  desktop keeps every filament edit when the filament is compatible (`Tab.cpp:7619-7625`). Cancel keeps the edits and
  continues the process switch in both.
- Saving a filament preset from the unsaved dialog renames every slot that uses the edited preset
  (`replaceFilamentSlotName`). The desktop save path changes only slot 1 (`Tab.cpp:7790`).
- Value labels for non-infill enums follow the enumerator number (`enum_labels[value]`) like the desktop; options whose
  enumerator numbers and token positions differ can therefore show a different label from the settings field.

## Source comparisons

`tools/chain-probe/value-text.nix` builds `ARES_VALUE_TEXT_BIN` from the pinned
`ConfigValueFormatter.cpp:73-319`, the `Field.cpp` number/thumbnail helpers and the
`UnsavedChangesDialog.cpp:1879-1949` label span. With that variable set,
`preset-value-text-oracle.test.mjs` compares every option of the three preset types with
two values plus indexed, empty and nil cases, and `preset-label-oracle.test.mjs` compares
H2D four-variant, two-nozzle-without-variants and X1C labels.

## Creating or opening a project: the second question

`confirmPresetChanges(leave, projectSaved)` is the second question of new/open project
(`Plater.cpp:16119-16133`, `:16213-16223`, dialog `GUI_App.cpp:9358-9484`). It lists
every changed preset together — printer (`printerDraft`), process (`processDraft`) and
every changed filament (`filamentDrafts`) — and returns `false` only on Cancel. The
dialog writes its own text (`UnsavedChangesDialog.cpp:1438-1456`): "You have previously
modified your settings." and, when Transfer is offered, "You can discard the preset
values you have modified, or choose to transfer the modified values to the new project";
the captions are "Creating a new project" and "Load project". New project offers Transfer,
Discard and, when `projectSaved` is false, Save; open project offers Discard and Save and
is skipped when `projectSaved` is true. The single remembered value lives in
`save_preset_choise` (`UnsavedChangesDialog.cpp:914-930`): 1 Transfer, 2 Discard, 3 Save,
where a remembered Discard needs the Save button in the offered actions. Keep/Transfer
writes the ticked rows back onto each preset through `preset_keep_config` and leaves
those drafts for the new project. Discard and Save clear all drafts. Save asks a name
only for presets that cannot be overwritten (system, default, bundle) in one dialog;
own and project presets keep their name. If drafts have no listable rows, the drafts are
cleared before continuing. Deleting a preset does not ask the new-project question: its
own changes go with it, then the dependent filament/process questions run with the
replacement target and their returned drafts are written after deletion.

An opened project without a chosen printer (`presetSelection === null`) keeps its process
edits in `overrides`, not in `processDraft`. The desktop treats that edited project preset
as a changed preset like any other. This page does not include those `overrides` in the
question yet: `overrides` also holds project configuration keys that are not part of a
preset collection, so selecting and saving them needs a project-preset boundary that the
browser selection does not have. This is tracked as **TODO 754** (W1, table first).

The Preferences dialog's "Clear my choice on..." section (`Preferences.cpp:1975-1990`)
clears `save_preset_choise` ("Unsaved presets") and the first project question's
`save_project_choise` ("Unsaved projects") without changing either question's behaviour.
