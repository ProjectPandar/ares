# By-object printable check after grouping

In `Print::process` a by-object print with several objects decides grouping
through `ToolOrdering::get_recommended_filament_maps` and publishes the maps
without calling `check_filament_printable_after_group` (`Print.cpp:3705-3744`).
That printable check belongs to the static `ToolOrdering` branch used for
non-by-object prints and single-object by-object prints (`ToolOrdering.cpp:3063-3095`).

Ares's grouping pass (`recommend/group_pass.rs`) runs the check whenever maps
are written back. For a multi-object by-object print it must skip the check
while still publishing the maps; otherwise a valid print that Native slices can
fail with `Grouping error: ... cannot be placed in the ... nozzle`.
