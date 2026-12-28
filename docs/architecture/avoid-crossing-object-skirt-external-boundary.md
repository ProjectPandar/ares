# AvoidCrossingPerimeters Object Skirt External Boundary

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:5927-5980` (`generate_skirt`): before
  emitting skirt loops the planner is switched to the external motion planner
  (`use_external_mp()`); after the loops it clears the flag and, on the first
  layer when the first loop group starts at loop zero, calls `disable_once()` so
  the following travel to the object starts straight.
- `GCode.cpp:6008-6016` (`generate_object_skirt_group`): per-object skirts call
  the same `generate_skirt`, so their first travel must route against the
  chunk-wide external hole boundary and the one-shot disable must be armed
  afterwards.

## Ares Destination Boundary

- `project_slice/gcode_emit/layers/object_skirt.rs`: wrap both object-layer and
  support-only `SkirtPlan::emit_group` calls with `state.use_external_mp` set
  and cleared; after successful emission on the first layer set
  `state.avoid_crossing_disabled_once = true`.

## Included and Deferred Behavior

- **Included**: `per-object-skirt-brim-types/outer-only.3mf` with
  `--reduce-crossing-wall=1`: Native routes the travel from the previous object
  around the expanded object hole; Ares now emits the same detour instead of a
  straight line.
