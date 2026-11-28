# Edit and save a selected process preset without a model

## Premise and scope

The Process tab currently reads from `presetValues(file, scene, selection)` in
`web/app/src/state/presetSlice.ts`. `usePresetValues` in `sidebar/ProcessSettings.tsx`
requires both the file and scene and checks whether the plate can slice. With no model,
`ProcessSection.tsx` shows “Settings appear once the presets are selected” even when a
process is selected. A plate's ability to slice should not determine whether its
selected process preset can be edited.

This slice covers the existing editable FFF **Process** fields for an explicitly selected
preset, whether or not there is a model. It adds **Save As** for a new browser user preset.
It leaves direct project settings and their editing path unchanged. The **Filament** dialog
already reads selected values without a model and stays read-only. The **Printer** dialog
remains a read-only view of a loaded project's settings. Making those two tabs editable,
adding a model-free Printer dialog, and saving those kinds are separate slices.

## OrcaSlicer source

All line references are under `src/` at OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

| Behavior | Source |
| --- | --- |
| The tab binds to the edited config, not a model or composed plate config. Selecting a preset copies the collection entry into its edited copy; the tab reloads its fields from that copy. | `slic3r/GUI/Tab.cpp:773–780` (`load_initial_data`), `1774–1780` (`reload_config`), `7233–7267` (`load_current_preset`); `libslic3r/Preset.hpp:739–766` (`get_selected_preset`, `get_edited_preset`); `libslic3r/Preset.cpp:4272–4282` (`select_preset`). |
| Dirty options are differences from the selected config. Reset restores the selected config. When switching a dirty preset, Cancel leaves it alone; an accepted switch discards the old edited copy before selection. | `libslic3r/Preset.hpp:804–808` (`discard_current_changes`), `894–899` (`current_is_dirty`, `current_dirty_options`); `libslic3r/Preset.cpp:4072–4079` (`update_dirty`); `slic3r/GUI/Tab.cpp:1568–1582`, `1599–1613` (`update_dirty`), `7560–7563`, `7692–7702`, `7814–7820` (`may_discard_current_dirty_preset`). |
| The save dialog validates the name against the collection. Saving under a new name copies the edited config, clears its system identity, assigns the new `print_settings_id`, selects it and saves it. A system preset or root user preset becomes the parent; a derived user preset keeps its parent. | `slic3r/GUI/SavePresetDialog.cpp:202–293` (`check_preset_name`), `295–333` (`Item::update`); `slic3r/GUI/Tab.cpp:8237–8270`, `8287–8298` (`save_preset`); `libslic3r/Preset.hpp:926` (`is_base_preset`); `libslic3r/Preset.cpp:3446–3455`, `3509–3586` (`save_current_preset`). |
| The saved user document contains differences against the resolved parent, not just the options dirty in this session. It also carries the extruder identity/variant keys when applicable and uses native scalar and vector JSON forms. Loading applies the child config to its resolved parent, inherits `filament_id` where applicable, and rejects an unresolved nonempty parent. | `libslic3r/Preset.cpp:785–857` (`Preset::save`), `1906–1947` (preset loading); `libslic3r/Config.cpp:545–555` (`diff`), `1557–1589` (`save_to_json`). |
| Startup loads system and user presets before restoring selections. App config stores the selected **name**, not unsaved option values; the edited copy is reconstructed from the collection. | `slic3r/GUI/GUI_App.cpp:3723`; `libslic3r/PresetBundle.cpp:891–916`, `1501–1519` (`load_user_presets`), `4059–4084` (`load_selections`), `4232–4254` (`export_selections`); `libslic3r/Preset.cpp:4272–4282`. |
| The normal combo lists visible compatible non-system, non-project, non-bundle entries under “User presets”. Compatibility uses a printer-name list or a printer expression when the list is empty; filament compatibility also considers the active process. | `slic3r/GUI/PresetComboBoxes.cpp:1244–1255`, `1301–1306`, `1342–1365`, `1486–1506` (`PlaterPresetComboBox::update`); `libslic3r/Preset.cpp:902–973` (`is_compatible_with_print`, `is_compatible_with_printer`); `libslic3r/PresetBundle.cpp:8833–8856` (`update_compatible`). |
| Slicing is separate from tab reload. The bundle combines defaults, edited process and printer, project settings and selected filaments, retains filament identities, and removes singular compatibility fields from the composed config. | `libslic3r/PresetBundle.cpp:5534–5542`, `5625–5654`, `5655–5776`, `5789–5797`, `5818–5836` (`full_fff_config`). |

## Destination and behavior

- **Read the selected process.** In `web/app/src/sidebar/ProcessSettings.tsx` and
  `ProcessSection.tsx`, the explicit preset view reads its own resolved Process config
  through the existing preset catalog in `web/app/src/state/presetCatalog.ts`. It reuses
  `SettingsPages` and the field codecs. The catalog read uses the loaded Process
  collection in `crates/ares-core/src/profiles/project_selection`, which owns the
  preset-kind defaults, load normalization and typed `PresetConfig` comparisons.
  It returns process-owned options, not every key from the old composed result. Do not
  fetch a composed slice config or create a dummy model. The slice blocker still applies
  to slicing, not the editor.
