# Machine-start `current_extruder_id` placeholder

Upstream computes the initial physical extruder before any custom G-code
runs (`GCode.cpp:3714`: `extruder_id = get_extruder_id(initial_extruder_id)`),
then publishes the initial filament vocabulary on the placeholder parser
(`GCode.cpp:3763-3766`): `current_filament_id` is the logical initial
filament slot, `current_extruder_id` is that physical extruder id, and
`current_nozzle_id` is the logical nozzle id. `machine_start_gcode` is
rendered through the same parser (`GCode.cpp:4381`), so a user machine-start
template may read `[current_extruder_id]`. The physical translation is
`Print::get_extruder_id` (`Print.cpp:5014`): the applied one-based
`filament_map` entry for the filament, minus one, or 0 when unmapped.

Ares already carries this translation as `mapped_extruder_id`
(`crates/ares-core/src/options/project_variants.rs`, citing
`Print.cpp:5008-5015`), and the same closure inside the initial-filaments
resolution (`machine/first_filaments.rs`, citing `Print.cpp:5008-5014`).
This slice reuses that mapping; it does not add a second one. The
machine-start config is assembled from the base placeholder config plus
`insert_machine` (`machine/start_config.rs`, `machine/first_filaments.rs`),
which currently inserts `current_extruder`, `filament_extruder_id`,
`current_filament_id`, `initial_filament_id` and `current_hotend` but not
`current_extruder_id`. A machine-start template referencing
`[current_extruder_id]` therefore fails with a variable-does-not-exist
template error and produces no G-code, where upstream renders the physical
id. The machine-end render already binds the name separately
(`finish.rs`); that config does not feed machine-start.

Fix: carry the initial physical extruder id computed by the existing
mapping through `InitialFilaments` and insert `current_extruder_id` in
`insert_machine`, alongside the sibling initial bindings.

Witnesses, whole G-code comparison in both lanes through the live CLI seam,
with the marker line prepended to the stock `machine_start_gcode` of each
tracked fixture:

- `tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf` (single
  extruder): `[current_extruder_id]` renders 0, equal to
  `[current_filament_id]` and `[current_extruder]` on this fixture.
- `tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf`
  (`filament_map` maps both logical filaments to physical extruder 1):
  `[current_extruder_id]` renders 1 while `[current_filament_id]` and
  `[current_extruder]` render the logical 0, so the physical translation is
  witnessed distinctly from the logical slot.

Deferred: the sibling `filament_start_gcode` render, whose
`[current_filament_id]` binding is missing in a different template config;
the other upstream contexts that set `current_extruder_id`
(toolchange, non-support start overlays, pause, extrusion-role change);
and belt/parallel modes beyond the two witnesses above.
