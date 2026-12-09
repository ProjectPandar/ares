# Strip Type2 contact waits by physical IMEX heater

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`OozePrevention::post_toolchange` emits an addressed base-temperature wait
through the logical writer overload (`GCode.cpp:516–520`,
`GCodeWriter.cpp:359–372`). When a positive contact temperature override is
active, `WipeTowerIntegration::append_tcr2` strips that wait from the assembled
toolchange text (`GCode.cpp:1823–1889`). It selects the base temperature by
logical filament, but matches the address against the physical heater that the
writer used.

Compute the match ID with `imex_physical_heater_for`
(`IMEXHelpers.cpp:88–95`). Look up the logical ID in the effective printer's
`physical_extruder_map` only for IMEX and only when the ID is in range. Pass
through the logical ID otherwise. This is the heater lookup, not the writer's
separate rule for omitting an address.

Apply the predicate from `GCode.cpp:1837–1877` to the toolchange text:

1. Trim leading spaces and tabs for matching. Consider lines starting with
   `M109`.
2. Look for the literal substring `" T"` plus the decimal heater ID. If that
   substring is absent, parse the consecutive decimal digits immediately after
   the first uppercase `T` and compare that integer to the same heater ID.
   No digits or a failed parse cannot match. Keep substring semantics, not a
   stricter token-boundary check.
3. Strip the line only if the address matches and the decimal digits after the
   first uppercase `S` parse to the logical filament's base temperature.
   Preserve the other lines and their line endings.

## Ares boundary and scope

`wipe_tower::emit` passes the incoming logical filament to
`interface_temperature::rewrite`. The toolchange-text filter currently uses it
for both address comparisons. Give that filter the mapped heater ID while
retaining the logical ID for temperature selection. Share the bounds-checked
lookup already used by `temperature::append_logical` instead of introducing
another map rule. Do not change how that writer formats or omits an address.

Leave the sibling scan of tower-generated text unchanged. As upstream notes in
`GCode.cpp:1835–1836`, `WipeTower2::set_extruder_temp` emits no `T` address.
The sibling scan (`GCode.cpp:1892–1938`) still accepts an unaddressed interface
wait, uses its original logical token if `T` is present, excludes tagged waits,
and removes the adjacent planner sync only when stripping the interface wait.
Do not alter the existing tower-text preheat rewrite either.

This slice changes only the heater match in the contact toolchange filter.
Defer changes to custom template temperature substitution, temperature lookup,
contact planning, deferred preheat and tagged waits, Type1, and tool selection.

## Parity cases

Use an authored two-colour Xplorer IDEX Primary project with an in-bounds Type2
tower, ooze prevention enabled, standby delta `-5`, contact temperatures
`225,230`, and deferred tower wait disabled. Remove only the authored toolchange
template's two heating commands so the case isolates slicer-generated waits.
Verify those effective settings and compare the entire public API and CLI
G-code against both Native lanes with only generator-banner normalization.

- Map `1,0`, contact on: after logical `T1`, both Native lanes go straight to
  `SET_PRESSURE_ADVANCE` at line 468. Ares inserts `M109 S219 T0` first. The
  ten extra base-temperature waits are the only differences. The fix removes
  them without changing the startup wait or the rest of the stream.
- Map `0,1`, contact on: all engines already strip the corresponding waits
  and match in both lanes.
- Map `1,0`, contact off: all engines keep the correctly addressed waits and
  match in both lanes.
