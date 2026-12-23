# Nozzle diameter of a filament on printers with different nozzles

## Upstream boundary

Pinned OrcaSlicer revision: `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`src/libslic3r/PrintConfig.cpp:148-155`, `nozzle_diameter_for_filament(config, filament_id, is_bbl_printer)`:

1. Start with the one-based filament ID as the extruder ID.
2. Only on a Bambu Lab printer, with more than one nozzle and a filament ID within `1..=filament_map.size()`, replace it with `filament_map[filament_id - 1]`.
3. Return `nozzle_diameter.get_at(extruder - 1)`. An index outside the vector, including the one that filament 0 produces, reads the first nozzle.

Ares used the filament ID as the nozzle index at almost every caller. With a 0.4 mm and a 0.6 mm nozzle this selects the wrong diameter for each filament whose mapped extruder differs from its own ID.

## Rust destination

`crates/ares-core/src/print/nozzle_diameters.rs` owns the one port of the function, `NozzleDiameters::for_filament`. The value borrows the nozzle vector and a filament map, and carries the printer identity.

`BoundedResolvedProjectConfig::nozzle_diameters(filament_map)` builds it. The map is an argument, so each caller states which of the two maps it reads. The printer identity is the existing `project_is_bbl` adapter, resolved once with the project configuration.

This replaces the private copy in `print/object_skirt.rs`, the copy in `project_slice/fill_entities/ironing/areas.rs`, the one in `prepare_infill/combine_infill/process.rs`, and the index lookup in `perimeters/flow.rs::selected_nozzle`.

## Two maps

`Print` has one `filament_map`, but its content changes during `Print::process`.

- **Input map**: the map that `Print::apply` stored. Validation, slicing, walls, infill, ironing and support read it. `Print.cpp:3449-3581` runs these steps for every object before any tool ordering exists.
- **Grouped map**: the result of filament grouping. For a print by layer, `ToolOrdering.cpp:3088` publishes it from the ordering that `Print.cpp:3598-3622` builds. For a print by object, `Print.cpp:3737` writes it back. Both use `Print::update_filament_maps_to_config` (`Print.cpp:4661-4667`). The brim (`Print.cpp:3865`), the skirt (`Print.cpp:3899`) and the G-code export run later and read this map.

Printing by object moves the grouping code, not its position relative to these steps: object geometry still reads the input map and the brim still reads the grouped map.

In Ares the input map is `resolved.applied_filament_map`. The grouped map is `resolved.views.full.project.gcode.filament_map` after `gcode_emit/tool_ordering`. Before that point the same field holds a temporary recommendation and is neither of the two maps.

Tree support reads `Print::brim_flow` while it generates support (`Support/TreeSupport.cpp:1706`, called from `PrintObject::generate_support_material`). At that time the map is still the input map, so this one use of the brim flow differs from the brim itself. It cannot change the output: only interface areas on the first layer without a raft use the value, and `TreeSupport.cpp:2332-2340` makes such areas only above the first object layer.

`LayerRegion::flow` stores nothing; it reads the print config at each call. The seam placer (`GCode.cpp:4498`) and wall-avoiding travel therefore use wall flows of the grouped map, although the walls were made with the input map. Ares records the wall flows with each region layer, so `PreparedPostClassicTraversal::resolve_grouped_wall_flows` resolves them again after filament grouping, and seam placement runs after that step.

## Callers

| Upstream | Ares | Map |
| --- | --- | --- |
| `PrintRegion.cpp:60`, `PrintRegion::flow` | `perimeters/flow.rs`, `perimeters/flow/fill.rs` and their callers: elephant foot compensation, perimeters, fuzzy skin painting, curl estimation, surface detection, vertical shells, bridge over infill, fill parameters, support regions, organic mesh settings; `region_slices/interlocking/mod.rs` | input |
| `PrintRegion.cpp:60` through `GCode.cpp:4348-4356` | `gcode_emit/header.rs`, wall, infill and first layer width comments | grouped |
| `PrintRegion.cpp:60` through `GCode/SeamPlacer.cpp:710,736` | `seam_placement`, corner angle length and wall width of each region; formerly the first nozzle | grouped |
| `PrintRegion.cpp:60` through `GCode/AvoidCrossingPerimeters.cpp:520-559` | `perimeter_spacing` and `external_perimeter_width` in `perimeters/classic/traversal.rs` | grouped |
| `LayerRegion.cpp:65`, `LayerRegion::bridging_flow` | `resolve_overhang_flow`, `resolve_thick_bridge_flow`, `resolve_fill_bridge_flow` | input |
| `Flow.cpp:246`, `support_material_flow` | `perimeters/flow/support.rs` for raft, normal and tree support, and for organic support validation (`Print.cpp:2636`) | input |
| `Flow.cpp:246` through `GCode.cpp:4354` | `gcode_emit/header.rs`, support width comment | grouped |
| `Flow.cpp:253`, `support_transition_flow` | none; upstream declares and defines it but never calls it | - |
| `Flow.cpp:265`, `support_material_1st_layer_flow` | `perimeters/flow/support.rs` | input |
| `Flow.cpp:276`, `support_material_interface_flow` | `perimeters/flow/support.rs`, including `Print.cpp:2637` | input |
| `Print.cpp:2706`, bridge width validation | `print/validate/extrusion_width.rs::bridge_widths` | input |
| `Print.cpp:3085`, `Print::brim_flow` | `gcode_emit/brim.rs`, `belt/brim/mod.rs` | grouped |
| `Print.cpp:3085` through `TreeSupport.cpp:1706` | `support_material/project/tree_input.rs` | input |
| `Print.cpp:3107` through `Print.cpp:5810`, `Print::object_skirt_offset` called from `Print.cpp:920` and `ArrangeJob.cpp:993-1001` | `print/object_skirt.rs`; `print/validate/sequential_clearance.rs`; `plater/arrange_job/object_skirt.rs` | input |
| `Print.cpp:3107` through `Print.cpp:4095`, `Print::_make_skirt` (printed skirt, per-object skirt, draft shield) | `gcode_emit/skirt/generate.rs` | grouped |
| `Print.cpp:3107` through `GCode.cpp:5942`, `GCode::generate_skirt` (printed skirt, per-object skirt, draft shield) | `gcode_emit/skirt.rs`, `gcode_emit/layers/skirt_emit.rs`, `gcode_emit/layers/object_skirt.rs` | grouped |
| `Print.cpp:3107` through `Print.cpp:3046`, `Print::total_bounding_box` | none; upstream wraps it in `#if 0` | - |
| `Fill/Fill.cpp:1109`, locked zag skin and skeleton | `group_fills/params/locked.rs` | input |
| `Fill/Fill.cpp:1843`, ironing | `fill_entities/ironing.rs`, `ironing/areas.rs` | input |
| `PrintObject.cpp:4984-4985`, combined infill | `prepare_infill/combine_infill/process.rs` | input |
| `Support/SupportMaterial.cpp:2244`, sharp tail width | `support_material/project/grid.rs` | input |
| `Support/TreeSupport.cpp:1536`, automatic width of tree support | `tree/non_organic/toolpaths.rs`, through the nozzle of the support flow | input |

