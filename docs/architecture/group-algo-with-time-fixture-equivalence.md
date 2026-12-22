# `group_algo_with_time` is inert in the 2.5.0 CLI grouping context

## Verified condition

Twenty-two checked-in parity fixture archives embed
`"group_algo_with_time": "1"` in `Metadata/project_settings.config`
(filament-group-flush-context/geometry/mechanisms/nozzle-stats/restriction-pairs/unused,
preheat-normal-move-durations,
validation/print-bed-two-plates-skip-points-off), and five authoring JSON
files contain the same value. Upstream `ToolOrdering.cpp:1604` reads the
option into `context.speed_info.group_with_time`, but the same builder
records the Orca deviation at `ToolOrdering.cpp:1531-1532`: there is no
`print->get_filament_print_time()`, so `speed_info.filament_print_time`
remains empty (`FilamentGroup.hpp:106-113`). `FilamentGroup.cpp:206-212`
only evaluates `TimeEvaluator` when `group_with_time` is true, and
`FilamentGroup.cpp:675-685` sums that empty table to zero; the TPU branch's
`filament_print_time[used][j]` accesses at `FilamentGroup.cpp:1338-1344`
default-insert zero. The dynamic planning branches also force
`group_with_time = false` (`ToolOrdering.cpp:3035,3180`). Therefore
`group_algo_with_time=1` cannot change any fixture output in the 2.5.0 CLI:
Native's cost is identical to `0`, and Ares's static grouping context
(`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context.rs`)
does not read the key. This is hidden equivalence, not a missing active
consumer; the existing ARD's prohibition on inventing a print-time table
(`2026-11-06-beta-filament-group-flush-auto-map-ard.md`) still holds.

## When the key matters

The flag becomes observable only when a caller populates
`speed_info.filament_print_time` with per-filament, per-extruder time
estimates (the upstream `Print::get_filament_print_time()` integration used
by GUI or print-time estimation, which this CLI path does not wire), on a
grouping path that does not force `group_with_time = false`. Then
`group_with_time = true` adds `TimeEvaluator::get_estimated_time` to the
candidate score (`FilamentGroup.cpp:206-212`) and supplies the TPU
assignment matrix (`FilamentGroup.cpp:1338-1344`). Until such a producer is
admitted, reading `group_algo_with_time` is observationally unnecessary;
if a future slice wires print-time estimates, this condition must be
implemented with the upstream scoring path rather than approximated.
