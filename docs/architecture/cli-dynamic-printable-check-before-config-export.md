# Dynamic printable check runs before config export

In Native, `check_filament_printable_after_group` is called from the static
ToolOrdering branch (`ToolOrdering.cpp:3094-3095`, only for BBL printers). The
dynamic grouping branch skips this check. When the static check fails, it
throws before G-code config export reaches `GCode::append_full_config`
(`GCode.cpp:8275-8298`), so a malformed flush-matrix size does not mask the
printable-refusal error.

A separate detail on the same path: `filament_map` can contain `0` for an
unassigned filament after dynamic grouping. Native's `ConfigOptionVector::get_at`
(`Config.hpp:676-682`) returns the first value for an out-of-range index, so
variant materialization uses physical extruder 0 rather than erroring.

Ares validated the matrix while rebuilding the grouping config block before
running the printable check, and rejected zero map entries with
`invalid Orca option filament_map` (export exit 243). Run the printable check
before the config-block write, skip it when a dynamic order exists, and
resolve out-of-range/zero physical map entries with the first variant as
`get_at` does.
