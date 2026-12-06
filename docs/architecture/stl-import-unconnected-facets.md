# Remove unconnected facets during STL import

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream repair order

`src/libslic3r/Format/STL.cpp:18–39` loads the STL with repair enabled. `TriangleMesh::from_stl` calls `trianglemesh_repair_on_import` before generating shared vertices (`src/libslic3r/TriangleMesh.cpp:197–224`). The repair function runs in this order:

1. Return on empty input, then find exact edge neighbors and record the connectivity counts (`TriangleMesh.cpp:95–112`). The exact pass removes repeated-vertex facets before pairing edges (`deps_src/admesh/connect.cpp:441–470`).
2. If edges remain unconnected, try up to two nearby-edge passes, starting at the shortest edge tolerance and increasing it by the bounding diameter divided by `10000.0f` (`TriangleMesh.cpp:114–137`).
3. If edges remain unconnected, call `stl_remove_unconnected_facets` (`:139–145`). It first handles facets with repeated vertices (`deps_src/admesh/connect.cpp:545–638`), then deletes each facet with **zero** connected edges (`:640–650`). The removal helper fills a vacated slot with the last facet, updates the moved facet's neighbor references, and revisits the slot during the scan (`:513–543,642–648`). A facet with even one connected edge is not isolated.
4. Hole filling is disabled (`TriangleMesh.cpp:148–159`). Repair then fixes normal directions, recalculates normal values, calculates volume and reverses faces if the volume is negative, verifies neighbors, and refreshes exact connectivity if degeneracy was recorded (`:161–192`).

## Rust boundary and scope

Port only the zero-neighbor deletion pass into ordinary STL import in `crates/ares-core/src/stl/repair.rs::into_triangles`, using `crates/ares-core/src/stl/repair/connectivity.rs` for exact edge classification. Today `exact_neighbors` admits only an entirely closed, nondegenerate input; `into_triangles` emits the untouched facets and no solid volume otherwise. Replace that all-or-nothing decision for this one case: a nonempty closed exact-neighbor remainder plus nondegenerate zero-neighbor facets, with no nearby edge match. Classify before mutating facets. Do not infer isolation from exact connectivity alone when a deferred nearby pass could connect the edges; only admit inputs where both nearby passes would make no match (`deps_src/admesh/connect.cpp:87–113,481–506`).

Remove eligible isolated facets in upstream scan order, replacing a removed facet with the last facet and inspecting that slot again. Use the resulting facet order and exact connectivity for the existing `fix_exact` normal-direction, normal-value, and volume repair. Deletion belongs **after edge classification and before those already ported steps**. `crates/ares-core/src/stl.rs::load` must construct the model from the surviving facets and their repaired solid volume, before project import indexes and centers the mesh (`crates/ares-core/src/project/domain/multipart.rs::stl_volume`). Do not add a deletion rule to the 3MF writer or change the closed-input admission policy of `into_closed_triangles` used by standalone STL export.

Defer nearby-edge welding and its vertex mutations, facet removal during exact checking for repeated vertices (`deps_src/admesh/connect.cpp:441–455`), and the degenerate-facet collapse and removal branch inside `stl_remove_unconnected_facets` (`:545–638`). Also defer partly connected open shells, inputs with no closed remainder, nonmanifold edges, and the post-repair connectivity refresh for degeneracy. Keep existing behavior outside the included domain; do not enable hole filling.

## Public CLI verification

Use a binary STL witness containing an outward-wound 10 mm closed cube with minimum corner `(0,0,0)` and one final, detached triangle at `(60,60,15)`, `(80,60,15)`, `(60,80,15)`. The control is the same 12-facet cube without the detached facet. For each input, run Ares and both pinned Native lanes with identical argv `--arrange 0 --export-3mf out.3mf model.stl`, with the same input basename and bytes in isolated directories. Require exit 0, an exported object with eight vertices and twelve triangles, and byte equality of `3D/Objects/model.stl_1.model` with live Native in each lane. The two Native object members must also match within each lane: the extra triangle must contribute neither topology nor a shift in the cube's local coordinates. Compare the raw XML member without normalization; do not commit generated Native outputs.
