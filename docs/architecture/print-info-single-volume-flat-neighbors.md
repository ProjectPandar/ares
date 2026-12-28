# One stats volume and flat face neighbours for `--info`

Upstream boundary: `TriangleMesh::fill_initial_stats` (`TriangleMesh.cpp:61-70`)
computes `its_volume(its)` once, stores it in `TriangleMeshStats::volume`, and
builds face neighbours with `its_face_neighbors` (`TriangleMesh.cpp:1615-1617`)
over `create_face_neighbors_index(ex_seq, its)` (`MeshSplitImpl.hpp:233-272`)
using the flat `VertexFaceIndex` CSR (`TriangleMesh.cpp:1590-1623`);
`TriangleMesh::volume()` (`TriangleMesh.cpp:225-230`) returns the cached value.

Ares destination boundary (`project/domain/print_info.rs`):
- `raw_mesh_print_info_text` keeps `stats_volume()` on the untransformed source
  volume and accumulates `f64::from(raw_volume) * transform.linear_determinant()`
  as `transformed_volume`, which is the printed volume. `mesh_stats` no longer
  calls `its_volume` (its result was overwritten by `stats.volume =
  transformed_volume`); it returns bounds, facets, open edges and patches only.
- `face_neighbors` is removed from `print_info.rs`; it calls the shared
  `mesh_slicer::opposite_face_neighbors(triangles, vertices.len())` from slice A
  (same edge-slot order `(v0,v1),(v1,v2),(v2,v0)`, opposite-direction pairing,
  ascending face order, unpaired slots `-1`). `open_edges` counts `-1` slots and
  `count_patches` traverses the same neighbor arrays, preserving the `--info`
  values byte-for-byte.
- Sequential on native and wasm32; no thread pool is required.

Included: single volume computation, flat CSR face incidence, exact printed
bounds/volume/open edges/parts. Deferred: caching `MeshGeometry` stats for other
commands, parallel face-neighbour construction, triangle-soup STL print path.
