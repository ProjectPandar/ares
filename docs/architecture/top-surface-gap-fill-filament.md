# Gap fills take the filament of the surface they fill

Status: implemented (`gcode_emit/layers/tool_buckets/object.rs`).

`LayerTools::extruder` (`OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:167-178`)
chooses one filament per fill collection using `region_filament`
(`ToolOrdering.cpp:144-164`). When the collection contains solid infill, the
role loop ignores `erGapFill`, so a top-surface collection with interspersed
gap fills takes `top_surface_filament_id`; a sparse collection takes
`sparse_infill_filament_id`; walls and standalone gap fills take the outer wall
filament. `GCode::process_layers` (`GCode.cpp:7179`) assigns the collection to
that extruder before its entities are flattened.

Ares flattened the collection earlier into `IslandPrintEntity::Fill` entries.
`tool_buckets/object.rs` then chose a filament for each entry with
`entity_kind`: `ExtrusionRole::GapFill` is not `is_infill()`, so the flattened
gap fills fell through to `outer_wall_filament_id`. On the
`validation/exclude-outline-identity.3mf` witness with
`top_surface_pattern=archimedeanchords`, the top-surface collection holds both
top paths (role 6) and residual gap paths (role 11). Native printed all of them
under T1 (top surface filament); Ares switched to T0 after the top paths and
printed the gap fills with the outer-wall / sparse pass, which also separated
them into a different chain pass.

`split` now precomputes each source collection's `(role, has_infill,
has_solid_infill)` with the same gap-ignoring accumulation as
`fill_collection_usage` (`ToolOrdering.cpp:146-158`), keyed by
`(region, collection)`, and selects the filament from that collection usage.
Standalone `Thin` gap fills keep their own gap role and therefore still select
the outer wall filament.
