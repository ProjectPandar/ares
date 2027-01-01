# Project open preset warning (2.5.5)

Source: `OrcaSlicer/src/slic3r/GUI/Plater.cpp:9462-9625` (`Plater::load_files`),
`OrcaSlicer/src/libslic3r/PresetBundle.cpp:3356-3420` (`PresetBundle::validate_presets`),
`OrcaSlicer/src/libslic3r/Preset.cpp:2999-3040` (`PresetCollection::validate_preset`),
`OrcaSlicer/src/slic3r/GUI/MsgDialog.cpp:111-143, 512-526` (`MessageDialog`, `show_dsa_button`),
`OrcaSlicer/src/slic3r/GUI/Preferences.cpp:1768` and `OrcaSlicer/src/slic3r/GUI/OrcaSlicer.cpp:1591, 1650-1652, 3731`.

The original asks one of two questions before `load_config_model` replaces the open project's
configuration. The web page must ask before it applies the opened session; the core returns the
kind and the sorted names from the file's embedded settings and the installed catalog.

## When the question is asked

`Plater::load_files` (`Plater.cpp:9590-9622`) runs the check only when all of these hold:

- the loaded archive has project configuration (`load_config && !config_loaded.empty()`,
  `Plater.cpp:9470`);
- it is not a published project (`!published_config.published`, `Plater.cpp:9591`); published
  projects skip both dialogs;
- the app config value `no_warn_when_modified_gcodes` is not `"true"` (`Plater.cpp:9590-9591`);
- for projects older than 2.0.0 the old-version key migration has already run (`Plater.cpp:9525-9588`).

Then `PresetBundle::validate_presets` is called with the project config after
`FullPrintConfig::defaults()` plus the loaded values (`Plater.cpp:9480-9482`).

### Customized Preset dialog (`VALIDATE_PRESETS_PRINTER_NOT_FOUND` / `VALIDATE_PRESETS_FILAMENTS_NOT_FOUND`)

This dialog is the "not installed" / "not inherited from a trusted preset" case
(`PresetBundle.cpp:3356-3406`, `Preset.cpp:2999-3040`):

- `printer_settings_id` is checked first against the installed collection.
- `filament_settings_id[0..filament_count)` is then checked, where `filament_count` is the
  number of values in `filament_diameter` (`filament_settings_id` is padded with empty strings to
  that count). Empty filament names are skipped (`PresetBundle.cpp:3386-3388`).
- A name is trusted only when the installed collection contains it as a system, default or
  bundled preset (`is_system || is_default || is_from_bundle()`, `Preset.cpp:3002-3006`),
  either by exact name or by the system `renamed_from` map. If the exact name is not trusted,
  `inherits_group` at the same slot (printer at `filament_count + 1`, filament `i` at `i + 1`) is
  tried as an alternate trusted name (`Preset.cpp:3008-3030`). A user preset in the project
  whose `inherits` names an installed system preset is therefore trusted; a project-only name
  with no `inherits` is not.
- Any printer/filament failure returns before the modified-G-code check (`PresetBundle.cpp:3400-3405`).
  Process presets are never checked.

List names: the printer name is inserted first when it fails, then each failing filament name in
slot order; the result is a `std::set<std::string>`, so duplicate names appear once and the dialog
prints them in byte-lexicographic order (`PresetBundle.cpp:3376-3397`, `Plater.cpp:9610-9614`).

Exact title: `Customized Preset`.

Exact text (`Plater.cpp:9616`):

```
The 3MF has the following customized filament or printer presets:
-<name 1>
-<name 2>

Please confirm that the G-code within these presets is safe to prevent any damage to the machine!
```

The message starts and ends with a newline around the `-name` lines (`Plater.cpp:9610-9614`).

### Modified G-code dialog (`VALIDATE_PRESETS_MODIFIED_GCODES`)

This dialog is only reached when every printer and filament preset in the file was trusted above
(`PresetBundle.cpp:3400-3419`):

- Only `different_settings_to_system[index]` for `index = 1 .. filament_count - 1` is read
  (`PresetBundle.cpp:3408-3419`). Index `0` (process), index `filament_count` (last filament) and
  index `filament_count + 1` (printer) are outside that loop in 2.5.5 and never produce this
  dialog. A single-filament project has no checked index.
- Each column is C-style unescaped (`unescape_strings_cstyle`) and every key that is in the
  12-key `gcodes_key_set` is inserted into the result set (`PresetBundle.cpp:3354-3356, 3412-3418`):
  `filament_end_gcode`, `filament_start_gcode`, `change_filament_gcode`, `layer_change_gcode`,
  `machine_end_gcode`, `machine_pause_gcode`, `machine_start_gcode`, `template_custom_gcode`,
  `printing_by_object_gcode`, `before_layer_change_gcode`, `time_lapse_gcode`,
  `wrapping_detection_gcode`.
- The comparison is the project's dirty-key bookkeeping, not a byte comparison of the G-code
  values against the parent. The core reuses `profiles/project_refresh/preset/code_keys.rs`
  (`is_gcode_key` / `GCODES_KEY_SET`) and the unescape helper.
