# Machine-start temperature tool suffix and initial extruder

Upstream `GCodeWriter.cpp:278` sets `multiple_extruders` from the writer's
`set_extruders` list: `GCode.cpp:3648` passes `print.extruders()` for
sequential prints and `GCode.cpp:3679` passes `tool_ordering.all_extruders()`
otherwise. `GCodeWriter.cpp:317-372` passes `tool = -1` when
`!multiple_extruders || m_single_extruder_multi_material`, so a single used
extruder or single-extruder multi-material printer emits `M104 S...` without a
`T` suffix. The loop at `GCode.cpp:5601` iterates `print.extruders()`, which
can differ from the writer's set when a custom per-layer tool change adds a
filament that no object prints.

`GCode.cpp:5594-5608` selects the first-layer temperature from
`first_printing_extruder_id` (`initial_extruder_id` at the call sites
`:4386,:4465,:4701`): single-extruder multi-material emits only that
filament's temperature, and ooze prevention compares each tool against that
initial id. The startup calls at `:4386` and `:4465` run before
`DoExport::init_ooze_prevention` at `:4493`, so `m_ooze_prevention.enable` is
still false there and no standby adjustment is applied to startup temperatures;
the by-object restart call at `:4701` runs after initialization and keeps the
standby adjustment.

Ares `project_slice/gcode_emit/machine/temperature.rs` previously derived
`multiple_extruders` from `nozzle_diameter.len() > 1` and later from the
lowest used object filament, took the first printing extruder from the lowest
used id, and applied ooze prevention at startup. The fix takes the suffix
decision from the writer's extruder registry (`state.extruders.multiple()`),
passes the initial extruder into the startup temperature function, uses it
for single-extruder multi-material and skips the ooze standby adjustment at
startup. Included: startup temperature commands and complete-output parity for
non-BBL multi-nozzle auto-map projects with a custom tool change, and
single-extruder multi-material and ooze-prevention projects whose first
printing filament is not the lowest used id. Deferred: unrelated tool-change
and restart-temperature seams already governed by their own writer paths.
