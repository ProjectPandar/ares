# Opening a project drops stored keys that no preset or the project config loads

Citations refer to OrcaSlicer 2.5.0 (`40ecc66f7`).

## Problem

A project's `Metadata/project_settings.config` can store keys that the GUI does not read back
when the project is opened. Two examples:

- `filament-group-flush-mechanisms/h2c_auto_flush_h2c_two_defined_xy.3mf` stores
  `filament_map_2 = ["1","1"]`. This key is engine-derived: "never a user input and never part
  of the exported full config" (PrintConfig.cpp:3100-3109). It is rebuilt at apply time
  (PrintApply.cpp:1505-1511).
- `filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf` stores non-default
  `first_layer_print_sequence`, `other_layers_print_sequence` and
  `other_layers_print_sequence_nums`.

After opening such a project, the GUI's Save Project writes these keys' defaults. The browser's
Save Project writes the stored values back.

## Upstream behavior

- **The load keeps only listed keys.** `PresetBundle::load_config_file_config` reads the
  opened config into two places, and neither keeps a key outside its list:
  - **The three preset collections.** Each external preset is the collection's default preset
    with only that preset's keys applied (`Preset::load_external_config`, Preset.cpp:1090-1105).
    The collections are built from `Preset::print_options()`, `filament_options()` and
    `printer_options()` (PresetBundle.cpp:485-489). `printer_options()` adds
    `s_Preset_machine_limits_options` and the extruder option keys (Preset.cpp:1746-1754;
    PrintConfig.cpp:8992-9028).
  - **`project_config`**, which takes only `s_project_options` (PresetBundle.cpp:125-169, 6436).
- **Save writes defaults for the other keys.** Save Project writes `full_config_secure()`
  (Plater.cpp:20493; PresetBundle.cpp:5470-5472). `full_fff_config` starts from
  `FullPrintConfig::defaults()` and applies only:
  - the presets and the project config (5535-5542);
  - the keys it writes itself (5776-5845).
- **One unlisted key is kept by another route.** `extruder_ams_count` is read from the project
  (6273-6276) and written back by `full_fff_config` (5842).
- **The G-code does not change.** I sliced each fixture as stored and with these keys set to the
  GUI's values, with live Native in the Official and Seeded lanes. The G-code is identical on
  `h2c_auto_flush_h2c_two_defined_xy`, `h2c_manual_multi_nozzle` and
  `bbl-type1-tower/h2c-0.8-right-tpu`. The only output that changes is the saved project.

## Ares boundary

`crates/ares-core/src/profiles/project_selection.rs`, `refresh`. The config it returns starts
from the stored config. Before the selected presets are applied, every stored key with a
registered definition that is in neither list below takes its registered default:
- the Ares preset key lists (`project_refresh/keys.rs`, `names` for Process, Machine and
  Filament);
- `PROJECT_OPTIONS` (`project_selection/groups.rs`).

`extruder_ams_count` keeps its stored value. Keys that `full_fff_config` writes itself are
still written afterwards, so they are unaffected.

The rule depends on the Ares lists matching upstream. I parsed both sides as sets, from the
pinned source in the same way as the held-key test in `firstRunProjectOpen.spec.ts`:
- the union of the Ares `names(Process | Machine | Filament)` lists and `PROJECT_OPTIONS`;
- the union of upstream `s_Preset_print_options` (Preset.cpp:1183), `s_Preset_filament_options`
  (1524), `s_Preset_printer_options` (1604), `s_Preset_machine_limits_options` (1589),
  `m_extruder_option_keys` (PrintConfig.cpp:8995) and `s_project_options`
  (PresetBundle.cpp:125).

Both unions have the same 775 keys: none is missing from Ares and none is extra. No list needs
fixing.

## Included

- Stored keys with a registered definition that no preset list or `s_project_options` holds,
  after a project opens.

## Deferred

- **Stored keys with no registered definition.** Upstream drops them at load. Every fixture's
  browser save already matches the GUI for them.
- **The other 11-member H2C differences.** On `h2c_manual_multi_nozzle` and
  `h2c-nozzle-carryover/nonzero-load-unload`, the Native re-exports of a browser save and of the
  GUI-route reference differ in:
  - `3D/3dmodel.model`;
  - the Draco objects `3D/Objects/ksr_fdmtest_v4.drc_2.model` and `.drc_3.model`;
  - `Metadata/model_settings.config`;
  - the `pick_1`, `plate_1`, `plate_1_small`, `plate_no_light_1` and `top_1` thumbnails;
  - `_rels/.rels`.

  This slice ports the print-sequence keys in `project_settings.config`. These fixtures stay out
  of the whole-archive test until the rest has its own premise.

## Failure modes and how each is ruled out

1. **A listed key is reset.** The Ares and upstream unions are equal as sets (see above). The
   whole-member comparison would show any listed key that moved.
2. **A key `full_fff_config` writes itself is lost.** The identity, id, self-index and group keys
   are written after the reset. `extruder_ams_count` is excluded. The whole member is compared.
3. **A wrong default.** The reset value is the registered default. The test compares it with
   the GUI-route save, which writes `FullPrintConfig::defaults()`.
4. **The GUI basis changes.** The test checks the stored `filament_map_2 = ["1","1"]` and the
   GUI probe's `["1"]` before using the probe's config as the reference.

## Test

In `web/e2e/saveProject.spec.ts`, using the same harness as the filament-map test:

1. The browser opens `h2c_auto_flush_h2c_two_defined_xy` with the Bambu Lab printers installed
   and saves the project.
2. The reference is the same archive with `project_settings.config` replaced by the GUI probe's
   `full_fff_config`.
3. Both are re-exported with the Native CLI in the Official and Seeded lanes, and every member
   must be equal.
