# Seeded per-object first layer and print-sequence ranges

In Native, a per-object `ToolOrdering` is seeded with the last extruder of
the preceding object (`GCode.cpp:3627-3641`). In
`reorder_extruders_for_minimum_flush_volume`, only an **unseeded** first layer
returns the first-layer filament order before checking
`other_layers_print_sequence` (`ToolOrdering.cpp:2981-2991`); a seeded first
layer goes through the range lookup at `:2992-2998` and only applies cyclic
ordering when `toolchange_cyclic_first_layer` is enabled (`:3000-3010`).
Ares skipped the range lookup whenever layer index 0 was seeded, so a
by-object print whose sequence range includes layer 1 (for example
`other_layers_print_sequence=1,5,3,2,1`, `filament_map_mode=Manual`,
`outer_wall_filament_id=1` on `x2d_pla_other_layers_ascending_custom_order`)
ordered later objects differently from Native.

Ares now treats only an unseeded layer 0 as the early-return case and runs
the normal range/cyclic selection for seeded layer 0.