- **Edit a copy.** Keep a session-only Process draft scoped to the selected preset.
  Compare edited and selected values as typed options so re-entering an equivalent value
  clears the change. Keep the existing modified count and Reset all. A selection change
  that would replace a dirty process offers Discard or Cancel. Changes that retain that
  process (including opening a bare STL) keep the draft. Direct 3MF settings retain their
  own overrides. Reuse the sidebar-edit input and slice invalidation for a dirty explicit
  process. A slice in progress must not install a result from a superseded config.
- **Invalidate slices on accepted printer selections.** Orca's
  `Plater::priv::on_select_preset` selects the printer and applies the full config
  (`slic3r/GUI/Plater.cpp:13027–13032`), then marks every plate's slice result invalid
  (`Plater.cpp:13143–13147`). In `web/app/src/state/presets.ts`, clear completed slice
  results for every accepted printer selection, including a return to the embedded
  project printer. Cancel leaves the selection and results intact. Before this change,
  returning to the embedded printer in a 3MF left the previous printer's stale slice
  visible in Preview instead of showing an unsliced plate.
- **Save As.** In the Process tab, open the name dialog with the existing dialog and field
  conventions. Commit the active field before saving. Reject empty names, leading or
  trailing spaces, the native invalid symbols and control characters, reserved names,
  aliases, the modified marker, and names over the native UTF-8/UTF-16 limits. Reject
  occupied process names, including names not visible in the current combo. Orca allows
  some user-preset overwrites; this slice only creates an unused name and does not replace
  imported presets or earlier saves. Cancel changes neither the selection nor the draft.
- **Build an importable process document.** Add only the needed pure operations to
  `crates/ares-core/src/profiles/project_selection` and expose them through the existing
  catalog interface in `crates/ares-wasm/src/profiles/catalog` and `@ares-slicer/wasm`.
  Reuse the loaded process config, typed diff, option encoding, and parent lookup to
  produce a user preset document from the selected preset and edited options. Return
  the document bytes to the browser. Store its `inherits`, `print_settings_id`, process
  metadata, and diff against the parent with the native scalar/vector forms and process
  variant keys. For a save derived from a user preset, retain its existing deviations
  from the parent as well as the new edits. Do not serialize file or plate state, machine
  or filament settings, or the effective slice config. Rust and WASM do no file I/O.
- **Restore through the existing catalog.** `web/app/src/state/persistence.ts` keeps
  saved user documents in their own versioned `localStorage` record, separate from
  app preferences and file imports. On startup, admit the documents as user presets
  through the existing import/catalog path before `presets.ts` restores the selection.
  On a successful save, add the document to that same catalog, select it, persist the
  selected name via `saveSelection`, and clear the draft. The current printer's normal
  compatibility filter determines membership in “User presets”. Slicing with the saved
  profile resolves it by name like an imported process preset, with no residual draft
  required. With no edits, the current slice entrypoints, preset composition, 3MF load
  selection, project overrides, and generated bytes are unchanged.

Deferred: Save As overwrite, detach, cloud sync, native preset files and bundles,
project-embedded save, selective transfer of unsaved options, new option widgets, and
changes to FFF composition, filament mapping, or printer compatibility policy.

## Failure modes

- An absent selection shows the selection prompt. While a valid selection loads, show
  loading rather than the previous preset's values. A lookup error is visible and does
  not leave editable fields from an earlier selection. Ignore stale read results after
  changing selection or catalog contents.
- Validate the name and serialized profile before publishing it. On invalid input,
  a name conflict, or a refused storage write, show the reason and keep the selected
  preset and draft. Do not claim the new profile was saved or switch to it. Do not let
  a save started for one preset change a different selection after an asynchronous step.
- Delete malformed or unknown-version storage records without changing app preferences
  or imports. A well-formed profile with a temporarily unavailable parent is not
  malformed: the catalog excludes it from the combo until that parent is available.
  A stale selected name follows the existing compatible selection behavior on startup.
  If a later import or vendor introduces a name collision, report it without replacing
  either source in storage or publishing an ambiguous catalog entry.

## Behavioral verification

Use Playwright through the public Prepare sidebar, dialogs, model picker and G-code
export. Begin with the LH Stinger system presets and no model. Assert that the Process
field `layer_height` shows the selected preset value and is editable. Change it to a
valid different value, reset it, and verify that a committed but unsaved edit disappears
on reload. Reapply the edit and save it under a new name. Verify its selection and its
presence under “User presets”, then reload and check that the saved name and value
return without a model. Check Cancel and an occupied name leave the draft and selection intact.

Open `tests/parity/cube10.stl` after reload and slice with the saved preset. Inspect the
downloaded G-code config for the edited `layer_height` and the saved `print_settings_id`.
Reselect the parent and confirm the original setting is unchanged. For the unedited
control, export the same STL and the existing selected-system 3MF fixture from
`presetSlice.spec.ts` with the same system selections on both revisions. For each fixture,
compare the complete downloaded bytes without normalization. Retain both files and
their SHA-256 hashes as run artifacts.

Run the new cases before the implementation to demonstrate the missing behavior, then
repeat them after the change. Pair the existing `presets.spec.ts`, `presetImport.spec.ts`,
`presetBundleLoad.spec.ts`, `presetSlice.spec.ts`, `presetSwitchSlice.spec.ts` and
`settings.spec.ts` on the original and changed revisions. Keep their Orca comparisons
intact. Check Rust formatting, native and wasm32 Clippy, the wasm32 build check, and web
formatting, lint and type checking.
