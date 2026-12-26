# Internal-Region Retraction Subject-BBox Pre-Clip (`RetractWhenCrossingPerimeters.cpp:41-59`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/GCode/RetractWhenCrossingPerimeters.cpp:41-59` (`RetractWhenCrossingPerimeters::travel_inside_internal_regions`):
  ```cpp
  BoundingBox           bbox_travel = get_extents(travel);
  AABBTree::BoundingBox bbox_travel_eigen{ bbox_travel.min, bbox_travel.max };
  int result = -1;
  bbox_travel.offset(SCALED_EPSILON);
  AABBTreeIndirect::traverse(m_aabbtree_internal_islands,
      [&bbox_travel_eigen](const AABBTree::Node &node) {
          return bbox_travel_eigen.intersects(node.bbox);
      },
      [&travel, &bbox_travel, &result, &islands = m_internal_islands](const AABBTree::Node &node) {
          Polygons clipped = ClipperUtils::clip_clipper_polygons_with_subject_bbox(*islands[node.idx], bbox_travel);
          if (diff_pl(travel, clipped).empty()) {
              result = int(node.idx);
              return false;
          }
          return true;
      });
  return result != -1;
  ```
- When an open horizontal travel lies collinearly on a horizontal boundary edge of an internal slice polygon (for example, a shared boundary between two modifier regions), `ClipperUtils::clip_clipper_polygons_with_subject_bbox` drops distant arms outside `bbox_travel` (padded by `SCALED_EPSILON = 100`). That can convert an intermediate horizontal edge into a Clipper2 local minimum at the travel scanline, changing Clipper2's open-path boundary tie-break (`diff_pl` non-empty -> retract instead of empty -> skip retraction).
- In contrast, `ExPolygon::contains(const Polyline&)` (`OrcaSlicer/src/libslic3r/ExPolygon.cpp:87-96`), used for support-island containment (`GCode.cpp:10811,10816`), calls `diff_pl(polyline, *this).empty()` directly without subject-bbox pre-clipping.

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/retraction/containment.rs`:
  - Keep the cached exact-integer BVH + Y-slab fast path (`fast_polyline_decision`) unchanged for strictly interior and strictly exterior polylines (> 8 scaled units from every boundary edge), where dropping vertices outside `bbox_travel.inflated(SCALED_EPSILON)` cannot alter containment.
  - On the near-boundary Clipper2 fallback for `inside_internal_surfaces` only, pre-clip the candidate `ExPolygon` via `clip_clipper_expolygons_with_subject_bbox(std::slice::from_ref(clip), bbox_travel.inflated(scaled_epsilon))` and evaluate `difference_open_polylines(std::slice::from_ref(travel), &clipped)?.is_empty()`.
  - Leave `inside_support_areas` on the unclipped `open_polyline_inside_expolygon` fallback to match `ExPolygon::contains`.

## Included
- Subject-bbox pre-clipping padded by `SCALED_EPSILON` on near-boundary internal-surface containment checks in `inside_internal_surfaces`.
- Preserving unclipped `ExPolygon::contains` semantics for `inside_support_areas`.

## Deferred
- Replacing the cached linear island scan in `ContainmentCache` with an AABB tree over island bounding boxes (boolean disjunction over islands is order-independent).
