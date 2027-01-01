# Input shaping frequency and damping calibration (slice 6)

Target OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). This
slice ports both input-shaping tests of the Calibration menu: **Input Shaping
Frequency** (`CalibMode::Calib_Input_shaping_freq`) and **Input shaping Damp
test** (`CalibMode::Calib_Input_shaping_damp`). They share the Test model,
Input shaper type, firmware-note and preparation rows, so they are one slice.

## Upstream source map

| Area | Upstream source | Notes |
|---|---|---|
| Menu | `MainFrame.cpp:3728-3734` (topbar), `:3834-3840` (menubar) | Label `Input Shaping Frequency` under `Input Shaping`; handler `run_calibration(CalibKind::InputShapingFreq)` creates a fresh `Input_Shaping_Freq_Test_Dlg` and destroys it after `ShowModal` (`:4756-4761`). |
| Dialogs | `calib_dlg.cpp:1158-1316` (`Input_Shaping_Freq_Test_Dlg`), `:1318-1373` (`on_start`); `:1383-1522` (`Input_Shaping_Damp_Test_Dlg`), `:1524-1574` (`on_start`) | Titles, shared model/type/firmware rows, frequency/damping fields, validation and `Calib_Params` handoff. |
| Shaper labels | `calib_dlg.cpp:85-127` (`get_shaper_type_values`, `make_shaper_type_labels`), `PrintConfig.hpp:565-579` (`InputShaperType`) | Labels are the printer flavor's allowed types with `Disable` skipped; fallback `Default`. |
| Preparation | `Plater.cpp:17970-18037` (`calib_input_shaping_freq`), `:18038-18103` (`calib_input_shaping_damp`), `:1410-1422` (`has_junction_deviation`), `:401-420` (`zero_pressure_advance_where_disabled`), `:16798-16804` (`belt_calib_flip_ringing_tower`), `:16806-16900` (`_calib_apply_belt_mode`) | Model selection, belt flip, printer/process/filament writes, belt mode and `Calib_Params`; damping omits only the frequency test's `layer_height = 0.2`. |
| G-code per layer | `GCode.cpp:6868-6879` (`Calib_Input_shaping_freq`), `:6881-6890` (`Calib_Input_shaping_damp`), `:10371-10402` (`interpolate_value_across_layers`), `GCodeWriter.cpp:643-712` (`set_input_shaping`) | Damping/type and frequency lines, X/Y frequency or damping interpolation, Klipper/RRF/Marlin emission and errors. |
| Resources | `OrcaSlicer/resources/calib/input_shaping/ringing_tower.drc` (21,679 B), `.../fast_tower_test.drc` (8,385 B) | Already inside the sparse checkout's `resources/calib` path. |

## Dialog: exact texts, defaults, limits and errors

