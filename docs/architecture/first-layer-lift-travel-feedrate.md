# Lift-branch travel speed uses first-layer travel speed

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCodeWriter.cpp`:

- `:58-62`: `point_on_first_layer` returns the active point test (belt printers, installed by `GCode.cpp:3483`) or `m_is_first_layer` on Cartesian printers.
- `:992-999`: `GCodeWriter::travel_to_xyz` computes `travel_speed` using `initial_layer_travel_speed` when `point_on_first_layer` is true, and `travel_speed` otherwise. On non-belt printers `final_travel_speed` is the raw configured `travel_speed`, while on pointwise/belt printers it is `travel_speed`.
- `:1000-1093`: the `abs(m_to_lift) > EPSILON` lift branch emits its lift/slope/spiral and travel moves using `travel_speed`.
- `:1115-1129`: the cancel-lift/no-lift final branch emits its XYZ/XY+Z move using `final_travel_speed`.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs::origin_feedrate` (`:262-267`) and `emit_origin_leg` (`:270-330`) model the origin travel through `travel_to_xyz` for sequential/by-object transitions after retraction or timelapse clears the writer position. Pass whether this leg consumed a pending lift (`destination_z.is_some()`) into `origin_feedrate`: on a belt, keep `pointwise_travel_feedrate`; on non-belt printers, use `state.travel_feedrate` (which tracks `m_is_first_layer`) in the lift branch and the raw `state.options.travel_feedrate` in the no-lift branch.

## Included and deferred

Included: origin-travel lift and no-lift branches, including `initial_layer_travel_speed` above or below `travel_speed`, and timelapse-cleared positions on the first layer.

Deferred: the ordinary start-travel approach path (`motion/path/start_travel`) which already uses `final_travel_feedrate`; belt pointwise band selection (`belt_bands.rs`); the multi-leg origin detour loop beyond the first lift/no-lift leg.
