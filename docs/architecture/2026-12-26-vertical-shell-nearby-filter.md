# Vertical-Shell Tiny-Drop Filtering Against Nearby Internal Polygons (`PrintObject.cpp:2958-2995`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:2958-2995` (`PrintObject::discover_vertical_shells`):
  ```cpp
  if (idx_layer > 0 && idx_layer + 1 < m_layers.size())
      object_volume = to_polygons(intersection_ex_by_piece(m_layers[idx_layer - 1]->lslices, to_polygons(m_layers[idx_layer + 1]->lslices)));
  internal_volume = closing(polygonsInternal, SCALED_EPSILON);

  std::vector<BoundingBox> internal_bboxes;
  internal_bboxes.reserve(internal_volume.size());
  for (const Polygon &poly : internal_volume)
      internal_bboxes.emplace_back(get_extents(poly));
  regularized_shell.erase(std::remove_if(regularized_shell.begin(), regularized_shell.end(),
      [&internal_volume, &internal_bboxes, &min_perimeter_infill_spacing, &object_volume](const ExPolygon &p) {
          const bool small = p.area() < min_perimeter_infill_spacing * scaled(1.5) ||
              (p.area() < min_perimeter_infill_spacing * scaled(8.0) &&
               diff(to_polygons(p),
                    ClipperUtils::clip_clipper_polygons_with_subject_bbox(
                        object_volume, get_extents(p).inflated(SCALED_EPSILON))).empty());
          if (!small)
              return false;
          const Polygons    expanded = expand(to_polygons(p), min_perimeter_infill_spacing);
          const BoundingBox bbox     = get_extents(expanded);
          Polygons          nearby;
          for (size_t i = 0; i < internal_volume.size(); ++i)
              if (internal_bboxes[i].overlap(bbox))
                  nearby.emplace_back(internal_volume[i]);
          return diff(nearby, expanded).size() >= nearby.size();
      }), regularized_shell.end());
  ```
- Filtering tiny drops against only `nearby` polygons whose bounding box overlaps `get_extents(expanded)` avoids letting unrelated polygons elsewhere on the layer merge or change contour counts during `diff(internal_volume, expanded)`, which otherwise makes `diff(...).size() >= internal_volume.size()` falsely keep tiny drops that upstream discards.
- Clipping `object_volume` to `get_extents(p).inflated(SCALED_EPSILON)` and building `object_volume` via `to_polygons(intersection_ex(...))` matches upstream's in-model check.

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/prepare_infill/vertical_shell_filtering/filter.rs`:
  - Build `object_volume` via `intersection_ex_polygons` flattened to `Vec<Polygon>`, and clip it with `clip_clipper_polygons_with_subject_bbox(volume, candidate_bbox.inflated(scaled_epsilon))` before `difference_polygons_paths`.
  - Precompute per-polygon bounding boxes alongside `internal_volume` and filter `nearby` overlapping `BoundingBox::from_polygons(&expanded)` before evaluating `difference_polygons_paths(&nearby, &expanded).len() >= nearby.len()`.

## Included
- Per-polygon bounding-box precomputation on `internal_volume` and `nearby`-only difference count test.
- Subject-bbox clipping of `object_volume` padded by `SCALED_EPSILON` and `intersection_ex_polygons` construction.

## Deferred
- Multi-tile parallel tiling inside `intersection_ex_by_piece` for layers with more than 32 subject `ExPolygon`s.
