# Web preset editor and upstream Preset.cpp oracle

The web settings dialogs edit the selected Process, Filament or Machine preset
through `ares-core` rather than the project overrides map. The port follows
OrcaSlicer v2.5.5 (`Preset.cpp:4185-4270` `deep_diff`, `:4273-4288`
`dirty_options`, `:3496-3650` `save_current_preset`, `:3716-3735`
`delete_current_preset`, `SavePresetDialog.cpp:202-293` `check_preset_name`).

- `preset_config`, `preset_dirty_options`, `preset_save_as`,
  `preset_save_name`/`preset_check_name`, `preset_can_delete` accept process,
  machine and filament kinds. Dirty options keep upstream's `key#idx` deep
  diff, nullable/N/A elements, the `extruders_count` synthetic entry, and the
  shallow `ConfigBase::diff` mode.
- Save As supports overwriting an existing user preset, detach, the project
  preset form, the system-preset/alias/name refusals and existing-name warning,
  parent-diff serialization with nullable variant `nil` groups, canonical Point
  and thumbnail serialization, and the filament `compatible_printers` prefill.
  The saved JSON matches upstream `Preset::save` (metadata `name`/`from`/
  `version`, no `type` field; imports derive the kind from the identity keys).
- `PresetCatalogHandle::replace_import` and `delete_preset` replace/remove a
  user preset; the WASM catalog keeps its cached JSON in sync. A saved child
  restored before its parent resolves once the parent joins the catalog.
- `tools/chain-probe/preset-editor.nix` builds `preset-editor-probe` from the
  pinned v2.5.5 `Preset.cpp`, `Config.cpp`, `PrintConfig.cpp`, `MaterialType.cpp`,
  `utils.cpp`, `InstanceLock.cpp`, `LocalesUtils.cpp`, `GCode/Thumbnails.cpp`,
  `semver.c`, `miniz.c` and the original `check_preset_name` cut out of
  `SavePresetDialog.cpp`; `crates/ares-cli/tests/orca_parity/preset_editor_probe`
  compares it over real vendor presets (including the two-nozzle BBL H2D).
- The Filament dialog edits a draft with Save As/overwrite/Delete and applies
  it to slicing/project save through the profile request. The Printer dialog
  and Transfer remain follow-up slices.

## Review corrections against v2.5.5

- Named preset drafts: `ProfileSliceOptions.preset_edits` carries
  `[{kind, name, overrides}]`; `Catalog` applies each edit as the resolved
  preset's last layer before slots compose (`PresetBundle::full_fff_config`,
  `PresetBundle.cpp:5536-5841`), so slots A/B/A and H2D variant slots edit
  only the named preset. Project refresh applies the same drafts to
  `filament_settings_id` slots before `project_selection::refresh`
  (`Metadata/project_settings.config`).
- Closing a Filament settings dialog hides it (`ParamsDialog.cpp:63-107`),
  keeping the edited draft until another preset is selected.
- Project-embedded presets save through `Preset::save`'s early return
  (`Preset.cpp:765-842`) into the 3MF (`Metadata/{process,filament,machine}_settings_N.config`),
  never into browser preset storage. One unreadable stored document is
  skipped with a notice and kept stored; other documents load.
- Save As / Delete rename or clear every slot using the old preset name
  (`Sidebar::update_presets_from_to`, `Plater.cpp:4192-4212`).
