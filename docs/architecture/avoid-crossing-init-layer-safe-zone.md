# AvoidCrossingPerimeters init_layer Safe Zone and Scaled Spacing

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:1324-1327`
  (`AvoidCrossingPerimeters::init_layer`): for each coefficient in
  `{0.6f, 0.5f, 0.45f}`, offset `layer.lslices` by
  `-get_external_perimeter_width(layer) * coeff` with the float delta
  untruncated; keep the first non-empty result as `m_lslices_offset`.
- `AvoidCrossingPerimeters.cpp:1330-1346`: each `m_lslices_offset` polygon
  contributes an `ExPolygon` bounding box; the layer grid stores its bbox from
  `get_extents(layer.lslices)` offset by `SCALED_EPSILON` and creates the grid
  over `m_lslices_offset` at `coord_t(scale_(1.))` (1 mm cells, merged with
  the grid's own 16-unit padding).
- `AvoidCrossingPerimeters.cpp:738-760` (`any_expolygon_contains`): returns
  false when either endpoint is outside the layer grid bbox; visits the cells
  crossed by the travel segment and returns false when any stored edge
  intersects the segment (`Geometry.hpp::segments_intersect`, endpoint touch
  included); otherwise returns true on the first polygon whose bbox contains
  both endpoints and whose `ExPolygon::contains(travel.a)` succeeds (default
  `border_result = true`, so a start on a hole edge is inside).
- `AvoidCrossingPerimeters.cpp:531-551` (`get_perimeter_spacing_external`):
  one running `float` sum over all objects and their non-empty layer regions
  in processing order, divided once by the total region count.
- `AvoidCrossingPerimeters.cpp:1137-1189` (`get_boundary_external`): consumes
  the already scaled spacing float directly.

## Ares Destination Boundary

- `project_slice/gcode_emit/motion/path/avoid_crossing/safe_zone.rs`: builds
  the inset safe zone with `offset_expolygons` taking the unscaled float
  `-(external_perimeter_width * coeff)`, stores the per-polygon bounding boxes
  and an `EdgeGrid` with initial bbox `layer.lslices` extents inflated by
  `SCALED_EPSILON` (100 units), and implements `SafeZone::contains` with the
  grid bbox/cell visit and shared `ExPolygon::contains` rule. The `scale`
  parameter is removed from `build`; the fixed normal scale makes the grid
  resolution 1 mm (`1_000_000` units).
- `motion/path/avoid_crossing.rs`: the safe zone is optional (empty only when
  all three offsets are empty); internal routing is skipped when the safe zone
  contains the travel, matching the `!m_lslices_offset.empty()` gate.
- `perimeters/classic/traversal.rs` and `layers/group.rs`:
  `perimeter_spacing_sum_count` accepts the running scaled `f32` sum so the
  external average adds every region in object order; `group::spacing` returns
  scaled `f32`.
- `layers/*`, `motion/state.rs`, `motion/path/avoid_crossing.rs`: carry
  `chunk_perimeter_spacing`/`chunk_spacing`/`build_external` spacing as
  scaled `f32`; `boundary.rs::build_external` no longer casts from `f64`.
- `motion/options.rs` and `motion/options/build/fields/assemble.rs`: remove the
  unused `crossing_boundary_inset` field.

## Included and Deferred Behavior

- **Included**: belt negative-volume projects with
  `--reduce-crossing-wall=1` (`ir3-v2-negative-volume.3mf`,
  `ir3-v2-two-negative-volumes.3mf`) now match Native for the first differing
  travel lines.
- **Deferred**: the second-seed-sweep rows 301, 306, 891/892/894/897/899 and
  261 remain open with their separately reported causes.
