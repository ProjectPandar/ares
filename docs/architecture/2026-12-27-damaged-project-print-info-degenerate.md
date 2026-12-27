# Damaged Project Print Info Keeps Degenerate Facets

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Model.cpp:2564-2603`: `ModelObject::print_info` prints bounds, facet count, manifold/open-edge stats, repaired-error lines and volume; it never rejects a mesh containing zero-area facets.
- `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:61-70,1479-1498`: stats count degenerate facets in `repaired_errors` and keep computing the remaining values.

## Rust Destination

- `crates/ares-core/src/project/domain/print_info.rs`: delete the defensive rejection that returned `degenerate facet: import repair statistics are unavailable for this domain` when any triangle has equal corner points; let `mesh_stats` print the same fields as Native.

## Included Behavior

- Saved projects whose object model has a duplicated vertex (degenerate facet) still answer `--info` with Native's bounds, facet count, manifold and parts lines.
- Duplicate-vertex and collapsed-coordinate mesh outputs match Native byte for byte.

## Deferred Behavior

- STL repair/export zero-area handling remains on its existing repair path.
