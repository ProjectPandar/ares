# Persistent `current_filament_id` / `current_extruder_id` placeholders

Upstream publishes both names on the placeholder parser itself, not
in individual render configs. Before any custom G-code runs,
`current_filament_id` is set to the initial filament slot and
`current_extruder_id` to its physical extruder id
(`get_extruder_id(initial_extruder_id)`, computed at
`GCode.cpp:3714`; sets at `GCode.cpp:3763-3764`). Every filament
selection refreshes the same pair on the persistent parser
(`set_extruder`, `GCode.cpp:11003-11004`; toolchange,
`GCode.cpp:11412-11413`; Type1 tower, `GCode.cpp:1577-1578`), so
every later template render — machine start, filament start, layer
change, pause, extrusion-role change, machine end — can read the
active filament slot and its physical extruder. A few renders
additionally override the pair in their own config for the filament
they render: the BBL initial filament start uses the initial
non-support filament (`GCode.cpp:4423-4424`), the Type1 tower start
uses the newly started tool (`GCode.cpp:1598-1599`), and the
filament-end and machine-end renders use the ending filament
(`GCode.cpp:1190-1191`, `:1292`, `:4864-4865`).

Ares models the persistent parser state in
`motion::refresh_writer_state` (`motion/writer_state.rs`), which
every custom-G-code render passes through: it already refreshes
`current_extruder`, `filament_extruder_id` and `current_nozzle_id`
from the active filament when an extruder is selected, and
`InitialFilaments::insert` (`machine/first_filaments.rs`) seeds the
initial-filament vocabulary before any selection. Neither binds
`current_filament_id` or `current_extruder_id` except in the
machine-start config (`insert_machine`) and the filament-start
renders, where they were inserted per site. A pause template
(`machine_pause_gcode`, rendered at `GCode.cpp:5763` through the
caller at `:6971`) or an extrusion-role-change template
(`change_extrusion_role_gcode` and its filament/process siblings,
`GCode.cpp:9815-9833`) referencing either name therefore fails with
a variable-does-not-exist template error and produces no G-code,
where upstream renders the active slot and physical extruder.

Fix: bind the pair in the shared persistent-state refresh.
`InitialFilaments::insert` seeds `current_filament_id` /
`current_extruder_id` from the initial filament (upstream
`:3763-3764`), and the selected-extruder branch of
`refresh_writer_state` rebinds both from the active filament
(upstream `:11003-11004`). The machine-start and ordinary
filament-start per-site inserts become redundant duplicates of the
seeded values and are removed; per-render overrides stay where
upstream overrides the persistent pair for the rendered filament
(toolchange and Type1 filament-start renders, filament-end and
machine-end renders, layer change). Existing Ares scaffolding in
these files is the temporary compatibility shell this slice
replaces with the upstream persistent-parser mechanism; no new
pipeline stage is introduced.

Witnesses, whole G-code comparison in both lanes through the live
CLI seam, against tracked fixtures with single-key template
variants:

- `tests/parity/validation/cli-exit/custom-gcode/mk4-pause-vars.3mf`
  (`filament_map` `[1, 1]`, so slot 1 maps to physical extruder 0):
  a `machine_pause_gcode` template renders
  `current_filament_id` 1 and `current_extruder_id` 0; sibling
  controls `[current_extruder]` (1) and `[current_nozzle_id]` (0)
  render unchanged.
- `tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf` (single
  extruder): a `change_extrusion_role_gcode` template renders both
  names 0 at every role transition; the `[current_extruder]`
  control renders 0.
- The existing machine-start and filament-start current-id
  witnesses stay green with the per-site inserts removed.

Deferred: the color-change pause block (`GCode.cpp:5726-5754`) is
compiled out as shipped; `template_custom_gcode` shares the pause
render but its tracked fixture carries no Template entry; a pause
after a mid-print filament change follows the same refresh
mechanism and is not separately witnessed.