- The list names are the key names, not preset names, deduplicated and byte-lexicographically
  sorted by the `std::set` (`Plater.cpp:9600-9603`).

Exact title: `Modified G-code`.

Exact text (`Plater.cpp:9603`):

```
The 3MF has the following modified G-code in filament or printer presets:
-<key 1>
-<key 2>

Please confirm that all modified G-code is safe to prevent any damage to the machine!
```

## Buttons, closing and "Don't show again"

Both dialogs are `MessageDialog(parent, message, caption)` with default `wxOK`
(`MsgDialog.cpp:512-526`, `MsgDialog.cpp:237-246`): the only action button is `OK` (focused).
`dlg.show_dsa_button()` (`MsgDialog.cpp:111-143`) adds an unchecked checkbox labelled
`Don't show again` before the button row. There is no Cancel path: `ShowModal()`'s return value
is ignored, so `OK` and closing the window both dismiss the dialog and `load_files` continues to
load the project (`Plater.cpp:9605-9606, 9618-9619`). After `ShowModal`, if the checkbox is
checked, the app config key `no_warn_when_modified_gcodes` is written as the string `"true"`
(`Plater.cpp:9606-9607, 9619-9620`), regardless of how the dialog was dismissed. It suppresses
both dialogs on later project opens, not just the kind that was shown.

## Preferences row

`Preferences.cpp:1768` creates a checkbox in the Preferences "Other" section, immediately after
`Add STL/STEP files to recent files list` and before `Show options when importing STEP file`:

- label: `Don't warn when loading 3MF with modified G-code`;
- backing app-config key: `no_warn_when_modified_gcodes` (default unset/false; checked when the
  config value is `"true"`);
- changing it writes the same key used by the dialog's "Don't show again" checkbox.

Ares stores the same preference in `PreferencesConfig` in the single `ares.config` browser
record (`state/preferences.ts`, `state/persistence.ts`) under the same boolean meaning; the
existing row in `docs/architecture/web-preferences.md` is updated when the control exists.

## Routes

In the original, the dialog belongs to `Plater::load_files` (`Plater.cpp:9590-9622`), the GUI
file-loading path. Therefore:

- File > Open, drag and drop, the Recent Projects list, and a project loaded through File >
  Import / Add Models all go through `load_files` and ask (when the project has config and is
  not published and the preference is off).
- Loading a 3MF as geometry only (`load_model && !load_config` / geometry-only strategy), or a
  3MF without project config (`config_loaded.empty()`), does not ask.
- The command-line slicer (`OrcaSlicer.cpp` CLI) does not call `Plater::load_files` and never
  shows this dialog; CLI `skip_modified_gcodes` is a separate config option (`OrcaSlicer.cpp:1591,
  1650-1652, 3731`).

Ares routes all open/drop/recent/Import project paths through `importFile(file,
OPEN_AS_PROJECT)` in `web/app/src/state/actions.ts`; that is the single place the web dialog is
raised after the core returns a non-success warning. Geometry-only imports and CLI paths do not
ask.

## Window evidence

- `w45-770-x1cmod` (X1C project, only BBL X1C installed in the probe template, printer
  `different_settings_to_system` column has `machine_start_gcode` changed): log
  `validate_presets: validate presets success!` and no dialog (printer column is outside the
  `index = 1 .. filament_count - 1` loop).
- `w45-770-x1cf2` (two-filament X1C project, `different_settings_to_system[1]` has
  `filament_start_gcode`): log `validate_presets:preset index 1, different key
  filament_start_gcode`, `found different gcodes count 1` — the Modified G-code dialog.
- `w45-770-fil` and `w45-770-mod` (Creality Ender-3 project, only BBL X1C installed): log
  `validate_preset ... no inherit, set to not found`, `found self defined presets` — the
  Customized Preset dialog (the identical clean/modified before-open screenshots were both that
  dialog; the probe template installs BBL X1C, not Creality).
- `coord-bed2-x1c-ender` (X1C project, Creality only installed): `found self defined presets,
  count 3` (X1C printer + Bambu PLA Basic + Bambu PLA Matte, sorted by name in the dialog).
- `coord-bed2-u1-ender` (U1 project, Creality only installed): `found self defined presets,
  count 2` (Snapmaker U1 + Generic PETG @U1 0.4 nozzle).

## Core API and page boundary

The core decision is a pure function over the project's raw embedded settings and the installed
`PresetCatalogHandle` (`profiles/project_refresh/` helpers), returning no warning, the
customized list or the modified-key list. It runs before the opened project's preset selection
changes anything and without mutating the open session. The page reads the returned warning
before applying the imported session, shows the modal dialog with `OK` and `Don't show again`,
stores the preference if checked, and then continues the same load. Existing web specs that open
projects with presets not present in the test catalog must either expect this dialog and dismiss
it or run with the preference set; the affected fixtures are listed in the 770 test notes.
