# Non-finite 3MF component transforms

## Upstream source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `src/libslic3r/Format/bbs_3mf.cpp:5376`: component transforms are
  composed as `comp_transformation * volume->get_transformation()`; with a
  non-finite input Eigen propagates NaN/Inf instead of rejecting the
  project.
- `src/libslic3r/Format/bbs_3mf.cpp:5353-5383` and `:5455-5460`: mesh
  transforms and saved part metadata keep the composed transform. 2.5.5 also
  writes the `init_shift` through the component offset as
  `comp_transformatino.get_matrix_no_offset() * shift` (`:5382`), the same
  rule as `Transform3d::translated` (`project/transform.rs:121`), which
  computes `local = linear * translation` and then pretranslates (same rule,
  other wording); Ares `project/domain/shared_mesh.rs:106` follows it.
- `src/libslic3r/Model.cpp:2585-2586`: mesh print-info bounds derive from
  the first vertex and min/max comparisons, so NaN stays NaN rather than
  becoming an infinity sentinel.
- `src/libslic3r/Model.cpp:1816-1826`: instance convex-hull bounds use the
  same first-vertex min/max behavior.
- `src/libslic3r/Format/bbs_3mf.cpp:5168-5173` cover metadata and
  `src/OrcaSlicer.cpp:7075-7109` validation behavior remain unchanged.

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
