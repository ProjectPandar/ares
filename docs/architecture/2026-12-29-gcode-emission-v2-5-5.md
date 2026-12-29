# G-code emission v2.5.5 rewrite slice

Target: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
This slice ports package D of the 2.5.0 to 2.5.5 move. Each section names the
upstream file and v2.5.5 commit and the Ares destination boundary; tower and
sliver-layer hunks in `GCode.cpp` stay with package C.

## `ef8348ff` — omit `bed_temperature_formula` for non-BBL printers

- Upstream: `GCode.cpp:8397-8408 (v2.5.5)` `GCode::append_full_config`;
  `Print::is_BBL_printer` (`Print.hpp:1353-1354`).
- Ares destination: `options/config_export/writer.rs::write_config_block` and
  `options/config_export/full_config.rs::write_entries`; the caller already
  computes the printer identity used by the runtime tail.
- Included: the full-config config block omits `bed_temperature_formula` when
  the applied printer is not a Bambu Lab printer; Bambu Lab printers keep the
  key. Slicing still uses the option.
- Deferred: none.

## `90979fda` — write the T command before filament start G-code

- Upstream: `GCode.cpp:11029-11081 (v2.5.5)` single-extruder branch of
  `GCode::set_extruder`; same order as the multi-extruder branch.
- Ares destination: `project_slice/gcode_emit/tool_transition.rs`
  (`set_extruder`, shared `append_semm_temperature`),
  `layer_gcode/startup.rs` (initial non-BBL selection) and
  `motion/tool_selection.rs::toolchange` (returns whether a command was
  written so IMEX suppression and empty commands skip the M104).
- Included: the single-extruder path writes `T<n>` (when the writer emits
  one), syncs the active config, re-sends the nozzle temperature for
  single-extruder multi-material without a prime tower, then renders
  filament start G-code and pressure advance. BBL initial selection and
  single-filament prints without a T command are unchanged.
- Deferred: none.

## `3eb2d3ca` — travel back from a lift at the lifted height, then descend

- Upstream: `GCode.cpp:10491,10643-10680 (v2.5.5)` travel routing and
  `GCodeWriter.cpp:1107-1142 (v2.5.5)` `travel_to_xyz`; exclusion routing
  starts at the live writer height (`GCode.cpp:10494`).
- Ares destination: `motion/exclusion.rs::route_travel`,
  `motion/path/start_travel/approach/move_emit.rs` (descend after XY
  when the lifted nozzle ends lower with a known position and an XY move).
- Included: a lifted nozzle keeps its height over a detour and only
  descends at the target; the Z move is timed from the target XY. The
  descent also takes precedence over a forced layer-change travel
  (`layer_change_travel && retracted`), as in `travel_to_xyz`.
- Deferred: none.

## `ba381234` — overhang speeds measured against the layer below

- Upstream: `GCode.cpp:5115-5135,7012-7020 (v2.5.5)`
  `prepares_overhang_estimator` and `preprocess_overhang_layers`;
  `ExtrusionProcessor.hpp:493-536 (v2.5.5)` `ExtrusionQualityEstimator`.
- Ares destination: `layers/entry_builder.rs::prepare_overhang` and
  `EstimatorHistory`; `layers/drive.inc` call site; lower boundary and
  curled-line lookup by layer index.
- Included: any nozzle enabling overhang speed prepares the estimator;
  each layer is measured against the geometric layer below it even after
  skipped height-range layers, removing stale-layer speeds on belts and
  ordinary prints.
- Deferred: none.

## `ee9f41a5` — start the last non-gapfill fill role empty

- Upstream: `GCode.hpp:247 (v2.5.5)` initializes
  `m_last_notgapfill_extrusion_role` to `erNone`.
- Ares destination: `motion/state.rs` `last_notgapfill_feature:
  Option<&'static str>` starts `None`, so a top-only lift before any
  extrusion does not read a stale role. Already behaves like v2.5.5.
- Deferred: none.

## `a8478abf` — by-object travel after a filament change

