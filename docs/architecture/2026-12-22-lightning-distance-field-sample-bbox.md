# Lightning distance field sample bounding box

## Upstream change

OrcaSlicer v2.5.0 commit `4b3e4194f` ("Fix lightning infill hang when an overhang
sample lands past the infill (#17066)", fixes #17051, cherry-pick `7ac46c9a6`)
changes `src/libslic3r/Fill/Lightning/DistanceField.cpp`:

- `DistanceField.cpp:85-88`: after sampling each overhang expolygon, merge every
  sampled `UnsupportedCell::loc` into `m_unsupported_points_bbox`, removing the
  constructor assertion that every sample already lies inside the box.
- `DistanceField.cpp:99`: initialize `m_unsupported_points_grid` through
  `to_grid_point`, which anchors grid coordinates on the merged box.
- `DistanceField.cpp:129-136`: `update` clips its candidate grid to
  `m_unsupported_points_bbox`.
- `DistanceField.cpp:241`: `from_grid_point` converts back using the merged
  box minimum.

The sampled overhang is first opened (`offset2_ex(union_ex(overhang), -cs/2,
cs/2)`); a sample can fall just outside the infill outline box, and
`generateNewTrees()` never terminates unless `update()` can erase every sample,
which only visits cells clipped to `m_unsupported_points_bbox`.

## Ares port

Destination: `crates/ares-core/src/fill/lightning/distance_field.rs`.

Before this change `DistanceField::new` built `UnsupportedPointsGrid` and stored
`unsupported_points_bbox` from `current_outlines_bbox` alone, so
`to_grid_point`, `from_grid_point`, and the clip in `update` all used the
unmerged outline box. The port copies the upstream sequence: start with
`current_outlines_bbox`, merge every sampled `cell.loc` after the sampling loop
and before the stable sort, and use that box for grid initialization, `update`
clipping, `from_grid_point`, and the stored field.

## Observable-effect note

No Native fixture is added for this change. In Ares, `overhang_per_layer` is
built by `generate_initial_internal_overhangs` as
`difference(offset_paths(infill_here, -wall_supporting_radius), infill_above)`,
so the overhang (and the opened overhang sampled here) is inside the current
outlines box; the existing lightning fixtures (`lightning-initial-overhang-join`
control/positive, `lightning_initial_overhang_polygons`, and the
`lightning_smoothing` witnesses) stay inside it as well. A sample can only leave
the box through the opening's sub-cell rounding at an outline boundary, and the
upstream symptom is then unbounded tree growth rather than different slice
bytes. Byte output for every non-outside sample is unchanged, so this is a
cited 1:1 port verified by the existing lightning fixtures in both lanes.
