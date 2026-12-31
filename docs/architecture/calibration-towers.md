# Calibration towers: Max flowrate, Retraction, VFA (slice 5)

Target OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). This
slice ports the three remaining tower tests of the Calibration menu:
**Max flowrate** (`CalibMode::Calib_Vol_speed_Tower`), **Retraction**
(`CalibMode::Calib_Retraction_tower`) and **VFA**
(`CalibMode::Calib_VFA_Tower`). Each is the upstream `Plater::calib_*`
preparation, the dialog in `calib_dlg.cpp`, and the existing per-layer switch in
`GCode.cpp`; no Ares-owned slicing pipeline or `calib.cpp` generator is added.
`calib.cpp` contains only the pressure-advance drawing/pattern generators; the
three towers have no `calib.cpp` per-layer code. Input shaping and cornering are
slice 6.

## Upstream source map

| Area | Upstream source | Notes |
|---|---|---|
| Menu | `MainFrame.cpp:3699-3702,3714-3717,3738-3741` (topbar) and `:3804-3807,3820-3823,3844-3847` (menubar) | Labels `Max flowrate`, `Retraction`, `VFA`; handlers `run_calibration(CalibKind::MaxVolumetric/Retraction/VFA)`; dialogs cached in `MainFrame::run_calibration` (`:4724-4748,4770-4778`). |
| Dialogs | `calib_dlg.cpp:669-773` (`MaxVolumetricSpeed_Test_Dlg`), `:780-1035` (`VFA_Test_Dlg`), `:1042-1148` (`Retraction_Test_Dlg`) | All texts, defaults, checks and confirmations below cite these line ranges. |
| Shared scale checkbox | `calib_dlg.cpp:68-81` (`add_scale_checkbox`) | `Auto-scale for nozzle`, default checked, tooltip `This model is designed around a 0.4 mm nozzle with a 0.2 mm layer height.\nWhen the scaling option is enabled (recommended), it dynamically resizes to match your current nozzle diameter and an appropriate layer height, making the test both accurate and easy to read.\nTurn scaling off only if you wish to print the reference model exactly as-is.` |
| Preparation | `Plater.cpp:17741-17821` (`calib_max_vol_speed`), `:17823-17884` (`calib_retraction`), `:17886-17968` (`calib_VFA`) | `new_project`, resource DRC, object/process/filament/printer writes, upper cut, `_calib_apply_belt_mode`, `Calib_Params` handoff. |
| G-code per layer | `GCode.cpp:6803-6867` (calibration switch after `change_layer`), `:3454-3461` (`wipe_inward=false` for retraction), `:10371-10402` (`interpolate_value_across_layers`) | `calib_z` adjustment for belt at `:6803-6818`; `calib.hpp:15-31,41-67` carries the modes, `Calib_Params` and `vfa_layers_per_block=25`, `vfa_base_block_height=5.0`, `vfa_base_nozzle_diameter=0.4`. |
| Resources | `OrcaSlicer/resources/calib/volumetric_speed/SpeedTestStructure.drc` (87,267 B), `.../retraction/retraction_tower.drc` (98,845 B), `.../vfa/vfa.drc` (182,340 B) | Already inside the sparse checkout's `resources/calib` path; no `.github` change. |
| Belt | `Plater.cpp:16806-16900` (`_calib_apply_belt_mode`) | All three preparations call it after their writes/cut (`:17812`, `:17882`, `:17962`). |

## Dialogs: exact texts, defaults, limits and errors

