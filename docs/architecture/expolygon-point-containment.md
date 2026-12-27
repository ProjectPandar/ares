# ExPolygon Point Containment

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/ExPolygon.cpp:115-125` (`ExPolygon::contains`):
  `border_result` defaults to `true`. The point must pass
  `Slic3r::contains(contour, point, true)` and then must not pass
  `Slic3r::contains(hole, point, !border_result)` for any hole. With the
  default, a point on the outline is inside and a point on a hole edge is
  inside; only a point strictly inside a hole is outside.
- `OrcaSlicer/src/libslic3r/Polygon.cpp:735-795` (`point_in_polygon` and
  `contains`): Clipper1 returns `1` inside, `0` outside and `-1` on the edge.
  `contains(polygon, point, false)` treats `-1` as outside.

## Ares Destination Boundary

- `geometry/expolygon.rs`: one `ExPolygon::contains(&Point)` implementing the
  default `border_result = true` rule on top of the existing
  `point_in_polygon` helper.
- Call sites that had private hole-edge-is-outside copies switch to that
  method: `gcode_emit/timelapse_pos/pick.rs` (`TimelapsePosPicker::pick_pos_internal`),
  `brims/ears.rs` (`Brim.cpp:84-96`), `perimeters/classic/counterbore/detector.rs`
  (`BridgeDetector.cpp:139`), `fill_entities/adaptive/body_layout.rs`,
  `gcode_emit/object_mass.rs`, `gcode_emit/motion/path/avoid_crossing/safe_zone.rs`
  (`AvoidCrossingPerimeters.cpp:738-760` `any_expolygon_contains`), and
  `geometry/region_expansion/wave_seeds/aabb.rs` (`RegionExpansion.cpp:206`
  samples boundary expolygons with `ExPolygon::contains`).
- Call sites that already used the same hole-edge-inside rule but kept their
  own point-in-polygon code use the method too: `gcode_emit/wipe_tower/estimate.rs`,
  `support_material/overhangs.rs`, `geometry/support_grid.rs`,
  `fill/concentric_sparse.rs`, `support_material/tree/non_organic/movement.rs`
  and `support_material/tree/non_organic/contacts.rs`.

## Included and Deferred Behavior

- **Included**: a time-lapse position at the average centre of three 20 mm cube
  copies placed at (15,15), (93,215) and (120,125) with clearance radius 68:
  the centre x = 76 lies on the hole edge of the third copy's expanded area.
  Native returns the current centre (`x=76 y=118 safe=true`); treating the hole
  edge as outside made Ares search for another candidate instead.
- **Deferred**: `perimeters/top_wall.rs` deliberately uses the original
  `ExPolygon::contains(point, false)` (`PerimeterGenerator.cpp:648-654`), whose
  outline and hole edges are both outside; it keeps that distinct rule.
