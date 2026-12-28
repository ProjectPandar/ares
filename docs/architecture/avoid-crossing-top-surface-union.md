# AvoidCrossingPerimeters Insets the United Top Surface Set

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:1138-1152`
  (`get_boundary`): collects every top surface expolygon of the layer, calls
  `union_ex(top_layer_polygons)` once, and subtracts
  `offset_ex(top_layer_polygons, -1.2 * perimeter_offset)` from the layer
  boundary. Touching top surfaces of adjacent regions therefore join before the
  inward miter offset, so no gap remains where they meet.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/avoid_crossing/boundary.rs`:
  `Boundary::build_with_spacing` must union `geometry.top_surfaces` first and
  offset the resulting expolygons, matching the upstream order.

## Included and Deferred Behavior

- **Included**: `bbl-eager-enforce/all-surfaces.3mf` with
  `reduce_crossing_wall=1` routes through the united top-surface inset instead of
  threading the gap between touching regions.
- **Deferred**: the other AvoidCrossingPerimeters differences
  (`get_perimeter_spacing`, `init_layer`, `any_expolygon_contains`, external/skirt
  routing) remain tracked separately.