| Test | Title / buttons | Fields, labels, units and defaults | Validation, error texts and other texts |
|---|---|---|---|
| Max flowrate | `Max volumetric speed test` (`calib_dlg.cpp:671`); OK, Wiki Guide (`:726-733`, URL `https://www.orcaslicer.com/wiki/volumetric_speed_calib`) | Settings group (`:684-688`): `Start volumetric speed: ` (`:681`, `mm³/s`, default `5` at `:697`), `End volumetric speed: ` (`:682`, `mm³/s`, default `20` at `:707`), `Step: ` (`:683` context `Increment`, `mm³/s`, default `0.5` at `:716`); all three `wxTextValidator(wxFILTER_NUMERIC)` and `ToDouble`. | `on_start` (`:754-769`): all three must parse; reject when `start <= 0 || step <= 0 || end < start + step`; warning (`:761`) `Please input valid values:\nstart > 0\nstep >= 0\nend > start + step`; mode `Calib_Vol_speed_Tower` (`:765`), then `calib_max_vol_speed`. No extra confirmation. |
| Retraction | `Retraction` (`calib_dlg.cpp:1046`); OK, Wiki Guide (`:1103-1110`, URL `https://www.orcaslicer.com/wiki/retraction_calib`) | Settings group (`:1059-1063`): `Start retraction length: ` (`:1056`, `mm`, default `0` at `:1072`), `End retraction length: ` (`:1057`, `mm`, default `2` at `:1082`), `Step: ` (`:1058` context `Increment`, `mm`, default `0.1` at `:1091`); numeric validators/`ToDouble`. | `on_start` (`:1131-1145`): all parse; reject when `start < 0 || step <= 0 || end < start + step`; warning (`:1138`) `Please input valid values:\nstart > 0\nstep >= 0\nend > start + step` (note the condition allows `start == 0` while the text says `> 0`); mode `Calib_Retraction_tower` (`:1143`), then `calib_retraction`. |
| VFA | `VFA test` (`calib_dlg.cpp:783`); OK, Wiki Guide (`:857-864`, URL `https://www.orcaslicer.com/wiki/vfa_calib`) | Settings group (`:802-803`): `Start speed: ` (`:794`, `mm/s`, default `40` at `:810`), `End speed: ` (`:795`, `mm/s`, default `200` at `:820`), `Step: ` (`:796` context `Increment`, `mm/s`, default `10` at `:829`), numeric validators/`ToDouble`; `Auto-scale for nozzle` checkbox (`:836`, default checked, tooltip above); `Auto-adjust to max volumetric speed` checkbox (`:840-848`, default checked, tooltip `If the end speed would exceed the filament's maximum volumetric speed, automatically lower the layer height (keeping standard values and staying within the machine's limits) to reach it. If even the minimum layer height is not enough, lower the end speed instead.`). | `on_start` (`:886-1031`): parse all; reject when `start <= 10 || step <= 0 || end < start + step`; warning (`:894`) `Please input valid values:\nstart > 10\nstep >= 0\nend > start + step`. Volumetric clamp check (`:899-1025`): with `max_vol_speed > 0`, nozzle > 0, and `end > speed_limit(default_lh)`: if Auto-adjust and resize: pick largest compatible process `layer_height <= default_lh` within machine min/max reaching end; if found, set `vfa_layer_height=chosen_lh` and show info (`:984-992`) `The end speed (%.0f mm/s) exceeds the filament's maximum volumetric speed (%.1f mm³/s) at the default layer height (%.2f mm).\n\nThe layer height has been reduced to %.2f mm (a value used by this printer's profiles) so the tower can reach the requested speed.`; else if candidates exist, propose `new_end = floor(reachable/step)*step` (at least `start+step`) and `min_lh`, warning (`:1002-1009`) `Even at the smallest layer height used by this printer's profiles (%.2f mm) the end speed (%.0f mm/s) exceeds the filament's maximum volumetric speed (%.1f mm³/s).\n\nThe layer height will be set to %.2f mm and the end speed lowered to %.0f mm/s.\n\nContinue?` with Yes/No (No default; No cancels); if no compatible profiles, warning (`:941-946`) `The end speed (%.0f mm/s) exceeds the filament's maximum volumetric speed (%.1f mm³/s), which limits the outer wall to about %.0f mm/s at this line width and layer height.\nSpeeds above this will be clamped, so the upper blocks of the tower will not print at the requested speed.\n\nContinue anyway?` (Yes/No, No default). If Auto-adjust is off or resize disabled, same warning with question `Enable "Auto-adjust" to fix this automatically, or continue anyway?` when resizing is on, else `Enable "Auto-scale for nozzle" and "Auto-adjust" to fix this automatically, or continue anyway?` (`:1020-1023`); Yes/No, No default. Mode `Calib_VFA_Tower` (`:1027`), `calib_VFA` (`:1028`). |

Deliberate difference: the original's non-flow-rate calibrations ignore the Cancel of `new_project` and put their tower into the open project; Ares ends every calibration on Cancel and leaves the project untouched.

All three dialogs use `DialogButtons({"OK"})`; no text input has an explicit
minimum/maximum validator beyond `wxFILTER_NUMERIC` plus the `on_start` checks
above.