## Direct lookups that stay without a map

Upstream reads `nozzle_diameter` with the filament ID, with index 0, or as a minimum or maximum in the following places. Ares must keep the same direct lookup:

- `Slicing.cpp:50-87`, layer height limits, and `Print.cpp:2455-2458,2568,2676`, layer height validation;
- `PerimeterGenerator.cpp:868,1489,2669,3216`; the lower polygon series (`:3216`) must not take the nozzle from the wall flow, which follows the map;
- `PrintRegion.cpp:64-72`, `nozzle_dmr_avg` and `bridging_height_avg`;
- `PrintObject.cpp:332`, polyholes, and `PrintObject.cpp:933`;
- `MultiMaterialSegmentation.cpp:1231`;
- `Support/SupportMaterial.cpp:1307`, `Support/SupportParameters.hpp:195`, `Support/TreeSupport.cpp:754,2176`;
- the maximum nozzle in adaptive and lightning infill, and in the seam placer.

## Included and deferred behavior

Included: the callers in the table, on Bambu Lab printers with several nozzles and on other printers with several nozzles. For one nozzle the function returns the same diameter as before. The printed skirt, per-object skirt and draft shield read the grouped map in `gcode_emit/skirt/generate.rs`; this also fixes printers without a filament map, where the filament ID selects the nozzle directly.

Deferred: none for this function.

Unchanged: filament grouping, the moment at which it runs, flow arithmetic, and the identity adapter.

## Verification

Complete G-code of the pinned OrcaSlicer and of Ares, API and CLI, for an H2C project with a 0.4 mm and a 0.6 mm nozzle. The cases cover sparse and solid infill, percentage widths, reversed nozzles, combined infill, raft, normal, slim and organic support, brim, printed skirt, per-object skirt, draft shield, by-object printing, locked zag, interlocking beams, elephant foot compensation, curled perimeters, ironing, vertical shells, painted fuzzy skin, seams, wall-avoiding travel, and the bridge and organic width validation. The controls use the map `1,2,1,1`, where the filament ID and the mapped extruder select the same diameter, `support_filament = 0` for the skirt, and a printer from another vendor. A belt printer with two nozzles covers the belt brim.
