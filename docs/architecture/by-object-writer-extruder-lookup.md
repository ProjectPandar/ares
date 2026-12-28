# By-object writer extruder lookup

## Upstream boundary

`GCode::_do_export` registers the writer extruders differently per print
sequence (`GCode.cpp:3646-3649,3676-3679`):

- by object calls `set_extruders(print.extruders())`, the raw 0-based
  `Print::object_extruders()` + support + wipe-tower selector list
  (`Print.cpp:689-703,730-805`). Mixed-colour slots stay in this list
  (for example `{2}`); their component filaments are not added;
- by layer calls `set_extruders(tool_ordering.all_extruders())`, after
  mixed slots have been resolved to components.

`GCodeWriter::toolchange` (`GCodeWriter.cpp:803-831`) looks up the requested
filament in that sorted registered list with `lower_bound_by_predicate` and
activates the first registered `Extruder` whose id is not below the request.
`Extruder::id()` is therefore the registered id, not necessarily the request:
for registered `{2}`, requests for filament 0 or 1 activate the entry of slot
2. `GCodeWriter::need_toolchange` (`GCodeWriter.cpp:1678-1681`) compares that
registered id with the request, so for a missing component `need_toolchange`
remains true every time it is requested.

Every reader of `m_writer.filament()` then sees the registered slot column:
the outgoing end G-code and `previous_extruder` placeholder of the change
template, old retraction lengths, old E feedrate and flush volume,
temperatures, ooze standby, and wipe path (`GCode.cpp:10990-11430`). The
extra call in the mixed-sublayer loop (`GCode.cpp:7847`) asks
`set_extruder` for the same component again at the sublayer Z; because the
registered current id still differs, it repeats the complete filament change
for that request (`T0 ... T0`, `T1 ... T1`). With a resolved list (by layer)
the second request equals the active registered id and returns immediately.

A requested filament above the last registered entry makes upstream
`lower_bound_by_predicate` return `end()` and the original dereferences it
(`GCodeWriter.cpp:806-807,1659-1661`), which is undefined behavior. Ares does
not port that case: `ExtruderRegistry::registered_for` expresses the same
first-not-below lookup for requests within or below the list, and clamps a
request above the last registered entry to that last entry (and to the
request id only when the list is empty) so the writer stays total.

The same lookup is used by the non-mixed cases where the plan requests a
filament not present in `print.extruders()` (for example a support or
`wipe_tower_filament` selector outside the object-extruder set).

## Ares boundary

`project_slice/gcode_emit/orchestration/state.rs` already selects
`tool_ordering::print_extruders` for by-object and
`ToolOrdering::all_extruders` for by-layer. `motion/extruder_registry.rs`
stores that sorted list and implements `registered_for` with the upstream
lower-bound semantics; `motion/tool_selection.rs::select` activates the
registered entry and keeps the requested id separately for the emitted tool
command and `current_*` placeholders.

`tool_transition.rs::set_extruder` now ports the `need_toolchange` early
return (`state.extruder_selected && active_id == filament`). Mixed sublayer
emission marks the first entry of each sublayer group in
`layers/island_visits.rs::append_sublayer` and calls the new
`tool_transition::sublayer` hook at the sublayer Z from `tool_entry.rs`, once
per group, matching `GCode.cpp:7847`.
