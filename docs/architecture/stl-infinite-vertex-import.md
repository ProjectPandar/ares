# STL Infinite Vertices on Import

## Upstream Source Boundary

- `deps_src/admesh/stlinit.cpp:297-310` (`stl_read`): a binary facet is skipped only when one of its vertices is NaN. Infinite coordinates are stored and passed to repair and statistics.
- `libslic3r/TriangleMesh.cpp:95-195` (`trianglemesh_repair_on_import`) and `libslic3r/TriangleMesh.cpp:1479-1495` (`its_volume`): the stored infinite coordinates take the normal admesh repair and volume path; `--info` (`Model.cpp:2564-2603`) prints the resulting values.

## Rust Destination Boundary

- `crates/ares-core/src/stl.rs`: keep `LoadedStl` coordinates as parsed; the NaN-facet placeholder path in `parse_binary` (`stlinit.cpp:297-310`) stays, with no non-finite post-load refusal.
- `crates/ares-core/src/project/domain/multipart.rs`, `crates/ares-core/src/project/export/geometry/load.rs`, `crates/ares-core/src/project/export_stl/geometry.rs`: turn imported STL geometry into model geometry without rejecting infinite vertices.
- `crates/ares-core/src/slice_error.rs`, `crates/ares-core/src/slice_error/display.rs`, `crates/ares-cli/src/failure/mapping.rs`: remove the `NonFiniteStlGeometry` refusal variant once no import path raises it.
- `crates/ares-core/src/project/export_stl/helpers.rs` (`write_binary`): write non-finite STL components instead of refusing them, matching `TriangleMesh::write_binary`.
- `crates/ares-core/src/options/config_types/scalar.rs` (`format_number_precision`): spell signed non-finite values as `nan` / `-nan` / `inf` / `-inf` so `--export-3mf` XML matches Native.
- `crates/ares-core/src/project/domain/mesh.rs` (`on_bed_transform`): compute minimum Z with `ModelObject::update_min_max_z`'s row-dot and `<` comparison so NaN comparisons leave `DBL_MAX`, reproducing Native's `--export-3mf` item transform for the infinite-vertex STL.

## Included Behavior

- Binary STL with an infinite vertex loads and reaches the same `--info`, `--slice`, `--export-stl` and `--export-3mf` outcomes as Native; slice routes report the same No-objects-in-volume refusal (206) and pair routes treat the input as loadable.

## Deferred Adjacent Behavior

- NaN facets still take the zero-facet placeholder path from `stlinit.cpp:297-310`.
