# Non-Finite Numbers in `--info`

## Upstream Source Boundary

- `libslic3r/Model.cpp:2564-2603` (`ModelObject::print_info`): sets `cout << fixed` and streams every `BoundingBoxf3` coordinate, size, and `mesh.volume()` through `std::ostream`.
- `libslic3r/TriangleMesh.cpp:1479-1495` (`its_volume`) can produce a negative NaN on x86-64 when the signed volume calculation overflows; `std::ostream` prints that sign as `-nan`, positive NaN as `nan`, and infinities as `inf` / `-inf`.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/print_info.rs` (`raw_mesh_print_info_text`):
  - the fixed-six-decimal fields `size_*`, `min_*`, `max_*`, and `volume` format non-finite values with the sign-preserving `nan` / `-nan` / `inf` / `-inf` spelling instead of Rust's `NaN`;
  - bounds follow `TriangleMesh.hpp:392-405` (`cwiseMin`/`cwiseMax` from the first vertex, keeping NaN) instead of Rust's NaN-ignoring `f64::min`/`f64::max`;
  - `--info` prints the same statistics for collapsed/degenerate facets instead of refusing before computing them.

## Included Behavior

- `--info` output for STL inputs whose coordinates or computed volume are non-finite matches Native byte for byte, including the `huge_vertex` negative-NaN volume and the infinite-vertex bounds.

## Deferred Adjacent Behavior

- Integer statistics (`number_of_facets`, `open_edges`, `number_of_parts`) remain unchanged.
