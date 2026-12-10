# Web opened project slices with the selection made at open

## Problem

Open a two-filament X1C project with filament variants in the web, with the Bambu Lab printers installed. The project opens, but the slice fails:

> Slicing failed: invalid configuration file: filament variant and self-index counts differ

OrcaSlicer opens and slices the same file.

The fixture is `tests/parity/bbl-type1-tower/two-categories.3mf`:

- Filaments: Bambu PLA Basic and Bambu Support For PLA/PETG.
- `extruder_variant_list` is present.
- `filament_extruder_variant` has three entries: Standard, Standard, High Flow.
- `filament_self_index` is `[1, 2, 1]`.

Three variant entries for two filaments make it a process-multi-extruder project. 160 of the 1957 tracked 3MF projects have this shape (X2D, X1C, Ender-3, H2C and others). A two-nozzle H2C project of the same shape already slices like OrcaSlicer.

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- **The plater selects presets once, when the project opens.** `Plater::priv::load_files` calls `PresetBundle::load_config_model`. [Plater.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Plater.cpp#L9622)
  - `load_config_file_config` splits the project config per preset slot and selects with `LoadAndSelect::Always`. [PresetBundle.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/PresetBundle.cpp#L6158-L6430)
  - Its variant check passes on this file: three variant entries equal three self-index entries, and three is at least two filaments. [PresetBundle.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/PresetBundle.cpp#L6247-L6256)
- **A slice selects nothing.** The background process gets the bundle's current selection, `preset_bundle->full_config(false, …)`. This happens both in `update_background_process` and in `apply_background_progress`. [Plater.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Plater.cpp#L11438-L11442) · [Plater.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Plater.cpp#L22672-L22675)
- **The command line's `load_project_preset` is not part of the plater.** The command line runs it from `main` before slicing. [OrcaSlicer.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/OrcaSlicer.cpp#L3164-L3199)

## Trace

A read-only trace on the base, through the core session API with the Bambu Lab, Custom and OrcaFilamentLibrary bundles as the catalog:

- **Open.** The browser opens a 3MF through `PlaterSession::from_import_with_presets` (`crates/ares-core/src/plater/session/import.rs:8-25`).
  - It runs the plater selection once: `select_imported_project_presets`, `profiles/project_refresh.rs:27-46`.
  - It keeps the *unselected* model as the session's slice input (`SessionInput::Model`).
  - The open succeeds.
- **Slice.** The web slices an opened project with the selection `{"from_project": true, "load_and_select": "always"}` (`web/app/src/state/actions.ts`, `FROM_PROJECT`).
  - `with_edited_profile_source` (`profiles/entry.rs:298-330`) turns that selection into an `Always` refresh of the unselected input.
  - In `profiles/project_refresh.rs:272-302`, that refresh first runs the command line's `load_project_preset` refresh, `preset::refresh` with `RefreshScope::Project`. Then it runs the plater selection again on the refreshed config.
  - The command-line refresh rewrites the filament vectors from the system filament presets: the selection then reads five `filament_extruder_variant` entries and `filament_self_index` `[1, 1, 2, 2]`.
  - The port of the variant check (`profiles/project_selection/external.rs:47-54`) therefore rejects the config.
- **Cross-check.** Calling `PlaterSession::load_with_profiles` with the same selection fails the same way at open, because it takes the same `Always` arm.

So the web reselects at slice time, through a refresh the plater does not have. OrcaSlicer slices with the selection it made at open.

## Ares boundary

- **Core session.**
  - `PlaterSession::from_import_with_presets` keeps the result of the selection it makes at open: the selected config, the `PresetSelection` and the retained-thumbnails flag that `Project::apply_project_preset_selection` takes.
  - The session's input, `ProjectInput::ImportedThreeMf` (`crates/ares-core/src/project_slice/source.rs`), carries that stored selection.
  - Under the `Always` project selection, the input applies the stored selection to the unselected model, with the request's overrides and the plater edits. It does not select again.
  - This is `full_config` at `Plater.cpp:11438-11442`, as opposed to `load_config_model` at slice time.
- **Scope.** Every session route that reads the project's presets through the session input takes the stored selection:
  - the plate slice;
  - Save project;
  - adaptive layer height;
  - the sidebar's profile settings.

  They send the same `FROM_PROJECT` selection today, so they take the same `Always` arm that reselects. Upstream reads the bundle's current selection for each of them, as the slice does.
- **Unchanged.**
  - The `Always` arm in `profiles/project_refresh.rs` keeps serving the routes that select at slice time: `PlaterSession::load_with_profiles`, the command-line paths and the stateless profile slice.
  - The explicit-selection route (a preset picked in the sidebar) is unchanged.
  - Projects that already save like OrcaSlicer save the same bytes.
- **Web, WASM and TS.** No change. The web keeps sending `FROM_PROJECT`, and no config logic moves into TS.

## Included

- An opened project slices with the presets selected when it opened. This covers process-multi-extruder projects of a single-nozzle printer.
- Projects that already slice like OrcaSlicer keep their bytes. The command-line refresh and the plater selection agree on them (`web-imported-project-preset-refresh.md`), and their specs stay unchanged as regressions:
  - `projectPresetSelection.spec.ts`
  - `importedProjectRefresh.spec.ts`
  - `physicalFilamentSlots.spec.ts`
  - `dualExtruder.spec.ts`

## Deferred

- **The first-run route.** With only Custom installed, the opened project selects project-local presets. On this fixture the browser slices, but the G-code differs from both OrcaSlicer lanes by 13050 lines:
  - per-filament variant values, such as `activate_chamber_temp_control` `0` against `0,0`;
  - printer keys, such as `extruder_clearance_dist_to_rod` and `fan_direction`;
  - the time estimate.

  The two OrcaSlicer lanes agree with each other. This is a separate premise.
- `PlaterSession::load_with_profiles` and the other routes that select at slice time.
- The thumbnails text of `web-imported-project-preset-refresh.md`, which the stored selection carries as it is.

## Proof

`web/e2e/openedProjectFilamentVariants.spec.ts`:

- installs the Bambu Lab printers through the wizard;
- opens the fixture;
- slices plate 1;
- compares the whole G-code with both OrcaSlicer lanes.

The OrcaSlicer reference is the preset-select probe's `load_config_model` of the same file, the plater export of that selection, and the plate sliced from it. This is the route `physicalFilamentSlots.spec.ts` uses.

1. **The unedited file** slices like OrcaSlicer.
2. **Slot 2 `nozzle_temperature` lowered by 5, with the key not listed in `different_settings_to_system[2]`:** OrcaSlicer selects the system filament and refreshes the value; the browser matches.
3. **The same edit with the key listed:** OrcaSlicer keeps it in a project-local filament preset; the browser matches.
4. **Control:** `tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf`, the two-nozzle shape that already matches, stays equal.

The spec fails first on the base: cases 1-3 fail at the slice with the error above.
