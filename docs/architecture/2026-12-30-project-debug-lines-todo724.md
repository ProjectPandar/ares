# TODO 724: saved-project `--debug 2` diagnostic lines

## Scope and method

Native reference: OrcaSlicer 2.5.5, source `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
Ares base: `origin/coord/batch10c-1230` (`1103fa16e5e5ff127ad5438aa18779f05649ce33`).
Logging level 2 is Boost `warning` (`utils.cpp:168-170`): error, warning and fatal
records are written, info/debug records are not.

Both programs were run in isolated working directories with
`--debug 2 --logfile logs/x.log` and the same CLI environment, with
`DISPLAY`/`WAYLAND_DISPLAY` unset (headless sol). Lines were compared after
replacing the run directory, resource root, `orcaslicer_<pid>` temporary paths,
timestamps, thread identifiers and addresses with stable placeholders.

Fixtures and presets:

- Saved Bambu project: `tests/parity/adaptive-cubic-bodies/x1c-stock.3mf`
- Saved non-Bambu project: `tests/parity/three-mf-geometry-import/prusa-nonempty.3mf`
- Settings preset pair: `tests/parity/arachne/machine.json;tests/parity/arachne/process.json`
- Filament preset: `tests/parity/arachne/filament.json`

Routes, all with `--debug 2 --logfile logs/x.log` and the input filename last:

| Route | Inputs/options |
|---|---|
| (a) saved Bambu, slice | `--slice 0 --outputdir out` on the saved Bambu project |
| (b) saved non-Bambu, slice | `--slice 0 --outputdir out` on the saved non-Bambu project |
| (c) with `--load-settings` | (a)/(b) plus `--load-settings machine.json;process.json` |
| (d) with `--load-filaments` | (a)/(b) plus `--load-filaments filament.json` |
| (e) `--export-3mf` without slicing | `--outputdir out --export-3mf out.3mf` on either saved project |
| (f) `--info` | `--outputdir out --info` on either saved project |

Native and Ares exit codes matched on every route (0 for (a), (c), (e), (f);
205 for (b); 195 for (d) Bambu; 205 for (d) non-Bambu).

## Diagnostic lines

`Ares` is `yes` when Ares wrote the same normalized line on every route listed
in the route column, `no` when it was absent, and the listed exception when it
varied by project or route. This is the state at `1103fa16e` before the TODO 724
repair; the repair makes the listed `no` lines present.

| Line (normalized) | OrcaSlicer 2.5.5 source place | Route(s) | In Ares |
|---|---|---|---|
| `cli mode, Current OrcaSlicer Version 2.5.5` | `OrcaSlicer.cpp:1583` | all (a)-(f) | yes |
| `run:2864, can not find system preset file: <RESOURCES>/profiles/BBL/machine_full/Bambu Lab X1 Carbon 0.4 nozzle.json ` | `OrcaSlicer.cpp:2864` | (a), (d-Bambu), (e-Bambu), (f-Bambu) | yes |
| `run:2888, can not find system preset file: <RESOURCES>/profiles/BBL/process_full/0.20mm Standard @BBL X1C.json ` | `OrcaSlicer.cpp:2888` | (a), (d-Bambu), (e-Bambu), (f-Bambu) | yes |
| `CLI: no preset bundle for curr_bed_type default: boost::filesystem::directory_iterator::construct: No such file or directory [system:2]: "system"` | `OrcaSlicer.cpp:3379` | (c) non-Bambu saved project only (absent with a `--datadir` whose `system` folder is readable) | no |
| `no filament colors found in projects` | `OrcaSlicer.cpp:4081` | (a), (b), (c-Bambu), (d), (f), (e-Bambu) | yes on those; **no** on (c) non-Bambu and (e) non-Bambu |
| `load_nozzle_infos_with_compatibility: building nozzle list from filament map and volume types` | `MultiNozzleUtils.cpp:914` | (a), (d-Bambu), (e-Bambu), (f-Bambu) | yes |
| `4377: disable_wipe_tower_after_mapping: disable prime tower for only one filament!` | `OrcaSlicer.cpp:4377` | (d) Bambu | yes |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_after_wipe not found or empty, skipping` | `PrintConfig.cpp:11909` (`gather_option_values`, called from `DynamicPrintConfig::update_values_to_printer_extruders_for_multiple_filaments`) | (d) Bambu | no |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_length_toolchange not found or empty, skipping` | `PrintConfig.cpp:11909` | (d) Bambu | no |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_lift_above not found or empty, skipping` | `PrintConfig.cpp:11909` | (d) Bambu | no |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_lift_below not found or empty, skipping` | `PrintConfig.cpp:11909` | (d) Bambu | no |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_lift_enforce not found or empty, skipping` | `PrintConfig.cpp:11909` | (d) Bambu | no |
| `update_values_to_printer_extruders_for_multiple_filaments, Line 11909: option filament_retract_restart_extra_toolchange not found or empty, skipping` | `PrintConfig.cpp:11909` | (d) Bambu | no |
| `got error when validate: Relative extruder addressing requires resetting the extruder position at each layer to prevent loss of floating point accuracy. Add "G92 E0" to layer_gcode.` | `OrcaSlicer.cpp:7081` | (b), (d) non-Bambu | yes |
| `got error when validate: Plate 1: Cool Plate does not support filament 1` | `OrcaSlicer.cpp:7081` | (d) Bambu | yes |
| `error_code 65550, description: Failed to detect any supported platform` | `OrcaSlicer.cpp:652` (`glfw_callback`) | (e) both saved projects | no |
| `glfwInit return error, Error code: 65550, Error: Failed to detect any supported platform` | `OrcaSlicer.cpp:7596` | (e) both saved projects | no |
| `OpenGL context unavailable; skip thumbnail generating` | `OrcaSlicer.cpp:7640` | (e) both saved projects | no |

## Findings

The saved-project opening routes already reproduce the startup, resource-miss,
nozzle-fallback, wipe-tower and validation warnings byte-for-byte after path
normalization. The missing lines fall into four places:

1. `--load-settings` on a saved non-Bambu project loses the `CLI: no preset
   bundle for curr_bed_type default` warning (`OrcaSlicer.cpp:3379`; absent when
   a readable `--datadir` `system` folder is supplied) and the
   `no filament colors found in projects` warning (`OrcaSlicer.cpp:4081`).
2. `--load-filaments` on a saved Bambu project loses the six
   `update_values_to_printer_extruders_for_multiple_filaments` option-missing
   warnings (`PrintConfig.cpp:11909`).
3. `--export-3mf` without slicing on a saved non-Bambu project loses
   `no filament colors found in projects` (`OrcaSlicer.cpp:4081`).
4. `--export-3mf` without slicing writes the three headless GLFW/OpenGL errors
   (`OrcaSlicer.cpp:652,7596,7640`) from the thumbnail-rendering path; Ares has
   no OpenGL renderer and the existing parity tests already filter these
   environment lines.

The follow-up repairs findings 1-3 in this branch; finding 4 remains
environment-only and is not ported.
