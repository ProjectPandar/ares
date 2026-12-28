# Clip `no_overlap_expolygons` to Subject Bounding Box Before Safety-Offset Intersection (`Fill.cpp:1491-1495`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/Fill/Fill.cpp:1491-1495` (`Layer::make_fills`):
  ```cpp
  BoundingBox no_overlap_bbox = get_extents(expoly);
  no_overlap_bbox.offset(SCALED_EPSILON);
  f->no_overlap_expolygons = intersection_ex(
      ClipperUtils::clip_clipper_polygons_with_subject_bbox(surface_fill.no_overlap_expolygons, no_overlap_bbox),
      ExPolygons() = {expoly}, ApplySafetyOffset::Yes);
  ```
- Before intersecting the layer-wide `surface_fill.no_overlap_expolygons` against a single `expoly` with `ApplySafetyOffset::Yes`, upstream clips `no_overlap_expolygons` to `get_extents(expoly)` expanded by `SCALED_EPSILON` (`scale_(1e-4)` = 100 units at normal scale).
- Passing the entire unclipped `no_overlap_expolygons` slice to Clipper2 changes the scanline edge set and can alter clipping output near collinear or coincident boundaries, producing slightly different `FillConcentricInternal` domains and residual gap-fill domains.

## Rust Destination Boundary
- `crates/ares-core/src/geometry/clipper/boolean_ex.rs` and `crates/ares-core/src/geometry.rs`: expose `intersection_polygons_ex_with_safety_offset(subject: &[Polygon], clip: &[ExPolygon])` matching `ClipperUtils.cpp:884`.
- `crates/ares-core/src/project_slice/fill_entities/concentric.rs`: replace the custom 32-unit AABB precheck + unclipped `intersection_ex_with_safety_offset` with `BoundingBox::from_expolygon`, `bounds.offset(SCALED_EPSILON)`, `clip_clipper_expolygons_with_subject_bbox`, and `intersection_polygons_ex_with_safety_offset`.
- `crates/ares-core/src/project_slice/fill_entities/gap_residual.rs`: reuse the same `Fill.cpp:1491-1495` helper when computing the residual gap-fill domain.

## Included
- Subject-bbox clipping of `no_overlap_expolygons` padded by `SCALED_EPSILON` (`scale.checked_scale(1e-4)`) prior to safety-offset intersection for both `FillConcentricInternal` and residual gap fill.

## Deferred
- None; `Fill.cpp:1491-1495` is the single upstream site computing `f->no_overlap_expolygons`.
