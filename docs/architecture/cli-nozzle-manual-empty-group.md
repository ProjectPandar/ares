# Nozzle Manual with an empty group result

Native's `get_recommended_filament_maps` Nozzle Manual branch
(`ToolOrdering.cpp:1778-1793`) returns an empty grouping when the
`filament_volume_map`/`filament_nozzle_map` sizes do not match the filament
count or the nozzle result cannot be created. Later, in the multi-nozzle
`reorder_extruders_for_minimum_flush_volume` statistics pass
(`ToolOrdering.cpp:3178-3207`), Native still calls
`get_recommended_filament_maps(..., fmmAutoForFlush, ...)`; if that context
has no usable nozzles it throws "No valid nozzle found" before G-code export.
When the auto context succeeds, Native's machine-start template still sees the
config maps, but the first layer's `update_layer_related_config`
(`GCode.cpp:6733-6734`) replaces `filament_map` with the empty map from the
empty grouping result, so the first `change_filament_gcode` fails with
"Indexing an empty vector variable".

Ares previously skipped the auto-context validation and injected the empty
published maps into placeholders already for machine start, producing a
different error (or slicing successfully). Ares now validates the automatic
nozzle inventory when the manual group is empty, and applies published
Nozzle Manual maps to template placeholders only after machine start
(`PlaceholderCache::activate_layers`), matching both error paths.