| Element | Original behavior | Source |
|---|---|---|
| Title / footer | `Input shaping Frequency test`; OK; Wiki Guide URL `https://www.orcaslicer.com/wiki/input_shaping_calib`. | `calib_dlg.cpp:1159-1160,1289-1298` |
| Test model | Group `Test model`: radios `Ringing Tower` (default, selection 0) and `Fast Tower` (1); `params.test_model = selection == 0 ? 0 : 1`. | `:1175-1180,1368-1369` |
| Input shaper type | Group `Input shaper type`: radios from `get_shaper_type_values()` (flavor's `input_shaper_types_for_flavor`, `Disable` skipped, first selected; fallback `Default` when empty). | `:1182-1188,85-127,1356-1364` |
| Firmware note | Default `Please ensure the selected type is compatible with your firmware version.`; Marlin 2/legacy `Marlin version => 2.1.2\nFixed-Time motion not yet implemented.`; Klipper `Klipper version => 0.9.0`; RRF `RepRapFirmware version => 3.4.0\nCheck your firmware documentation for supported shaper types.` | `:1191-1211` |
| Frequency fields | Group `Frequency settings`: `X Start / End: ` with two fields default `15` / `110`, unit `Hz`; `Y Start / End: ` with two fields default `15` / `110`, unit `Hz`; `wxTextValidator(wxFILTER_NUMERIC)` + `ToDouble`. RRF: X label becomes `Frequency (Start / End): `, Y row hidden and Y values copied from X; tooltips on both X fields `RepRapFirmware uses the same frequency range for both axes.` | `:1214-1265,1327-1337` |
| Damping field | `Damp: ` default `0.150` (`%.3f`), no unit; note `Recommended: Set Damp to 0.\nThis will use the printer's default or saved value.` | `:1267-1282` |
| Validation | Frequency/parse rejection when any parse fails, `freqStartX < 0 || freqEndX > 500`, `freqStartY < 0 || freqEndY > 500` (non-RRF), `freqStartX >= freqEndX` or `freqStartY >= freqEndY` (non-RRF); text `Please input valid values:\n(0 < FreqStart < FreqEnd < 500)` (the check accepts `start == 0` and `end == 500` while the text says `0 < ... < 500`). Damping rejection when `params.start < 0 || params.start >= 1`; text `Please input a valid damping factor (0 < Damping/zeta factor <= 1)` (the check accepts `0` and rejects `1` while the text says `0 < ... <= 1`). | `:1318-1354` |
| Handoff | `params.mode = CalibMode::Calib_Input_shaping_freq`; `calib_input_shaping_freq(params)`; `EndModal(wxID_OK)`. | `:1366-1372` |
| Damping dialog (`Input_Shaping_Damp_Test_Dlg`, `calib_dlg.cpp:1383-1574`) | Title `Input shaping Damp test`; same Test model and Input shaper type rows (first selected); default firmware note `Check firmware compatibility.`, otherwise the same Marlin/Klipper/RRF strings; `Frequency settings` group: `Frequency X / Y: ` (RRF `Frequency: `, hides Y and copies X; tooltip `RepRapFirmware uses the same frequency for both axes.`), fields default `30` / `30`, unit `Hz`; `Damp (Start / End): ` fields default `0.000` / `0.400`, no unit; note `Note: Use previously calculated frequencies.`; OK/Wiki URL same. Validation: all parse; reject `freqX < 0 || freqX > 500` or non-RRF `freqY < 0 || freqY > 500`, text `Please input valid values:\n(0 < Freq < 500)`; reject `start < 0 || end > 1 || start >= end`, text `Please input a valid damping factor (0 <= DampingStart < DampingEnd <= 1)`; sets `mode = Calib_Input_shaping_damp`, `test_model`, `shaper_type`, calls `calib_input_shaping_damp`. | `:1383-1574` |

## Preparation step by step

`calib_input_shaping_freq` (`Plater.cpp:17970-18037`):

1. `new_project(false, false, "Input shaping Frequency test")`, select Prepare,
   return unless mode is `Calib_Input_shaping_freq` (`:17972-17976`).
2. `add_model` `ringing_tower.drc` when `test_model < 1`, else
   `fast_tower_test.drc` (`:17978-17979`). For `test_model < 1`,
   `belt_calib_flip_ringing_tower(model())` rotates object 0 by `M_PI` around Z
   when `belt_calib_rotation_params(angle, axis)` is true (`:17980-17981`,
   `:16798-16804`). No cut, scale or `ensure_on_bed` beyond `add_model`.
3. Junction deviation branch (`has_junction_deviation`: flavor Marlin 2 and
   `machine_max_junction_deviation[0] > 0`, `:1410-1422`): printer
   `machine_max_junction_deviation = [max(first, 0.25)]` (single value); print
   `default_junction_deviation = 0` for every value. Else: `jerk_value = 5.0`
   for Klipper, else `10.0`; printer `machine_max_jerk_x = [max(first, jerk)]`,
   `machine_max_jerk_y = [max(first, jerk)]` (single values); print
   `default_jerk = 0` for every value (`:17987-17995`).
4. `zero_pressure_advance_where_disabled(filament_config)` (`:17997`,
   `:401-420`): resize `pressure_advance` / `adaptive_pressure_advance` to
   `enable_pressure_advance.size()`; for each variant with PA disabled set
   `enable_pressure_advance = true`, `pressure_advance = 0`,
   `adaptive_pressure_advance = false`.
5. Printer: `resonance_avoidance = false`, `input_shaping_emit = false`
   (`:17999-18000`). Filament: `slow_down_layer_time = [0.0]`,
   `slow_down_min_speed = [0.0]`, `slow_down_for_layer_cooling = [false]`
   (`:18001-18003`).
6. Process: `layer_height = 0.2`; `enable_overhang_speed = false` for every
   value; `accel_to_decel_enable = true`; `accel_to_decel_factor = 100%`;
   `timelapse_type = Traditional`; `wall_loops = 1`; `top_shell_layers = 0`;
   `bottom_shell_layers = 1`; `sparse_infill_density = 0%`;
   `detect_thin_wall = false`; `spiral_mode = true`; `spiral_mode_smooth =
   false`; `bottom_surface_pattern = Rectilinear` (`:18004-18016`).
7. `machine_max_speed = min(machine_max_speed_x[0], machine_max_speed_y[0])`;
   `machine_max_acceleration = machine_max_acceleration_extruding[0]`; set
   every `outer_wall_speed = machine_max_speed`, `default_acceleration =
   machine_max_acceleration`, `outer_wall_acceleration =
   machine_max_acceleration`; `precise_z_height = false` (`:18017-18025`).
8. Object 0: `brim_type = OuterOnly`, `brim_width = 3.0`,
   `brim_object_gap = 0.0` (`:18026-18028`). `changed_objects({0})`; print and
   filament tabs `update_dirty` + `update_ui_from_settings` (`:18030-18034`).
9. `_calib_apply_belt_mode()` (`:18036`); `set_calib_params(params)` (`:18037`).

The damping preparation (`Plater.cpp:18038-18103`) performs the same steps 1–9
with the title `Input shaping Damping test`, mode `Calib_Input_shaping_damp`,
and without step 6's `layer_height = 0.2`; all other writes and preset edits
are identical.

Preset edits that stay after the next file: printer
`machine_max_junction_deviation` or `machine_max_jerk_x`/`machine_max_jerk_y`,
`resonance_avoidance`, `input_shaping_emit`; filament `pressure_advance` /
`enable_pressure_advance` / `adaptive_pressure_advance` when zeroed,
`slow_down_layer_time`, `slow_down_min_speed`,
`slow_down_for_layer_cooling`; process `layer_height`, `enable_overhang_speed`,
`accel_to_decel_enable`, `accel_to_decel_factor`, `timelapse_type`,
`wall_loops`, `top_shell_layers`, `bottom_shell_layers`,
`sparse_infill_density`, `detect_thin_wall`, `spiral_mode`,
`spiral_mode_smooth`, `bottom_surface_pattern`, `outer_wall_speed`,
`default_acceleration`, `outer_wall_acceleration`, `precise_z_height`. Object 0
options, the belt flip and `Calib_Params` are project/session state and do not
stay after a new project/model.

## Per-layer G-code (`GCode.cpp:6868-6879`)

The calibration switch runs after `change_layer` (`m_layer_index` is
zero-based after its increment, `GCode.cpp:6777,8507-8512`):

| Condition | Emitted call | Source |
|---|---|---|
| `m_layer_index == 1` | `writer().set_input_shaping('A', params.start, 0.f, params.shaper_type)` (damping + type). | `:6869-6870` |
| Else, `freqStartX == freqStartY && freqEndX == freqEndY` | `writer().set_input_shaping('A', 0.f, interpolate(freqStartX, freqEndX), "")`. | `:6871-6874` |
| Else | `set_input_shaping('X', 0.f, interpolate(freqStartX, freqEndX), "")` then `set_input_shaping('Y', 0.f, interpolate(freqStartY, freqEndY), "")`. | `:6875-6877` |
| Damping `m_layer_index == 1` | `writer().set_input_shaping('X', 0.f, params.freqStartX, params.shaper_type)` then `writer().set_input_shaping('Y', 0.f, params.freqStartY, params.shaper_type)`. | `GCode.cpp:6882-6885` |
| Damping else | `writer().set_input_shaping('A', interpolate(params.start, params.end), 0.f, "")` (damping interpolates across layers). | `GCode.cpp:6886-6888` |

`interpolate_value_across_layers` uses the existing f32 band arithmetic
(`GCode.cpp:10371-10402`, first/zero/one layer returns start). `set_input_shaping`
(`GCodeWriter.cpp:643-712`) emits Klipper `SET_INPUT_SHAPER` (`SHAPER_TYPE`,
`SHAPER_FREQ_X/Y` with `%.2f`, `DAMPING_RATIO_X/Y` with `%.3f`), RepRapFirmware
or Marlin 2 `M593` (`P"type"` only for non-Default/non-DAA, `F%.2f`, `S%.3f`
or axis `X`/`Y` + `F`/`D`), throws for Marlin legacy (`Input shaping is not
supported by Marlin < 2.1.2.\nCheck your firmware version and update your
G-code flavor to ´Marlin 2´.`) and for unsupported flavors (`Input shaping is
only supported by Klipper, RepRapFirmware and Marlin 2.`), applies `Disable`
as all-axis zeroed `Default`, and appends ` ; Override input shaping` when
`full_gcode_comment` is set.

## What exists in Ares before slice 6

- `CalibMode::InputShapingFreq` exists in `calibration.rs`; `CalibParams` lacks
  `freqStartX`, `freqEndX`, `freqStartY`, `freqEndY` and `shaper_type`.
- `project_slice/gcode_emit/machine/envelope.rs:204-280` already ports
  `GCodeWriter::set_input_shaping` (private helper, X/Y variants) and
  `machine.input_shaping_emit` startup emission; the calibration switch needs a
  shared callable helper and the `Calib_Input_shaping_freq` branch.
- `calibration.rs`/`plater/calibration/` has the shared tower helpers
  (`cut_calibration`, `apply_belt_calibration_mode`, `CalibrationPresetEdits`,
  `option_token`, `finish_pressure_advance_calibration`) and the web
  `CalibrationDialog`/`CalibrationNumber` scaffolding.
- Probe uses one `input_shaping_prepare` mode for both preparations, passing
  the X/Y frequencies, damping, shaper type and `test_model`; the dialog's
  shaper types, firmware note and validation limits come from core
  (`input_shaping_dialog_info`, `input_shaping_validation_message`).

## Probe parity cases for slice 6

Frequency and damping: Ringing Tower and Fast Tower on Klipper (`Voron 2.4 250 0.4 nozzle`), RepRap
Firmware, Marlin 2 (with and without junction deviation), Marlin legacy
(writer error path), equal X/Y frequency range (`A` command) vs different X/Y
(separate `X`/`Y` commands), `shaper_type` labels per flavor, damping boundary
values accepted by the check (`0`, just below 1), belt printer Ringing Tower
flip and `_calib_apply_belt_mode`, H2D two-nozzle max limits, and the preset
edits that stay; compare object config, geometry, edits and complete G-code.
