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
