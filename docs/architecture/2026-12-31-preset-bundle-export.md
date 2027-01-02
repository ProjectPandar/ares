# Preset bundle export and bed-asset import

Source: `ExportConfigsDialog` (`CreatePresetsDialog.cpp:3606-4480`), `Preset::save`
(`Preset.cpp:765-838`), `ConfigBase::save_to_json` (`Config.cpp:1557-1605`) and
`append_printer_bed_assets` / `PresetBundle::import_presets` bed handling
(`PresetBundle.cpp:2338-2590`). The core keeps the dialog choices and the five
archive kinds on `PresetCatalogHandle`; the catalog is not serialized again for
export.

## Export rules

- Choices use the original's user predicate (`Preset.hpp:282-283,318-320`):
  `Catalog::is_user_preset` requires user scope, excludes presets imported from a
  bundle (`from_bundle`) and project-embedded presets. Importing an
  `.orca_printer` therefore does not list its printer, filaments or processes in
  the export dialog, matching `ExportConfigsDialog::data_init` (`:4453-4490`).
- True user preset names have no `/`; archive member names and manifest
  `printer_config` / `filament_config` / `process_config` entries are the same
  entry paths.
- Printer members are the complete resolved printer dump (`Preset::save(nullptr)`):
  `version`, `name`, `from = User`, sorted keys, tab indentation, newline, with
  the seven host fields removed. Filament and process members use the stored
  user file bytes when present.
- When stored bytes are absent (the browser's normal case for presets saved in
  the page or reloaded from storage), the member is `Preset::save(parent)`:
  headers plus the differing keys and the preset id/variant keys, or the full
  config for a root preset (plus `filament_id` for a root filament). Save As and
  this fallback share `project::write_preset_document`.
- `companions()` selects compatible user filaments/processes from the default
  print (`compatible_print`); the original carries the selected process from
  printer to printer.
- Bed asset slots and the extension rule live once (`profiles/bed_asset.rs`),
  shared by export and import. Invalid manifest entries or archive members are
  skipped like native missing/unreadable files.

## Known differences that stay

- **Bundle id and version**: the browser has no NetworkAgent; `bundle_id` is
  `offline_<name>_<local_time>` and `version` is `""`. Native with a signed-in
  agent writes the user id and agent version.
- **Member times**: every ZIP member uses the caller's local time; native's
  member times can differ for files copied from the filesystem.
- **List order**: native keeps printer/filament choices and some manifest arrays
  in unordered maps; Ares uses preset collection order. Contents are equal.
- **Compressed bytes**: Ares writes deflate level 6 with the Rust `zip` crate;
  uncompressed member bytes match, compressed bytes may differ.
- **`companions()`**: starts from the default print instead of the process
  currently selected on each printer.

## Dialog beside the original's dialog

Pictures: original `~/ares-evidence/w35/todo746/runs/{radio-test5,choices-test}/screenshots/`
(`printerbundle3.png`, `filament_bundle.png`, `printer_presets.png`,
`filament_presets.png`, `process_presets.png`); browser
`~/ares-evidence/w35/todo746/browser-dialog/browser-{printer_bundle,filament_bundle,printer_presets,filament_presets,process_presets}.png`.

Differences (one sentence each):

1. The original dialog has a left `Presets` column label beside the radio list; the browser dialog omits that column label and shows the same five radio labels in a single column.
2. The original is a native light dialog panel; the browser dialog is a themed modal with the app's dark/light theme and a header close button.
3. The original places the `OK` button to the left of `Cancel`; the browser dialog places `Cancel` to the left of the primary `OK`.
4. The original lists printer checkboxes in one horizontal row; the browser lists the selected kind's checkboxes vertically under `User presets`.
5. The original's `Include custom bed texture and model` checkbox sits directly under the printer-bundle description; the browser places it in the same position but with the app's checkbox styling.
6. The original's `Preset type` radio list is unlabeled as a group; the browser exposes the same list in a labelled `Preset type` radiogroup for accessibility.