- Saving a child preset under its parent's name has no self-inherit; the
  parent is resolved and `inherits` is empty (documented divergence from
  `Preset::save`'s self-parent output).
- Whole-list options come from option metadata `gui_flags == "serialized"` or
  `gui_type == plugin_picker` (`Preset.cpp:4173-4183`); vector element diffs
  are exact except `FloatOrPercent` (`Config.hpp:62,725-734`), while scalar
  floats keep `is_approx` (`Config.hpp:834`).
- Name checks report incompatible existing presets (`SavePresetDialog.cpp:226-233`)
  and aliases only count visible presets that are compatible or selected
  (`Preset.cpp:3891-3906`).
- Deleting refuses inherited presets with the child list and asks with
  No as default; root filament presets carry the filament-in-use note
  (`Tab.cpp:8434-8515`).
- `Tab::validate_filament_temperature_pairs` (`Tab.cpp:8870-8962`) is checked
  before Save (`Tab.cpp:8270`) and dialog close (`ParamsDialog.cpp:80-85`);
  warning text and the session-only "Don't warn again for this preset" live
  in `preset_temperature.rs`.
- `extruders_count` is no longer accepted by `ConfigOverrides::from_json`; the
  preset editor receives it as its own argument (`Tab.cpp:1123-1129`).
- Reference probe definitions cut `PresetNameStatus` (`SavePresetDialog.hpp:33`),
  `PresetBundle::ORCA_*` (`PresetBundle.cpp:394-395`) and `check_preset_name`
  (`SavePresetDialog.cpp:202-293`) from the pinned sources.

## Review corrections (2.5.5)

- An imported bundle keeps its sibling profiles when a preset is overwritten or deleted;
  imported presets become ordinary user presets, so an overwrite is persisted as the saved user
  copy and a deletion rewrites the stored bundle file (and IndexedDB) instead of returning after
  a reload or vendor change (`PresetBundle.cpp:1450-1549`, `Preset.cpp:3496-3650`).
- Only the saved or deleted preset's filament draft is dropped; saving a process keeps other
  filament drafts (`Tab.cpp:7233-7267`, `Panel.cpp` preset switch rules stay for the unsaved
  changes slice).
- System scope is the vendor collection, not the imported `from` field
  (`PresetBundle.cpp:8324`); name-check compatibility and alias visibility use the active printer,
  process and installed filament list (`Preset.cpp:3891-3906`).
- The Save preset dialog starts with `<name> - Copy` for a system preset and the own name for a
  user preset, shows User Preset / Preset Inside Project radio buttons and puts Detach from
  parent (with the parent below) under Developer mode (`SavePresetDialog.cpp:60-196`).
- The filament temperature warning dismissal is page session state; core keeps no static state.

## Unsaved preset changes (TODO 719)

Source: `Tab.cpp:7532-7683,7864-7938`, `UnsavedChangesDialog.cpp:898-1955`,
`GUI_App.cpp:9358-9490`, `Plater.cpp:12975-13110,16113-16136,16205-16240,18225-18250,19265-19300`,
`PresetComboBoxes.cpp:1066-1085`, `MainFrame.cpp:700-715`.

Every option row of the dialog has its own check box; type, category and group headers have boxes
(half ticked = partly). Save puts unticked options back to the old value before saving; Transfer
moves only ticked options; Discard moves nothing. The dialog groups all dirty presets in one view
by preset type. The dialog never lists dirty options the settings search does not know
(`printer_model`, `default_print_profile`, `printer_settings_id`); they are never transferred and
Save keeps them. If no row remains, new/open project drop the edits without a question.

| Leaving an edited preset | Dialog and buttons | Transfer | Remembered | Ares today |
|---|---|---|---|---|
| Same tab: another preset | "Transfer or discard changes": Transfer / Discard / Save / Cancel. Save uses the save dialog for system/default/bundle presets; user/project presets save under their own name directly; Cancel from save returns here. One save dialog asks all needed names. | Present when a target name exists, the target can be loaded, and (filament only) `filament_type[0]` of the edited preset equals the target; printer's own preset never transfers. Incompatible target keeps Transfer. | Switching a preset has no remember box and never uses `save_preset_choise`. | Process uses `mayReplaceProcess` (Discard/Cancel only); filament/printer drafts are kept silently. |
| Printer change: dirty process and/or filament | One dialog for ALL dirty presets (process and filament, compatible or not); Cancel stops the switch only when that preset is not compatible; compatible presets keep edits. Dirty incompatible edits are dropped after the answer. | Same rules; `no_transfer_variant` (`printer_extruder_variant` differs) keeps the button, drops ticked `key#index` options and shows "Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters." (title "Use Modified Value", OK only). | No remember box for preset switching. | `mayReplaceProcess` checks only process; filament silently refreshes. |
| Another process with a dirty filament | The process tab also asks for the dirty filament with the same Cancel rule (stops only when filament is not compatible with the new process). | Same. | No remember box. | No filament dialog. |
| Filament slot | Several filaments: choosing another preset for a slot in the sidebar asks nothing; the question comes when the editor opens for a slot with another preset (`switch_to_tab`). One filament: asks at once. One edited filament preset; all slots with that name use edited values. | Same; edited filament type mismatch suppresses Transfer. | No remember box. | Per-preset draft map; several drafts exist. |
| New project | First question: "The current project has unsaved changes. Would you like to save before continuing?" Yes / No / Cancel, remembered in `save_project_choise` (`yes`/`no`). Then Transfer (KEEP) / Discard / Save only if the project was not saved just now, with "Remember my choice". | Same. | `save_preset_choise` = action number (1 Transfer, 2 Discard, 3 Save); key used only if matching button is offered; remembered Save still shows the dialog and fills names (fix of original bug). | No project question. |
| Open project / open G-code project | Same first question as new project; after Yes only if project was not saved just now: Discard / Save, with "Remember my choice"; no Transfer. | Not offered. | Same. | No question. |
| Close | Same as open project; in the browser only the browser's general close question is possible (difference). | Not offered. | Same. | No question. |
| Delete preset | Delete confirmation only; no question for edits. Next selection: parent; else next visible behind it; else before it. Deleting an own ROOT printer also deletes process/filament presets made for it. | Not applicable. | None. | Drafts for other presets preserved. |

Texts (`update()`): title "Transfer or discard changes"; "You have changed some settings of
preset \"%1%\"." plus "\nYou can save or discard the preset values you have modified." or
"..., or choose to transfer the values you have modified to the new preset." Remembered answer:
`save_preset_choise` (1 Transfer, 2 Discard, 3 Save) for dialogs with the box, only when the
matching button is offered; `save_project_choise` (`yes`/`no`) for new/open/close.
