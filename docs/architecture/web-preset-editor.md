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
