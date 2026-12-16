# Single-extruder filament_map reset after project refresh

## Upstream behavior

Native refreshes unlisted project values when `--uptodate` is set or any
`different_settings_to_system` column is non-empty (`OrcaSlicer.cpp:2775-2779`).
System printer/process refresh replaces refreshed project keys, including
`nozzle_diameter`, with the resolved preset values (`:3184-3200`). The physical
extruder count is derived from the refreshed `nozzle_diameter` (`:3336-3341`).
When the resolved print configuration is assembled, a short `filament_map` is
grown with `1` and, when there is one physical extruder, entries
`0..filament_count` are all assigned `1` (`:6973-6980`). The earlier manual map
rewrite only substitutes `-1` (`:6770-6808`), and the option default is
`ConfigOptionInts{1}` (`PrintConfig.cpp:3095-3099`). Native performs no
entry-range refusal at this step.

A Native resave of
`sequential-first-layer-nozzle-temperature/second-tool.3mf` with
`--extruder-clearance-height-to-rod 47.5` stores the project's two-entry
`nozzle_diameter`, `filament_map = 1,2`, and a fourth non-empty
`different_settings_to_system` column. Slicing that archive triggers the
refresh above; the resolved one-nozzle Creality K1 preset reduces the physical
count to one and the applied map becomes `1,1`. A bare `--slice 1 --uptodate`
on the original input reaches the same state without a resave.

## Ares boundary

`project/effective_config/phases.rs::resolve_with_observer` runs
`cardinality::validate_source_filament_map_entries` after refresh and FDM
normalization, before `materialize`. That function compares raw entries with
the refreshed physical extruder count, so `["1","2"]` on a single refreshed
extruder returns `invalid Orca option filament_map` before
`options/project_variants.rs::expanded_filament_map` and
`normalize_cli_filament_map` can apply the upstream reset. Later materialized
map checks in `cardinality::validate` and variant indexing see the reset map.

Skip the source entry-range check when the refreshed physical extruder count is
one. The materializer overwrites every logical slot in that case. Keep the
existing growth and materialized map checks, and keep the source range check
for multi-extruder inputs unchanged in this slice.

## Scope and deferred behavior

This slice covers single-extruder refresh through either `--uptodate` or a
non-empty saved settings difference, including the Native rod resave path.
Unrefreshed inputs keep their stored machine and map; a same-value resave has
an empty difference column and does not trigger the refresh.

The existing multi-extruder source range check remains in place. Measurements
on two-nozzle fixtures show Native does not produce the same clean refusal:
the Bambu H2C `Auto For Flush` fixture sliced successfully with invalid entries
(`0` or `3`), and the Snapmaker J1 manual fixture either crashed with SIGSEGV
or hung for invalid entries. Ares still returns
`invalid Orca option filament_map` for those invalid multi-extruder maps.
Aligning that path with Native would require defining behavior for Native's
crashes and hangs and is deferred to a separate task.

Malformed map recovery and variant fallback remain out of scope.

## Regression coverage

`print_validation/applied_map_controls.rs` checks that single-extruder invalid
map entries reach Native's next validation result (`Line width too small`,
exit 205) instead of returning the removed map refusal. Saved-archive tests
compare the Native rod resave and bare `--uptodate` slice results, exported
config and gcode footer maps, with controls for an unrefreshed slice,
same-value rod resave, and explicit `1,1` map.
