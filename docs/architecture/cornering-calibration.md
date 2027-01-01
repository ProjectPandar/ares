# Cornering calibration (slice 7)

Target OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). This
slice ports the Calibration menu's **Cornering** test
(`CalibMode::Calib_Cornering`), including its three test models, junction
deviation / classic jerk selection, belt mode and per-layer G-code.

## Upstream source map

| Area | Upstream source | Notes |
|---|---|---|
| Menu | `MainFrame.cpp:3719-3721` (topbar), `:3825-3827` (menubar), `:4750-4754` (dialog) | Label `Cornering`, tooltip `Cornering calibration`; creates a fresh `Cornering_Test_Dlg` and destroys it after `ShowModal`. |
| Dialog | `calib_dlg.cpp:1584-1770` (`Cornering_Test_Dlg`), `:1727-1768` (`on_start`) | Title, model radios, start/end fields, flavor notes, limits, warning and `Calib_Params` handoff. |
| Preparation | `Plater.cpp:18105-18168` (`Calib_Cornering`), `:1410-1422` (`has_junction_deviation`), `:401-420` (`zero_pressure_advance_where_disabled`), `:16798-16804` (`belt_calib_flip_ringing_tower`), `:16806-16900` (`_calib_apply_belt_mode`) | Model choice, belt flip, printer/process/filament writes, shared writes with slice 6 and `Calib_Params`. |
| G-code per layer | `GCode.cpp:6890-6899`, `:10371-10402` (`interpolate_value_across_layers`), `GCodeWriter.cpp:483-530` (`set_jerk_xy`), `:581-600` (`set_junction_deviation`) | Marlin 2 junction deviation when `machine_max_junction_deviation[0] > 0`, otherwise jerk; both interpolate start..end across layers. |
| Resources | `OrcaSlicer/resources/calib/input_shaping/ringing_tower.drc` (21,679 B), `.../fast_tower_test.drc` (8,385 B), `.../cornering/SCV-V2.drc` (14,441 B) | Already inside the sparse checkout's `resources/calib` path. |

## Dialog: original window and exact texts

The original window is a modal `Cornering test` dialog with a Wiki Guide
button (`https://www.orcaslicer.com/wiki/cornering_calib`) and OK. It has two
group boxes:

- `Test model`: vertical radios `Ringing Tower` (default, 0), `Fast Tower`
  (1), `SCV-V2` (2). `params.test_model` is the selected index.
- `Cornering settings`: `Start: ` and `End: ` numeric fields (each with a
  unit) and a grey note. The flavor note is added under the first note when
  applicable.

The three original windows represented by the cases are:

| Flavor / printer | Default `Start` / `End` | Unit | Notes shown | Validation limit / warning |
|---|---|---|---|---|
| Klipper (Voron 2.4 250) | `1.000` / `15.000` | `mm/s` | `Note: Lower values = sharper corners but slower speeds.` | error `Please input valid values:\n(0 <= Cornering <= 100.000)`; warning `NOTE: High values may cause Layer shift (>20.000)` |
| Marlin 2 with `machine_max_junction_deviation[0] > 0` | `0.000` / `0.250` | `mm` | `Note: Lower values = sharper corners but slower speeds.` then `Marlin 2 Junction Deviation detected:\nTo test Classic Jerk, set 'Maximum Junction Deviation' in Motion ability to 0.` | error `... <= 0.300`; warning `... (>0.250)` |
| RepRapFirmware | `1.000` / `15.000` | `mm/s` | `Note: Lower values = sharper corners but slower speeds.` then `RepRap detected: Jerk in mm/s.\nOrcaSlicer will convert the values to mm/min when necessary.` | error `... <= 100.000`; warning `... (>20.000)` |

Marlin 2 without a positive `machine_max_junction_deviation[0]` uses the jerk
defaults and shows `Marlin 2 Classic Jerk detected:\nTo test Junction
Deviation, set 'Maximum Junction Deviation' in Motion ability to a value >
0.`; other flavors show only the first note. Source: `calib_dlg.cpp:1614-1686,
1727-1768`.

`on_start` parses both fields with `ToDouble`; a parse failure, `start < 0`,
`end > max_end` (0.3 for Marlin 2 junction deviation, else 100) or
`start >= end` shows the error and returns. Otherwise `end > warning_threshold`
(0.25 junction deviation, else 20) shows the warning; after its OK the test
continues. It then sets `mode = Calib_Cornering`, `test_model` and calls
`Calib_Cornering`.

## Preparation step by step

`Calib_Cornering` (`Plater.cpp:18105-18168`):

1. `new_project(false, false, "Cornering test")`, select Prepare, return unless
   mode is `Calib_Cornering` (`:18107-18111`).
2. Add `ringing_tower.drc` (model 0), `fast_tower_test.drc` (1) or
   `SCV-V2.drc` (2) (`:18113-18117`). Model 0 on a belt with an active
   calibration rotation is rotated by `M_PI` around Z (`:18118-18119`,
   `:16798-16804`).