## Preparation step by step

| Test | Project/model/cut/scale | Option writes (target) | Params, belt and preset edits that stay |
|---|---|---|---|
| Max flowrate (`Plater.cpp:17741-17821`) | `new_project(false,false,"Max volumetric speed test")` (`:17743-17744`); select Prepare; only `Calib_Vol_speed_Tower`; `add_model("calib/volumetric_speed/SpeedTestStructure.drc")` (`:17748`); object 0; X-only scale `(bed_ext.width - 10) / obj.bounding_box_exact().width` when `< 1` (`:17759-17761`); upper cut `height = (end - start + 1) / step` when `< bbox_exact.z`, `KeepLower` (`:17804-17809`). | Object 0: `enable_overhang_speed=[false]` (BoolsNullable 1), `wall_loops=1`, `alternate_extra_wall=false`, `top_shell_layers=0`, `bottom_shell_layers=0`, `sparse_infill_density=0%`, `outer_wall_line_width=nozzle*1.75` (absolute), `layer_height=nozzle*0.8`, `brim_type=OuterAndInner`, `brim_width=5.0`, `brim_object_gap=0.0`, `precise_z_height=false` (`:17779-17790`). Filament: `filament_max_volumetric_speed = max(get_at(0), 200.0)` for every value, `slow_down_layer_time=[0.0]` (`:17776-17777`). Printer: every `max_layer_height[i] = max(value, nozzle*0.8)` (`:17766-17772`), `resonance_avoidance=false` (`:17778`). Process: `timelapse_type=Traditional`, `spiral_mode=true`, `spiral_starting_flow_ratio=1`, `max_volumetric_extrusion_rate_slope=0`, `enable_wrapping_detection=false` (`:17791-17795`). `changed_objects({0})`; print/filament/printer tabs `update_dirty` + `reload_config` (`:17797-17803`). | `_calib_apply_belt_mode()` (`:17812`); `new_params` scales `start`, `end`, `step` by dividing by `Flow(nozzle*1.75, nozzle*0.8, nozzle).mm3_per_mm() * filament_flow_ratio.get_at(0)` (`:17814-17818`); `set_calib_params(new_params)` (`:17820`). **Preset edits that stay after the next file**: filament `filament_max_volumetric_speed`, `slow_down_layer_time`; printer `max_layer_height`, `resonance_avoidance`; process `timelapse_type`, `spiral_mode`, `spiral_starting_flow_ratio`, `max_volumetric_extrusion_rate_slope`, `enable_wrapping_detection` (edited presets in the bundle, marked dirty in native). Object 0 options, model/cut/scale and `Calib_Params` are project/session state and do not stay after a new project/model. |
| Retraction (`Plater.cpp:17823-17884`) | `new_project(false,false,"Retraction")` (`:17825-17826`); select Prepare; only `Calib_Retraction_tower`; `add_model("calib/retraction/retraction_tower.drc")` (`:17831`); object 0; no scale; upper cut `height = 1.0 + 0.4 + (end - start)/step - EPSILON`, `KeepLower` when `< bbox_exact.z` (`:17873-17879`). | Process: `enable_wrapping_detection=false`, `wipe_inward=false` (`:17839-17840`), `initial_layer_print_height=layer_height` (`:17863`). Nozzle `float` from printer[0]; `layer_height = 0.05` if `<=0.1`, `0.1` if `<=0.2`, else `0.2` (`:17842-17850`); every `max_layer_height[i] = max(value, layer_height)` (`:17852-17855`). Printer: `resonance_avoidance=false`, `use_firmware_retraction=false` (`:17857-17858`). Object 0: `wall_loops=2`, `top_shell_layers=0`, `bottom_shell_layers=3`, `sparse_infill_density=0%`, `layer_height=layer_height`, `alternate_extra_wall=false`, `seam_position=aligned`, `wall_sequence=InnerOuter`, `overhang_reverse=false`, `precise_z_height=false`, `seam_slope_type=None` (`:17859-17870`). `changed_objects({0})`; no `update_dirty`/`reload_config` calls here (`:17871-17882`). | `_calib_apply_belt_mode()` (`:17882`); `set_calib_params(params)` unchanged (`:17883`). G-code also forces `m_calib_config.wipe_inward=false` (`GCode.cpp:3456-3461`). **Preset edits that stay**: process `enable_wrapping_detection`, `wipe_inward`, `initial_layer_print_height`; printer `max_layer_height`, `resonance_avoidance`, `use_firmware_retraction`. Object 0 options, cut and `Calib_Params` do not stay. |
| VFA (`Plater.cpp:17886-17968`) | `new_project(false,false,"VFA test")` (`:17888-17889`); select Prepare; only `Calib_VFA_Tower`; `add_model("calib/vfa/vfa.drc")` (`:17894`); object 0; nozzle = `nozzle_diameter[min(max(extruder_id,0), last)]` else `0.4` (`:17899-17909`); `layer_height = params.vfa_layer_height > 0 ? params.vfa_layer_height : nozzle/2` (`:17911`); upper cut on unscaled model `height = 5.0 * ((end - start)/step + 1) - EPSILON`, `KeepLower` if `< bbox_exact.z` (`:17916-17921`); if `nozzle_based_resize`: `xy_scale=nozzle/0.4`, `z_scale=(25*layer_height)/5.0`, object scale `[xy,xy,z]` when either differs by `> EPSILON` (`:17925-17931`); `ensure_on_bed()` (`:17933`). | Printer: `resonance_avoidance=false` (`:17935`). Filament: `slow_down_layer_time=[0.0]` (`:17936`). Process: `enable_overhang_speed` BoolsNullable false for every value (`:17937`), `timelapse_type=Traditional`, `wall_loops=1`, `alternate_extra_wall=false`, `top_shell_layers=0`, `bottom_shell_layers=1`, `sparse_infill_density=0%`, `detect_thin_wall=false`, `spiral_mode=true`, `enable_wrapping_detection=false`, `precise_z_height=false` (`:17938-17947`); if resize also `initial_layer_print_height=layer_height` (`:17949`). Object 0: if resize `layer_height=layer_height` (`:17950`); `brim_type=OuterOnly`, `brim_width=3.0`, `brim_object_gap=0.0` (`:17952-17954`). `changed_objects({0})`; print/filament `update_dirty` + `update_ui_from_settings` (`:17956-17961`). | `_calib_apply_belt_mode()` (`:17962`); passes `calib_params = params` with `vfa_layer_height = resize ? layer_height : 0.0` to `set_calib_params` (`:17964-17967`). Dialog may have changed `params.end` and set `vfa_layer_height` before this call; those are session-only. **Preset edits that stay**: printer `resonance_avoidance`; filament `slow_down_layer_time`; process `enable_overhang_speed`, `timelapse_type`, `wall_loops`, `alternate_extra_wall`, `top_shell_layers`, `bottom_shell_layers`, `sparse_infill_density`, `detect_thin_wall`, `spiral_mode`, `enable_wrapping_detection`, `precise_z_height`, and conditionally `initial_layer_print_height`. Object 0 options, geometry scale/cut and `Calib_Params` do not stay. |

