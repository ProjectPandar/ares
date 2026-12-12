# Filament-start `current_filament_id` and `current_extruder_id` placeholders

Upstream publishes the current filament vocabulary on the placeholder
parser before any custom G-code runs (`GCode.cpp:3763-3764`):
`current_filament_id` is the logical filament slot and
`current_extruder_id` is its physical extruder id
(`get_extruder_id(initial_extruder_id)`, computed at `GCode.cpp:3714`;
`Print::get_extruder_id`, `Print.cpp:5014`). The initial
`filament_start_gcode` render reads the same bindings twice over: the
BBL startup path passes `current_filament_id` and `current_extruder_id`
for the initial non-support filament in its render config
(`GCode.cpp:4423-4431`), and the single-extruder `set_extruder` path
refreshes both parser bindings immediately before rendering
(`GCode.cpp:11003-11004`, render at `:11033`), so a user filament-start
template may read either name.

Ares renders the initial filament start in `append_print_preamble`
(`layer_gcode/startup.rs`), inserting `current_extruder`,
`filament_extruder_id` and `current_nozzle_id` into the template config
but neither `current_filament_id` nor `current_extruder_id`. The base
config (`placeholders.rs`) likewise carries neither name. A
filament-start template referencing either name therefore fails with a
variable-does-not-exist template error and produces no G-code, where
upstream renders the logical slot and the physical extruder id. The
machine-start config binds `current_extruder_id` separately
(`insert_machine` in `machine/first_filaments.rs`, from the earlier
machine-start slice); that config does not feed the filament-start
render.

Fix: turn the filament-map extruder closure inside the
initial-filaments resolution (`machine/first_filaments.rs`: one-based
`filament_map` entry minus one, fallback 0) into a single
`InitialFilaments::extruder_id(filament)` accessor, and use it at both
the machine-start site (replacing the stored initial-only field) and
every filament-start site: the initial render in `layer_gcode/startup.rs`,
the toolchange render in `tool_transition.rs` (upstream parser set at
`GCode.cpp:11412-11413`), and the Type1 tower render in
`wipe_tower/type1/templates.rs` (upstream parser set at
`GCode.cpp:1577-1578`, config at `:1598`). No second copy of the
translation is added. Each filament-start config additionally binds
`current_filament_id` to the rendered filament slot, matching
`GCode.cpp:4423` and `:11003`.

Witnesses, whole G-code comparison in both lanes through the live CLI
seam, against tracked fixtures with `filament_start_gcode` variant
values:

- `tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf` (single
  extruder): `[current_filament_id]` and `[current_extruder_id]` each
  render 0, and the sibling `[current_extruder]` control renders 0.
- `tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf`
  (`filament_map` maps both logical filaments to physical extruder 1):
  the slot-0 filament-start template renders `current_filament_id` 0
  with `current_extruder_id` 1, so the BBL non-support translation is
  witnessed distinctly from the logical slot id.

Deferred: the other upstream contexts that set
`current_extruder_id` (toolchange dynamic config, pause and
color-change overlays, extrusion-role change); the filament-end
renders (`GCode.cpp:1190,1292`); and belt or parallel modes beyond the
two witnesses above.