- Upstream: `GCode.cpp:4710-4715 (v2.5.5)` raises the next-object origin
  travel to the writer's current Z after a filament change and forces the
  Z command.
- Ares destination: `motion/origin.rs::travel_to_changed_tool_origin`.
- Included: the travel height is `max(max_layer_z + z_hop, writer_z)` and
  the Z move is forced; the same-tool path is unchanged.
- Deferred: none.

## `35e3c42f` — chamber temperature commands only when supported

- Upstream: `GCode.cpp:4020-4032 (v2.5.5)` gates
  `activate_chamber_temp_control` on `support_chamber_temp_control`;
  `Print.cpp:418` adds the printer key to invalidate state.
- Ares destination: `machine/temperature.rs::chamber_settings`; the
  project refresh machine key list already contains the key.
- Included: `M191` startup and `M141 S0` shutdown are emitted only when
  both the filament activation and printer support flags are on.
- Deferred: the upstream profile data changes travel with the profile
  tree.
- Upstream: `2e6c851d` — prime extra length on restart only after a retraction.
  `Extruder.cpp:90-124 (v2.5.5)` stores `m_restart_extra` only when the
  effective retraction length is above `EPSILON`. Ares destination:
  `motion/travel.rs` `stores_restart_extra`, `motion/travel/wipe_sequence.rs`,
  `motion/travel/retract_core.rs`, `motion/path/start_travel/retract.rs`
  and the direct retract tails in `motion/travel.rs`.
- Upstream: `eee08faf` — pressure advance on Anycubic Klipper firmware.
  `GCodeWriter.cpp:612-616 (v2.5.5)` puts a space before the override
  comment in `SET_PRESSURE_ADVANCE`; Ares destination:
  `project_slice/gcode_emit/pressure_advance.rs`.
- Upstream: `90efeee3` — staggered inner seams at a hairpin corner.
  `SeamPlacer.cpp:2398-2432 (v2.5.5)` skips the concave snap when
  `beta_angle <= 0.05` and wraps the stagger depth by the loop perimeter.
  Ares destination: `seam_placement/placement.rs`.
- Upstream: `d1a03c18`, `d993aaf4` — pressure advance calibration object
  definitions (`GCode.cpp:5920-5945,7690,7847,7922,8151,11573-11625`).
  The shared flavor gate (`M486` for Marlin Legacy/Firmware and RRF,
  `EXCLUDE_OBJECT_DEFINE` for Klipper) and RRF name formatting already
  match in `project_slice/gcode_emit/footprint.rs` / `object.rs`; the
  calibration-mode-specific definitions (`Calib_PA_Pattern`, `Calib_PA_Line`)
  belong to the calibration owner and have no Ares calibration mode yet.

## Spiral-vase lifted travel descent

- Upstream: `GCodeWriter.cpp:1109-1139 (v2.5.5)` has no spiral-vase
  exception in `travel_to_xyz`: when the nozzle is lifted and the
  destination is lower than the live Z, it moves in XY first and writes Z
  only at the target. `GCodeWriter.cpp:771-780` still handles the earlier
  no-Z-change lifted band before this descent rule.
- Ares destination:
  `motion/path/start_travel/approach/move_emit.rs::emit_approach_move`.
- Included: `descend_after_xy` takes precedence over the spiral-vase
  combined-XYZ branch; the other branches before the descent check
  (`detour_xy` intermediate legs, template-lifted and lifted no-Z-change
  bands) match upstream branch order, and branches after it are reached
  only when `descend_after_xy` is false. First-position dispatch is
  unreachable with an unclear position.
- Deferred: none.

## Detour first leg keeps the lift

- Upstream: `GCode.cpp:10690-10735 (v2.5.5)` emits intermediate detour
  waypoints with `travel_to_xy`; the pending lift is not cancelled on the
  first leg, so the final waypoint descends after XY.
- Ares destination:
  `motion/path/start_travel/approach/move_emit.rs::emit_approach_move`.
- Included: a detour first leg (`detour_xy`) does not clear
  `lifted_amount`/`lifted` before the remaining waypoints.
- Deferred: none.