## Per-layer G-code (`GCode.cpp` / `calib.cpp`)

`calib.cpp` has no tower generators; only `GCode.cpp:6819-6867` runs the
calibration switch after `change_layer`/fan tag. `calib_z` is `print_z` on
upright printers; on belt printers with an active calibration mode it is
`print_z - (first non-empty object layer's print_z - layer height)` so bands
are relative to the object's bottom (`GCode.cpp:6803-6818`).

| Test | Per-layer command / effect | Source |
|---|---|---|
| Max flowrate | `_speed = params.start + max(0, calib_z) * params.step`; `m_calib_config.outer_wall_speed = [round(_speed)]` (floats nullable). Params were divided by `mm3_per_mm * flow_ratio` in preparation, so the per-mm volume follows the requested mm³/s. | `GCode.cpp:6854-6858` |
| Retraction | `_length = params.start + floor(max(0, calib_z - 0.4)) * params.step`; `writer.config.retraction_length = [_length]`; appends `; Calib_Retraction_tower: Z_HEIGHT: %g, length:%g\n`; `m_calib_config.wipe_inward=false`. | `GCode.cpp:6859-6866`, `:3456-3461` |
| VFA | `_speed = interpolate_value_across_layers(float(start), float(end), float(step))` (f32 band arithmetic, `lround` semantics; first/zero/one layer returns start); `m_calib_config.outer_wall_speed = [round(_speed)]`. Geometry is sized so each speed step is 25 layers / 5 mm base block, keeping layer stepping aligned with blocks under nozzle resize. | `GCode.cpp:6844-6852`, `:10371-10402`; `calib.hpp:65-67` |

