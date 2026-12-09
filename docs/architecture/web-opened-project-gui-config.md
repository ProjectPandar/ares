# Web opened project: the GUI's refreshed printer values

## Problem

The web plater slices an opened 3MF with the config OrcaSlicer's plater builds, `PresetBundle::full_fff_config`
(`docs/architecture/2026-11-14-web-project-preset-always.md`). One printer value still follows the command line
instead: for a project whose `different_settings_to_system` entries are all empty, the browser prints the
project's `thumbnails` in its load-time rewritten form, while the plater holds the machine system preset's text.

| H2C 0.4 mm project `tests/parity/h2c-startup-hotend.3mf`, BBL installed | `thumbnails` |
|---|---|
| the archive's `Metadata/project_settings.config` | `48x48/PNG,300x300/PNG` |
| the plater's `full_fff_config` after the open (preset-select probe) | `48x48/PNG,300x300/PNG` |
| the plater's `full_fff_config` after a process edit of `initial_layer_speed` | `48x48/PNG,300x300/PNG` |
| the browser's slice, opened, with or without that edit | `48x48/PNG, 300x300/PNG` |

`web/e2e/importedProjectRefresh.spec.ts` records the same plater answer for the X1C fixture that records nothing
(its `platerConfig`, `48x48/PNG,300x300/PNG`) and expects the browser to print the rewritten form.

An edited opened project shows it most: the plater saves the edit as a recorded change, so every Native route
that slices the saved project prints the system text, and the browser does not.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `PrintConfigDef::handle_legacy_composite` (`src/libslic3r/PrintConfig.cpp:10046-10073`) rewrites `thumbnails`
  into the `", "`-joined form when a config is loaded as a whole, so the opened project's machine slot holds
  `48x48/PNG, 300x300/PNG`.
- `Plater.cpp:9622` opens the project through `PresetBundle::load_config_model` (`PresetBundle.hpp:590-591`);
  `load_config_file_config` (`PresetBundle.cpp:6158-6365`) loads the machine slot with
  `load_external_preset(…, LoadAndSelect::Always, …)` (`:6299-6300`).
- `Preset::load_external_config` (`src/libslic3r/Preset.cpp:1090-1118`) then replaces every key the slot's list
  does not hold with the base system preset's value (`update_non_diff_values_to_base_config`,
  `PrintConfig.cpp:12139-12265`, assigning at `:12186-12194`). The list is never empty
  (`PresetBundle::project_different_keys`, `PresetBundle.cpp:5520-5532`), so this runs for a project that records
  nothing too. `thumbnails` is a `coString`: the rewritten text differs from the system text, so the system text
  replaces it. Conversion first, refresh second: the system text survives.
- The command line (`src/OrcaSlicer.cpp:2778-2779`) writes the refreshed value back only when some saved entry is
  non-empty (`:3188-3192`). That is why a command-line slice of a project that records nothing prints the rewritten
  text, and why it is no witness of the plater for that shape.

## Destination

- **Core**, `crates/ares-core/src/profiles/project_selection.rs`, `refresh`: the port of the plater's load. It
  reports whether the machine slot took `thumbnails` from its base system preset: a base was found
  (`collection.rs`, `materialize`, the `Preset.cpp:1108` guard) and the slot's list does not hold the key.
- Both plater paths pass that signal to `Project::apply_project_preset_selection`
  (`crates/ares-core/src/project/domain/preset_refresh.rs`), which already keeps a retained system text out of the
  second composite conversion (`apply_project_config`, `deserialize_config_values`):
  - the open, `select_imported_project_presets` (`crates/ares-core/src/profiles/project_refresh.rs`), which passes
    `false` today;
  - the slice's `ProjectPresetPolicy::Always` arm of `apply_to_project` (same file), which passes the command-line
    refresh's signal today.
- The command-line paths (`ProjectPresetPolicy::Cli`, `direct_refresh`, `preset::refresh`) do not change.
- No wasm, worker or app change.

## Included

- An opened project whose machine has a system base slices with the base's `thumbnails` text unless the machine
  entry lists `thumbnails`, whatever the other entries record and whatever the session edits.

## Deferred

- Projects opened without their vendor installed: the machine is a project-local preset with no base, the plater
  keeps the rewritten text, and the browser already does.
- `docs/architecture/web-imported-project-preset-refresh.md` keeps its history; its case 4 expectation (the command
  line's text for a project that records nothing) is replaced by this document.

## Verification

**The reference's config block comes from the GUI capture.** Every whole-G-code comparison of an opened project
against a command-line slice takes that slice through one generic step (`guiConfigLines`, `web/e2e/platerOracle.ts`).
A key qualifies when the plater's capture (a preset-select probe `full_fff_config`) and the command line's reload of
that capture differ. The reload is the same oracle build run with `--export-settings` (`OrcaSlicer.cpp:6326-6334`,
`m_print_config` after load and refresh). When the sliced project holds more than the capture (the session's edits
`platerExport` writes), the reload runs on a copy holding the capture alone, so a value the command line derives from
those edits stays compared. For each qualifying key the step yields the line the command line prints for the sliced
project and the plater's line. The reference must print the former, asserted before the replacement, so a value the
slice itself changes is never overwritten. This substitutes Native evidence for a value the command line cannot show;
it does not exempt any line from the comparison.

- Plater-export references (`withGuiConfig`): `importedProjectRefresh`, `slotColourPicker`, `physicalFilamentSlots`,
  `flushingVolumesDialog` and `dualExtruder`. The capture is the probe's session and the plater's line prints the
  export's value.
- Saved-project references (`savedGuiConfigLines`, applied by the parity runner's `with_gui_config` from
  `ARES_GUI_CONFIG_LINES`): `sessionPresetRefresh`, `plateFilamentGrouping` and `sidebarFilamentGrouping`. The
  capture is the probe opening the project the browser saved, with the Bambu Lab models installed, and the plater's
  line prints the capture's value, never the browser's own.

Measured on the H2C exports (official build): the edited export reloads equal to the capture except the
bookkeeping keys `version` and the `*_group` keys (`withoutCliGroups` already handles those); the unedited export
reloads with `thumbnails` = `48x48/PNG, 300x300/PNG` against the capture's `48x48/PNG,300x300/PNG`.

Fails first on the `thumbnails` line alone:

- `importedProjectRefresh` "a project that records no change at all", both lanes: the browser and the reference
  print the plater's `48x48/PNG,300x300/PNG`. Cases 1 to 3 are unchanged and stay green.
- `dualExtruder` (official lane).
- `sessionPresetRefresh` "a project that records no change takes its printer's system thumbnails text", which
  replaces the command line's spelling it expected before, and the two grouping specs' Native comparisons.

The other references stay green before and after. The process extruder switch's H2C G-code test
(`web/e2e/processExtruderSwitch.spec.ts`) builds on this slice and compares the whole G-code, `thumbnails`
included.

## Failure modes

1. **A value the slice reduces is replaced by the capture's.** The step asserts the line equals the reloaded value
   before replacing it; per-extruder reduced vectors print differently and fail the assertion.
2. **The command line's own refresh hides the case.** The unedited records-nothing case is the witness, because only
   there do the two routes differ.
3. **A protected `thumbnails` loses the user's value.** Case 3 of `importedProjectRefresh` lists `thumbnails` in the
   machine entry; the browser keeps the project's value.
4. **A project without its vendor changes.** No base is found, the signal stays false, and the specs that open such
   projects run unchanged.
