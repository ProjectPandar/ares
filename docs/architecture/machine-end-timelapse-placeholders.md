# Machine-end timelapse placeholder inputs

The print-end renders (`filament_end_gcode` per slot, then
`machine_end_gcode`) share one dynamic config upstream
(`GCode.cpp:4852-4878`): `layer_num`, `layer_z`, `max_layer_z`,
`nozzle_diameter_at_nozzle_id` and `nozzle_volume_types`, plus, set
per filament_end slot and retained for the machine_end render,
`filament_extruder_id`, `current_filament_id`, `current_extruder_id`
and `current_nozzle_id` (`:4863-4873`). The per-template key list
agrees (`PrintConfig.cpp:13589-13591`).

The timelapse dynamic keys live only in `timelapse_gcode_config`
(`GCode.cpp:6565-6576`): `most_used_physical_extruder_id` (`:6569`),
`curr_physical_extruder_id` (`:6570`), `timelapse_pos_x` (`:6571`),
`timelapse_pos_y` (`:6572`), `has_timelapse_safe_pos` (`:6573`),
`timelapse_inline_photo` (`:6574`), `farthest_point_timelapse_enabled`
(`:6575`) and `clear_to_x0` (`:6576`), matching the `time_lapse_gcode`
key list (`PrintConfig.cpp:13596-13599`). `timelapse_type` is not a
dynamic key: it is a print config option, so the placeholder parser
resolves it from the full config in every template and renders the
configured value.

## Ares boundary

The print-end render in `finish.rs` builds one config from the shared
base config plus `refresh_writer_state`, inserts the layer keys
(`finish.rs:52-63`), and then inserts four timelapse-named values
that upstream never supplies in this context (`finish.rs:64-67`):

- `timelapse_type` as the number `0.0`, overriding the configured
  enum value from the base config;
- `most_used_physical_extruder_id` as `1`;
- `curr_physical_extruder_id` as `1`;
- `has_timelapse_safe_pos` as `false`.

The same config renders the final filament_end slots and
machine_end, so a custom template naming any of the four renders in
Ares where upstream rejects the slice, and `{timelapse_type}` at
project value 1 renders `0` instead of `1`. The other timelapse
dynamic keys (`timelapse_pos_x/y`, `timelapse_inline_photo`,
`farthest_point_timelapse_enabled`, `clear_to_x0`) are not inserted
here and already fail with the same parser error upstream raises.
No other print-end config source inserts the four names.

## Scope

Delete the four inserts at `finish.rs:64-67`. No replacement value
and no fallback is added:

- The three dynamic keys become unknown variables in the print-end
  renders and fail with the same exit code and parser error line
  upstream raises (`machine_end_gcode Parsing error at line 1` for a
  one-line template), because the Ares placeholder parser ports the
  upstream error for an unbound name.
- `{timelapse_type}` resolves from the base config again, which
  already carries the configured enum (the `time_lapse_gcode` render
  in `timelapse.rs` renders the configured value through the same
  base config).

The legit print-end keys (`layer_*`, `filament_extruder_id`,
`current_*`, nozzle vectors) and the timelapse render's own inserts
in `timelapse.rs` are untouched. Stock machine_end templates do not
name the deleted keys (the timelapse dynamic keys occur only in
`time_lapse_gcode` templates in the stock profiles).

## Deferred

- `filament_extruder_id` in `change_filament_gcode`: the change
  dynamic configs (`GCode.cpp:1276-1470` in `append_tcr`, rendered at
  `:1470`; `GCode.cpp:11218-11355` in `set_extruder`, rendered at
  `:11355`) never insert it, but the Ares base config
  (`placeholders.rs:96`) and `refresh_writer_state`
  (`writer_state.rs:54-56`) supply it to every render. Removing it
  there, while keeping the explicit inserts at the legit
  filament_start/filament_end sites, is a separate slice.
- Initial-render current-id seeding for the tower-off
  filament_start render (`GCode.cpp:11001-11004` persistent ids).
- Layer-change accumulated mass (`curr_accumulated_mass`,
  `GCode.cpp:6128-6138` timing).