## What exists in Ares already (before slice 5)

- `crates/ares-core/src/calibration.rs`: `CalibMode::{VolSpeedTower,VfaTower,RetractionTower}`
  exist; `CalibParams` already has `extruder_id`, `start`, `end`, `step`,
  `test_model`, `nozzle_based_resize`; it lacks `vfa_layer_height` and has no
  tower preparation or notices.
- `crates/ares-core/src/project_slice/gcode_emit/calibration.rs`: `append_layer`
  only handles `PaTower`/`TempTower`; `MotionOptions::apply_calibration`
  (`project_slice/gcode_emit/motion/options.rs:213-226`) already sets
  `wipe_inward=false` for `RetractionTower` (and PA modes), but no VFA/max-flow
  per-layer override exists.
- Reusable preparation machinery: `plater/calibration/{temperature,pa,flow_rate}.rs`
  and `calibration/{temperature,flow_rate}.rs`; `apply_belt_calibration_mode`
  (`plater/calibration/pa.rs`), `finish_pressure_advance_calibration` /
  `refresh_calibration_input`, `CalibrationPresetEdits`, `option_token`,
  `object_config` canonical serialization, DRC loading/cutting/scaling and
  `calibration_is_bbl`/`project_with_calibration_edits`.
- Resources exist in the pinned checkout and are copied to the web build; the
  browser `CalibrationMenu.tsx` already lists `Max flowrate`, `Retraction`, `VFA`
  as disabled rows; no dialogs, wasm bindings, TS protocol cases or probe modes
  for these towers exist yet.

## Probe parity tests for slice 5

Add probe preparation/slice modes mirroring the existing calibration modes and
compare complete G-code (reference-only adaptations for window AMS tables,
plate tower positions and process-history model label IDs; Ares output unchanged),
geometry/transforms, object/process/filament/printer settings, and saved
`Metadata/model_settings.config` serialized text for any full-double option.
Cases:

- **Max flowrate**: Ender-3 0.4 default `5/20/0.5`; Ender-3 0.8 nozzle
  (line width `1.4`, layer height `0.64`, `max_layer_height` raised, X scale
  path); H2D 0.4 two nozzles (both `max_layer_height` entries, both
  `filament_max_volumetric_speed` values, `get_at(0)` flow ratio); IdeaFormer IR3
  V2 0.4 belt (belt mode, `calib_z` banding, preparation-only if probe cannot
  slice belt); Elegoo Centauri 0.4 (other vendor); filament `flow_ratio=0.95`
  (param scaling); cut-height exact boundary and a value above the model height;
  invalid dialog values and default `start=5,end=20,step=0.5`.
- **Retraction**: Ender-3 0.4 default `0/2/0.1`; Ender-3 0.8 nozzle (0.2 mm
  layer-height branch); Ender-3 0.2 nozzle (0.1 mm branch); a 0.1 mm nozzle
  custom override (0.05 mm branch); H2D 0.4 two nozzles (all
  `max_layer_height`, `use_firmware_retraction=false`); IdeaFormer IR3 V2 0.4
  belt; Elegoo Centauri 0.4; initial `use_firmware_retraction=1`, non-default
  seam/overhang options; cut-height boundary; invalid dialog values (including
  `start=0` accepted while text says `> 0`).
- **VFA**: Ender-3 0.4 default `40/200/10` with resize on and off; Ender-3 0.8
  nozzle resize on/off (XY/Z scales and `initial_layer_print_height`/
  `layer_height` only when resizing); Ender-3 0.2 nozzle; H2D 0.4 two nozzles
  with `extruder_id=1` and `0`; IdeaFormer IR3 V2 0.4 belt; Elegoo Centauri 0.4;
  auto-adjust end speed above volumetric limit: candidate layer height found,
  only minimum layer height (end lowered, Yes/No), no compatible process
  candidates, Auto-adjust off with resize on, resize off warning; cut-height
  boundary and no-cut; invalid dialog values (`start<=10`, `step<=0`,
  `end<start+step`); saved-project round trip for `vfa_layer_height` and any
  full-double option.
