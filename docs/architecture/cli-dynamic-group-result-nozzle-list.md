# Dynamic group result uses the planned nozzle list

When dynamic regrouping runs, `plan_filament_mapping_and_order_by_combo_ranges`
stores nozzle ids in the `LayeredNozzleGroupResult` for the grouping context's
own nozzle list. `LayeredNozzleGroupResult::get_extruder_map`
(`MultiNozzleUtils.cpp:319-337`) indexes that list directly, and the dynamic
write-back (`Print.cpp:4834-4852`) publishes the resulting 1-based extruder
map.

Ares selected the static one-nozzle-per-extruder list whenever the printer
had no extra configured nozzles, even when a dynamic order had been planned.
The planned nozzle ids could then miss that shorter list, producing a zero
extruder id in `filament_map` and an `invalid Orca option filament_map` error
in the export route. Use the context's planned nozzle list whenever a dynamic
order exists, matching `get_extruder_map`.
