# Cache mesh splittability and use the upstream vertex-face incidence

Upstream boundary: `ModelVolume::is_splittable` (`Model.cpp:2703-2710`) caches
`m_is_splittable`; `its_is_splittable` (`MeshSplitImpl.hpp:203-215`) traverses
two patches over `create_face_neighbors_index` (`MeshSplitImpl.hpp:233-272`);
`VertexFaceIndex` (`TriangleMesh.hpp:172-195`, `TriangleMesh.cpp:1590-1623`)
builds the vertex-to-face CSR array by scatter/prefix/scatter and restores the
offsets.

Ares destination boundary:
- `mesh_slicer::vertex_face` (new sibling of `topology.rs`) holds
  `VertexFaceIndex` and `opposite_face_neighbors(triangles, vertex_count)`
  returning the `[i32; 3]` neighbor slots in edge order `(v0,v1),(v1,v2),(v2,v0)`.
  It scans each face's edge slot, looks at faces incident to the edge's first
  vertex in ascending face order, requires `other_face > face`, the second
  vertex at slot `vi`, `other[(vi + 1) % 3] == first`, and `neighbors[other][vi]`
  still unset; then pairs both sides and breaks. This is a direct port of
  `create_face_neighbors_index` with `ex_seq` (no threads, wasm32-safe).
- `mesh_slicer::has_second_patch(triangles, vertex_count)` uses those neighbor
  slots, visits the patch containing face 0, and returns whether any face is
  unvisited (`its_is_splittable`'s first/second patch visit). It replaces the
  old HashMap-of-edges/`Vec<Vec<usize>>` scan.
- `MeshGeometry` owns `is_splittable: OnceLock<bool>` and
  `ProjectMesh::is_splittable`; `ProjectVolume::is_splittable` reads it.
- `Model::is_splittable` (the STL soup proxy) still welds the soup to dense
  indices and calls the same `has_second_patch` with `index.len()`; the STL
  reader/index change remains the deferred slice 4.

Cache invalidation (upstream resets `m_is_splittable` on set_mesh/reset_mesh,
repair, column merge reset_mesh, split-piece assignment and `transform_this_mesh`):
- fresh `MeshGeometry` from `MeshGeometry::new`, `ProjectMesh::new`,
  `new_with_repair_statistics`, multipart/OBJ/AMF/DRC loads, and repair
  `MeshGeometry::with_triangles` starts empty; this includes repair, split
  components, cut/connector volumes, multipart copies and auto-orient rebuilds;
- `MeshGeometry::vertices_mut` and `MeshGeometry::scale` clear the cache together
  with the hull cache (STL/CLI unit conversion);
- `ProjectObject::split`/`cut` replace volumes with fresh meshes, and deletion
  removes the volume; no old cache survives;
- geometry clones share `Arc<MeshGeometry>` and therefore share a valid cached
  value for identical triangle indices, as `m_is_splittable` is per identical
  mesh.

Included: opposite-orientation edge pairing, deterministic face order, flat CSR
incidence, cached splittable bit, wasm32 no-thread path.
Deferred: `TriangleMesh::its_split`/mesh topology indexing reuse, STL
reader/index rewrite, and per-`Model` STL-soup splittability cache.
