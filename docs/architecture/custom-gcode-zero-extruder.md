# Zero-extruder custom G-code events

Upstream accepts `ColorChange` and `ToolChange` custom G-code entries whose
`extruder` is zero. `ToolOrdering::assign_custom_gcodes`
(`ToolOrdering.cpp:3317`) short-circuits `ColorChange` when the runtime mode is
`SingleExtruder`, and otherwise indexes from `extruder - 1`.
`Print::append_tool_change_extruders` (`Print.cpp:786-795`) wraps zero to the
unsigned sentinel in `Print::extruders()`.

Ares now keeps those entries instead of refusing the project. The custom-gcode
application path treats zero-extruder color changes as not applied when the
runtime mode is not single-extruder instead of indexing an underflowed slot,
and adaptive pressure-advance validation walks only the used columns so the
wrapped ToolChange sentinel cannot cause a 2^32-column scan. All other uses
already read filament arrays through `get_at`/first-value fallback, matching
the upstream 32-bit wrap behavior without panic.