3. Junction deviation branch (`has_junction_deviation`: flavor Marlin 2 and
   `machine_max_junction_deviation[0] > 0`): printer
   `machine_max_junction_deviation = [params.end]` (no `max`), process
   `default_junction_deviation = 0` for every value. Else: printer
   `machine_max_jerk_x = [params.end]`, `machine_max_jerk_y = [params.end]`,
   process `default_jerk = 0` for every value (`:18123-18132`).
4. `zero_pressure_advance_where_disabled(filament_config)` (`:18134`).
5. Printer: `resonance_avoidance = false`, `input_shaping_emit = true`,
   `input_shaping_type = Disable` (`:18136-18138`). Filament:
   `slow_down_layer_time = [0.0]`, `slow_down_min_speed = [0.0]`,
   `slow_down_for_layer_cooling = [false]`,
   `filament_max_volumetric_speed = [max(first, 200.0)]` (`:18139-18143`).
6. Process and object 0: the shared rows `enable_overhang_speed = false`
   (every value), `timelapse_type = Traditional`, `wall_loops = 1`,
   `top_shell_layers = 0`, `bottom_shell_layers = 1`,
   `sparse_infill_density = 0%`, `detect_thin_wall = false`,
   `spiral_mode = true`, `spiral_mode_smooth = false`,
   `bottom_surface_pattern = Rectilinear`, `outer_wall_speed =
   min(machine_max_speed_x[0], machine_max_speed_y[0])` (every value),
   `default_acceleration = outer_wall_acceleration =
   machine_max_acceleration_extruding[0]` (every value), `precise_z_height =
   false`, object 0 `brim_type = OuterOnly`, `brim_width = 3.0`,
   `brim_object_gap = 0.0` (`:18144-18158`). Unlike input shaping it does not
   touch `accel_to_decel_*` or `layer_height`.
7. `changed_objects({0})`, print/filament tab updates (`:18160-18165`),
   `_calib_apply_belt_mode()` and `set_calib_params(params)` (`:18166-18167`).

Preset edits that stay after the next file: printer `machine_max_junction_deviation`
or `machine_max_jerk_x`/`machine_max_jerk_y`, `resonance_avoidance`,
`input_shaping_emit`, `input_shaping_type`; filament `pressure_advance` /
`enable_pressure_advance` / `adaptive_pressure_advance` when zeroed,
`slow_down_layer_time`, `slow_down_min_speed`, `slow_down_for_layer_cooling`,
`filament_max_volumetric_speed`; process `enable_overhang_speed`,
`timelapse_type`, `wall_loops`, `top_shell_layers`, `bottom_shell_layers`,
`sparse_infill_density`, `detect_thin_wall`, `spiral_mode`,
`spiral_mode_smooth`, `bottom_surface_pattern`, `outer_wall_speed`,
`default_acceleration`, `outer_wall_acceleration`, `precise_z_height`,
`default_junction_deviation` or `default_jerk`. Object 0 options, the belt
flip and `Calib_Params` are project/session state and do not stay after a new
project/model.

## Per-layer G-code (`GCode.cpp:6890-6899`)

At the calibration switch, after the layer change, every layer emits either:

| Condition | Emitted call | Source |
|---|---|---|
| Flavor Marlin 2 and `machine_max_junction_deviation[0] > 0` | `writer().set_junction_deviation(interpolate(start, end))` — `M205 J%.3f` clamped to the positive machine maximum, with ` ; Junction Deviation` under full comments; `<= 0` emits nothing. | `GCode.cpp:6891-6895`, `GCodeWriter.cpp:581-600` |
| Otherwise | `writer().set_jerk_xy(interpolate(start, end))` — skips values `< 0.01` or equal to the previous jerk; Klipper `SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY=...`, Repetier `M207 X...`, others `M205 X... Y...` (BBL appends `Z... E...`), clamped by the positive `machine_max_jerk_x/y`, with ` ; adjust jerk` under full comments. | `GCode.cpp:6896-6898`, `GCodeWriter.cpp:483-530` |

`interpolate_value_across_layers` is the shared band arithmetic
(`GCode.cpp:10371-10402`): the first/zero/one layer returns `start`, otherwise
`start + sign * band * step` with `step = 0` (linear ratio across the layer
count). The belt branch uses the object's own Z span.

## Shared writes with slice 6

Slice 6's input-shaping preparation and `Calib_Cornering` share the writes from
`enable_overhang_speed` through object 0's brim (step 6 above). One core
function performs those shared writes; the input-shaping and cornering
preparations only add their mode-specific printer/filament/process rows before
and after it. Slice 6 keeps its `accel_to_decel_*` and frequency-only
`layer_height` rows; cornering keeps its `input_shaping_emit = true`,
`input_shaping_type = Disable`, `filament_max_volumetric_speed` floor and
unclamped `params.end` machine limits.

## Probe parity cases

`cornering_prepare` takes `start`, `end`, packed `test_model` and the loaded
model bytes, then calls `Plater::Calib_Cornering`. Cases compare object config,
geometry, preset edits and complete G-code for: Ringing Tower, Fast Tower and
SCV-V2 on Klipper; Marlin 2 classic jerk; Marlin 2 junction deviation;
RepRapFirmware; a two-nozzle-column printer (H2D); a filament whose
volumetric limit is above 200; and belt Ringing Tower preparation-only (model
rotation and belt mode).
