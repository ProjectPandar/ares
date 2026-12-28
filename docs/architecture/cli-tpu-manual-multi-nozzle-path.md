# TPU keeps the manual multi-nozzle grouping path

`get_recommended_filament_maps` dispatches manual multi-nozzle printers to
`calc_filament_group_for_manual_multi_nozzle` before the TPU-only
single-nozzle split (`ToolOrdering.cpp:1824-1841`), and in by-object mode
Print.cpp calls that same static grouping to validate the user's map
(`Print.cpp:3715-3743`; deviation throws `Group error in manual mode` at
`ToolOrdering.cpp:1864-1873`).

Ares's `check_scope` treated TPU as outside the grouping solver even when the
printer had multiple nozzles in Manual mode, which skipped the manual
grouping and its map deviation check. Row errors disappeared and Native's
`Group error in manual mode` refusal was lost. Let Manual mode with multiple
nozzles use the manual grouping path even when a used filament is TPU.
