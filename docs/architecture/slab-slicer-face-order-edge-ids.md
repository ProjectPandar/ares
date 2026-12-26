# Slab Slicer Face-Order Edge IDs Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/TriangleMeshSlicer.cpp:2282-2286` (`slice_mesh_slabs`):
  - Computes face adjacency with `its_face_neighbors(mesh)` and then assigns per-face edge IDs with the four-argument overload `its_face_edge_ids(mesh, face_neighbors, true, &num_edges)`.
- `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:648-687` (`its_face_edge_ids(const indexed_triangle_set&, std::vector<Vec3i32>&, bool, int*)`):
  - Iterates faces `i = 0..faces` and local edges `j = 0..3` in face-index order.
  - When `neighbors[j] > i`, assigns the next sequential `edge_id` to `(i, j)` and to the matching edge `k` on neighbor face `n` (preferring opposite vertex orientation, falling back to same orientation).
  - When `neighbors[j] == -1` and `assign_unbound_edges` is true, assigns the next sequential `edge_id` to `(i, j)`.
- By contrast, planar mesh slicing (`TriangleMeshSlicer.cpp:2014, 2119, 2489`) uses the vertex-pair sorted overload `its_face_edge_ids(mesh)`.
- `TriangleMeshSlicer.cpp:1084-1087`: `slice_mesh_slabs` sorts slab intersection lines by `(edge_a_id, edge_b_id)`, so the edge-ID numbering determines tie-breaking when two sub-triangles meet at a pinch vertex inside a slab (such as split `paint_supports` enforcer triangles in tree support generation).

## Ares Destination Boundary

- `crates/ares-core/src/mesh_slicer/topology.rs`:
  - Add `face_edge_ids_from_neighbors(triangles, face_neighbors)` implementing `TriangleMesh.cpp:648-687` with `assign_unbound_edges = true`.
  - Keep `index_mesh_edges` unchanged for planar slicing (`slice_mesh_on_planes`).
- `crates/ares-core/src/mesh_slicer/slabs.rs` (`slice_mesh_slabs`):
  - Derive `face_neighbors` from `index_mesh_edges(triangles)?.build_face_neighbors()`, then number slab edge IDs with `face_edge_ids_from_neighbors(triangles, &face_neighbors)?`.

## Included and Deferred Behavior

- **Included**: Face-index-ordered edge IDs in `slice_mesh_slabs` for both support enforcer/blocker slabs (`paint_supports`) and painted top/bottom color slabs (`painted/slabs.rs`).
- **Deferred**: Planar slicing (`slice_mesh_on_planes`) retains vertex-sorted `index_mesh_edges` matching `TriangleMeshSlicer.cpp:2014, 2119, 2489`.
