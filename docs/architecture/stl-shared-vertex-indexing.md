# Index STL vertices by connected facet fan

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) runs STL import repair before building the indexed mesh (`src/libslic3r/TriangleMesh.cpp:196–225`). ADMesh's `stl_generate_shared_vertices` (`deps_src/admesh/shared.cpp:35–108`) visits facets and their corners in order. At an unassigned corner it appends a vertex and shares that index only along its connected facet fan. The traversal reverses at an open edge, accounts for the neighbor's encoded orientation, and stops when it closes or revisits a facet. Separate fans can retain identical coordinates.

## Port boundary

Replace the global coordinate-bit deduplication in `crates/ares-core/src/project/domain/profile_input/stl_mesh.rs` with the connected-fan traversal for freshly imported STL volumes. Use the exact edge connectivity of the facets produced by the existing STL import repair. The edge matching and encoded opposite corner follow `deps_src/admesh/connect.cpp:154–255,432–482`. Preserve the seed corner's `f32` coordinates, creation order, triangle order, and corner indices, including across open or disconnected fans. Keep the current volume centering and arrangement pipeline. Every indexed STL volume uses the fan traversal; there is no coordinate-welding fallback.

This slice does not expand STL repair to nearby edges or change facet deletion, normal repair, or standalone STL validation. The parked `mirror-minimal.stl` and `duplicate-original.stl` also differ in facet count and require separate import analysis.

## Verification

Compare `--arrange 1 --export-3mf` in both Native lanes for `duplicate-minimal.stl` and the irregular tetrahedron. For each, compare the exact exported build transform and plate membership, and the indexed mesh's ordered vertices and triangles. The witness's Native mesh retains two fan vertices with coordinates already used elsewhere, for 28 vertices across 25 faces. Without them the ported hull receives 26 points and returns no footprint, leaving XY at `(0, 0)` rather than Native's `(133.342282, 117.265076)` mm. The tetrahedron matches on the baseline.

Record failing-first results for both fixtures in each lane. On the base and code tip, run the same focused direct-STL, STL-import, and 3MF-export parity families in both lanes. No existing passing test may regress, and existing expectations must remain unchanged.
