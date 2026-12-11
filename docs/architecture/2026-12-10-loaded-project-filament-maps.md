# Opening a project sizes its filament maps to the filament count

Citations refer to OrcaSlicer 2.5.0 (`40ecc66f7`).

## Problem

A project can store `filament_nozzle_map` or `filament_volume_map` shorter than its filament
count. For example, `tests/parity/non-tower-retraction/h2d-stock.3mf` has two filaments,
`filament_nozzle_map = ["1"]` and `filament_volume_map = ["0"]`.

When the GUI opens such a project it resizes both maps. Save Project then writes the resized
vectors. The browser's Save Project writes the stored short vectors back.

## Upstream behavior

- **Opening resizes the maps.** After `load_config_model` the plater runs
  `sync_loaded_project_filament_config` (Plater.cpp:9755, 18239). For the `filament_colour`
  count (8907-8909), each map whose size differs is resized:
  - `filament_map`, fill 1 (8911-8915);
  - `filament_nozzle_map`, fill 0 (8917-8920);
  - `filament_volume_map`, fill `nvtStandard` = 0 (8922-8925).

  `opt(key, true)` creates a missing map from its default first: 1, 1 and `nvtStandard`
  (PrintConfig.cpp:3095-3099, 3151-3153, 3118-3120).
- **Saving writes them.** Save Project writes `full_config_secure()` (Plater.cpp:20493;
  PresetBundle.cpp:5470-5472), and `full_fff_config` applies `project_config` (5542).
- **The G-code does not change.** I sliced each fixture as stored and as the sync leaves it, with
  live Native in the Official and Seeded lanes. The output is identical on `h2d-stock`,
  `no-move-z-lift/by-layer-two-tools` and
  `filament-group-flush-mechanisms/h2c_auto_flush_h2c_two_defined_xy`. The only output that
  changes is the saved project.

## Ares boundary

`crates/ares-core/src/profiles/project_selection.rs`, `refresh`, next to the steps of the same
sync it already ports: the multi-colour sync and the Filament Track Switch clear. The config it
returns holds the three maps at the `filament_colour` count. A missing map starts from its
registered default. The colour-type fill (8939-8949) is already in
`project_selection/project_options.rs`.

## Included

- `filament_map`, `filament_nozzle_map` and `filament_volume_map` after a project opens.

## Deferred

- **Stored engine-derived keys that the GUI never loads.** For example, `filament_map_2`
  (PrintConfig.cpp:3100-3109) is in no preset option list and not in `s_project_options`, so
  a GUI save writes its default. On
  `filament-group-flush-mechanisms/h2c_auto_flush_h2c_two_defined_xy` the browser saves the
  stored `["1","1"]` and the GUI saves `["1"]`. See
  `2026-12-10-loaded-project-unlisted-keys.md`.
- **Two H2C fixtures that differ in more than the maps.** On
  `filament-group-flush-mechanisms/h2c_manual_multi_nozzle` and
  `h2c-nozzle-carryover/nonzero-load-unload`, the Native re-exports of a browser save and of
  the GUI-route reference differ in 11 members:
  - the model;
  - the Draco objects;
  - the thumbnails;
  - `model_settings.config`;
  - in `project_settings.config`, the print-sequence keys.
- **Missing maps and a short `filament_map`.** No GUI-openable fixture with two or more
  filaments has either.

## Failure modes and how each is ruled out

1. **A stored entry is lost or reordered.** `h2d-stock` keeps its stored first entries
   (`filament_map = ["1","2"]`, nozzle `1`, volume `0`). The comparison covers the whole
   member.
2. **A wrong fill value.** The nozzle and volume fills are visible in the saved member, which
   is compared with the GUI-route save.
3. **Other saved keys move.** The whole `project_settings.config` member and every other
   archive member are compared in both lanes.
4. **The GUI basis changes.** The test reads the GUI probe's `full_fff_config` and requires
   its resized maps before using it as the reference.

## Test

In `web/e2e/saveProject.spec.ts`, using that file's harness:

1. The browser opens `h2d-stock` with the Bambu Lab printers installed and saves the project.
2. The reference is the same archive with `project_settings.config` replaced by the GUI probe's
   `full_fff_config`, which is what GUI Save writes.
3. Both are re-exported with the Native CLI in the Official and Seeded lanes, and every
   member, `project_settings.config` included, must be equal.
