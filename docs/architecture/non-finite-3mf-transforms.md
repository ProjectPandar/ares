# Non-finite 3MF component transforms

## Upstream source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Format/bbs_3mf.cpp:5368`: component transforms are
  composed as `comp_transformation * volume->get_transformation()`; with a
  non-finite input Eigen propagates NaN/Inf instead of rejecting the
  project.
- `src/libslic3r/Format/bbs_3mf.cpp:5346-5375` and `:5446-5451`: mesh
  transforms and saved part metadata keep the composed transform.
- `src/libslic3r/Model.cpp:2572-2573`: mesh print-info bounds derive from
  the first vertex and min/max comparisons, so NaN stays NaN rather than
  becoming an infinity sentinel.
- `src/libslic3r/Model.cpp:1803-1813`: instance convex-hull bounds use the
  same first-vertex min/max behavior.
- `src/libslic3r/Format/bbs_3mf.cpp:5160-5165` cover metadata and
  `src/OrcaSlicer.cpp:7009-7043` validation behavior remain unchanged.

## Ares destination boundary

- `project/transform.rs::Transform3d::parse_row_major` accepts non-finite
  tokens.
- `project/domain/print_info.rs` keeps NaN propagation in `mesh_stats` and
  formats signed NaN as `nan` / `-nan`.
- `project/export/geometry/saved_part.rs::native_transform` reproduces the
  Eigen identity composition for non-finite transforms.
- `project/export_stl/geometry/mesh.rs` and
  `project_slice/state/print_volume/bounds.rs` seed bounds from the first
  vertex; `project/export_stl/helpers.rs` writes non-finite components
  rather than refusing.

## Included and deferred

Included: NaN/Inf component transforms never crash or hang, and `--info`,
`--export-stl`, and sliced/unsliced export match native output/refusals.
Deferred: undefined-behavior cases retain the existing refusal.
