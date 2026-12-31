# Filament grouping refusal order

Native `ToolOrdering::get_recommended_filament_maps` builds the filament group
context and resolves the physical nozzle list before it reaches the
`FilamentGroup` match solver (`ToolOrdering.cpp:1640-1644` throws "No valid
nozzle found" before `FilamentGroup.cpp:1112-1127` throws "Empty ams filament
in For-Match mode"). The flush-volume-matrix size check belongs to G-code
config export (`GCode.cpp:8275-8298`) and therefore runs after grouping.
Ares previously checked the matrix size while writing the plate config block
inside `state.prepare` (before g-code scheduling/grouping), and checked empty
AMS before the nozzle inventory. Both preempted Native's earlier grouping
messages.

The fix keeps final matrix-size verification at the export/config-block
stage: the early placeholder config block is written without rejecting a
malformed flush matrix, the final export validates the matrix before writing
the config block, and `export_config::build` validates before reusing a saved
base block. Grouping matrix reads are bounds-safe, and nozzle-list availability
is checked before the empty-AMS check. The initial grouping-context
matrix-length guard remains only for its grouping-stage role; the ordering of
actual refusals now follows Native.
