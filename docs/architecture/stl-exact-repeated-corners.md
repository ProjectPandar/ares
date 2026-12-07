# Remove exact repeated-corner facets before STL edge matching

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) calls `stl_check_facets_exact` from `trianglemesh_repair_on_import` (`src/libslic3r/TriangleMesh.cpp:95–108`). Before recording neighbors, ADMesh compares each pair of corners for exact coordinate equality (`deps_src/admesh/connect.cpp:432–471`). Lines 441–454 replace a facet containing equal corners with the last facet, shrink the facet list, and check the same position again. Equality includes positive and negative zero. The predicate is not a cross-product or area test.

Port that pass in `crates/ares-core/src/stl/repair.rs::into_triangles` for ordinary imports whose surviving facets admit the existing closed exact repair. Use the resulting facet order for exact edge matching, normal repair, volume, and shared-vertex indexing. Keep surviving authored corners and normals intact until the usual repair consumes them. Stable filtering, sorting, and removing just one facet per position give different ordered triangle streams.

Keep strict standalone STL admission and existing behavior for inputs outside the supported closed remainder. Nearby matching, zero-neighbor deletion, collinear facets with three distinct corners, empty remainders, and parked arrange inputs are separate. Do not change indexing, centering, or placement.

## Verification

Compare the ordered object and assembly model entries of live Native and Ares `--arrange 0 --export-3mf` output in both Native lanes. An irregular tetrahedron and the same tetrahedron with its last two facets swapped are controls. The tail repeat must match the first control; a repeat in the middle and a second repeated facet moved in from the tail must match the swapped control. The latter checks reexamining the replacement without advancing. Preserve all existing focused STL-import, direct-STL, and 3MF-export parity expectations in both lanes.
