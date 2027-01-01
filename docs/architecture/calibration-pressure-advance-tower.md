# Calibration pressure-advance tower: active-session PA hooks and preparation

Slice 2 of the Calibration menu port (OrcaSlicer v2.5.5 `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). It is a source-cited rewrite of the PA Tower path of `src/libslic3r/calib.hpp`, `Print.hpp/Print.cpp`, `GCode.cpp`, `GCodeWriter.cpp`, `PrintConfig*`, the exact preparation routines in `src/slic3r/GUI/Plater.cpp`/`Utils/CalibUtils.cpp` and the dialog surface in `calib_dlg.cpp`/`MainFrame.cpp`. No Ares-owned pipeline is introduced: the value lives in `Calib_Params` like upstream and the G-code changes happen at the cited `GCode.cpp`/`GCodeWriter.cpp` hooks.

## Upstream boundary

- `src/libslic3r/calib.hpp:41-60`: `Calib_Params` already carries `step` (default 0.1) and the PA tower uses `mode = Calib_PA_Tower`, `start`, `end`, `step`.
- `src/libslic3r/Print.cpp:661-663`: `set_calib_params(params)` (already ported in slice 1).
- `src/libslic3r/GCode.cpp:3452-3468,9457`: per-export `m_calib_config` clears `wipe_inward` for `Calib_PA_Line/PA_Pattern/PA_Tower/Auto_PA_Line/Retraction_tower`; `m_config.apply(m_calib_config)` runs after object/region config. `:9840-9845`: `is_pa_calib` suppresses adaptive-PA evaluation for the three PA modes. `:6820-6825`: per-layer `Calib_PA_Tower` branch writes `writer().set_pressure_advance(interpolate_value_across_layers(start, end, step))`; `:10420-10451` is the interpolation helper including the belt object-Z-span branch.
- `src/libslic3r/GCodeWriter.cpp:599-645`: `set_pressure_advance(double pa, int tool=-1)` text for BBL (`M900 K… L1000 M10 ; …`), Klipper (`SET_PRESSURE_ADVANCE … ; …`), RRF, Repetier, Marlin, and the generic `M900`; negative PA emits nothing. The existing `project_slice/gcode_emit/pressure_advance.rs` formatter is reused.
- `src/slic3r/GUI/Plater.cpp:16903-16940` (`calib_pa`): belt guard refuses PA Line/Pattern; project name `Pressure Advance Test`; print flags `overhang_reverse=false`, `precise_z_height=false`, `wipe_inward=false`; printer `resonance_avoidance=false`; PA Tower calls `_calib_pa_tower`; `set_calib_params` at the end.
- `src/slic3r/GUI/Plater.cpp:17200-17249` (`_calib_pa_tower`): loads `resources/calib/pressure_advance/tower_with_seam.drc`; `enable_wrapping_detection=false`; filament `slow_down_layer_time=[1.0]`; `update_speed_parameter("outer_wall_speed"/"inner_wall_speed")`; object overrides `alternate_extra_wall=false`, `seam_position=spRear`, `wall_loops=2`, `top_shell_layers=0`, `bottom_shell_layers=0`, `sparse_infill_density=0%`, `brim_type=btEar`, `brim_object_gap=0`, `brim_ears_max_angle=135`, `brim_width=6`, `seam_slope_type=None`; print `max_volumetric_extrusion_rate_slope=0`; height cut `ceil((end-start)/step)+1` keeping lower; `_calib_apply_belt_mode()`; selection.
- `src/slic3r/Utils/CalibUtils.cpp:167-194` (`update_speed_parameter`): `get_printer_extruder_count()` = printer `nozzle_diameter` length; `Flow(line_width, layer_height, nozzle)` and `mm3_per_mm`; `filament_max_volumetric_speed / flow.mm3_per_mm()` written per extruder into `outer_wall_speed`/`inner_wall_speed` at `get_index_for_extruder_parameter` (`ParameterUtils.cpp:65`, `PrintConfig.cpp:10865-10882`).
- `src/slic3r/GUI/Plater.cpp:16774-16902` (`belt_calib_rotation_params`, `_calib_apply_belt_mode`): belt-only counter-rotation and support-wedge settings/row shift; `:17181-17199` `cut_horizontal`; `:17250-17269` `_calib_pa_select_added_objects`.
- `src/slic3r/GUI/calib_dlg.cpp:144-400` (`PA_Calibration_Dlg`): title `PA Calibration`; extruder type DDE/Bowden; method radios PA Tower/PA Line/PA Pattern; defaults start `0.0`, end `0.1`/`1.0`, step `0.002`/`0.02` (pattern `0.005`/`0.05`); print-numbers/acceleration/speed fields disabled for tower; validation message `Please input valid values:\nStart PA: >= 0.0\nEnd PA: > Start PA\nPA step: >= 0.001`; belt guard message. In this slice only PA Tower is enabled; the other methods stay visible and disabled.

## Ares destination

- `crates/ares-core/src/calibration.rs`: `CalibParams.step` (default `0.1`, matching `calib.hpp:45`).
- `crates/ares-core/src/project_slice/gcode_emit/calibration.rs`: `Calib_PA_Tower` per-layer branch calling `pressure_advance::command(pa, flavor, is_bbl, None)` with the same f32 interpolation and belt object-Z span as slice 1.
- `crates/ares-core/src/project_slice/gcode_emit/motion/options.rs`: `apply_calibration` mirrors `m_calib_config` after object/region config (`wipe_inward=false` for the PA/retraction modes); `motion/options/build/fields/assemble.rs` disables adaptive PA for `is_pa_calib` (the `pressure_advance.rs` formatter is unchanged).
- `crates/ares-core/src/project/domain/calibration.rs`: persistent typed/raw writes of `calib_pa`/`_calib_pa_tower` settings and `update_speed_parameter` with `ProjectSettings` variant lookup and `project_slice::calibration_flow_volume` (same `Flow` f32/f64 rounding).
- `crates/ares-core/src/plater/calibration/pa.rs`: `PlaterSession::calibrate_pressure_advance` implements `calib_pa` PA Tower preparation, object option writes, optional height cut, belt counter-rotation/support setup and save/reload canonicalization; it returns the session with the active `CalibParams` and never serializes them.
- `crates/ares-wasm/src/plater/calibration.rs`: `createPressureAdvanceCalibrationSession` binding; `web/packages/ares-wasm-js` protocol/worker dispatch and `createPressureAdvanceCalibrationSession`; `web/app/src/shell/PressureAdvanceCalibrationDialog.tsx`, menu item and calibration state start the tower using `calib/pressure_advance/tower_with_seam.drc` fetched only on accept.
- `tools/chain-probe/calibration.cpp` + `calibration-cut.py`: the same upstream-extracted preparation harness as slice 1 adds the `calib_pa`/`_calib_pa_tower`/`_calib_pa_select_added_objects`/`update_speed_parameter` cut names and a `pa_prepare` probe mode; `calibration_pressure_advance.rs` compares object options, geometry and complete G-code against it.

## Session model, preset edits and loading a new model

The prepared tower is an ordinary plater project with edited presets, not a frozen
config route. `PlaterSession` keeps the prepared model, its object settings and
`CalibParams`; the preset changes remain recorded in the project settings and
`different_settings_to_system` columns exactly like a saved project with changed
presets. On a later slice or save, the request's selected presets are composed
normally: a preset kind whose selected name still matches the prepared project keeps
that kind's edited keys (the calibration edits and any later sidebar override); a
kind whose selected preset changed uses the newly selected preset's values. Request
`overrides` apply last and win. Saving writes the composed edited project, and
reopening it takes the ordinary saved-project refresh path.

`Plater.cpp:9004` (`load_files`) resets the calibration mode whenever a model is
loaded into the session, including when a second model is only added to an open
tower. Every existing or future session function that loads a model must clear
`PlaterSession::calibration` (`clear_calibration`); the current static loaders
initialize it empty and call the same clear hook so adding a model to an open
calibration session ends its calibration mode.

## Slice 2 plan and exit criteria

1. **2a core hooks:** `CalibParams.step`, `wipe_inward` calibration override, `is_pa_calib` adaptive-PA suppression, per-layer `M900`/flavor PA text, and whole-G-code parity with the probe (`GCode.cpp:6820-6825,9457,9840-9845`) for flat and belt outputs. Without calibration every output stays byte-identical.
2. **2b preparation + browser:** `calib_pa` tower path with speed caps, object settings, height cut, belt setup; prepare-state and complete-G-code parity against the extracted probe in official and seeded lanes; WASM binding, menu item and `PA_Calibration_Dlg` dialog (tower enabled), browser e2e slice/G-code comparison.

Deferred: PA Line and PA Pattern preparation/pattern object (`_calib_pa_pattern`) and their G-code branches, flow ratio, max volumetric speed, retraction, VFA, input shaping, cornering, device send paths, calibration result dialogs.
