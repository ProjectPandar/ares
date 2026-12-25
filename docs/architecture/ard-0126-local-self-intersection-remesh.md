# ARD-0126: Local self-intersection remesh

## Decision

When a closed shell has CGAL self-intersection pairs covering at most 5% of its
faces, Ares attempts the upstream local remesher before accepting the shell:
`MeshRepair.cpp:850-874` (`remove_local_self_intersections`) calling
`PMP::experimental::remove_self_intersections(faces, shell, preserve_genus(false))`
from `Polygon_mesh_processing/repair_self_intersections.h`. Shells over 5% stay
unchanged; a failed remesh, invalid/opened result, or volume change beyond
`1e-3 * |signed_volume|` restores the original shell. A successful result is
split again by `split_shells` and flat pieces are dropped (`MeshRepair.cpp:1119-1143`).

## Source boundary

- `repair_self_intersections.h:87-413,607-1010` — patch replacement, border
  ordering, simple-border check, artificial third points, patch compatibility
  and sanity.
- `:1009-1940` — hole-patch construction (DT3 then whole-space cubic),
  `adapt_patch` (`refine` plus closest-point projection), constrained and
  unconstrained hole filling, complex-topology handling.
- `:1939-2540` — one-step selection expansion/compaction, seven steps, 60°
  strong dihedral angle, `duplicate_non_manifold_vertices` and the driver.
- `internal/refine_impl.h:41-359`, `refine.h:81-105`,
  `boost/graph/selection.h:309-355,1032-1150`, `boost/graph/Euler_operations.h`,
  `Surface_mesh/Surface_mesh.h` — halfedge connectivity, slot free lists and
  `collect_garbage` order needed for byte parity.
- Orca defaults: smoothing is off, containment envelope is empty, all connected
  components are treated, `preserve_genus=false`, maximum seven steps.

## Rust destination

`crates/ares-core/src/project/export_stl/repair/remesh.rs` and
`remesh/{mesh,geom,replace,refine,patch,fill,manifold,selection}.rs`,
with caller integration in `repair/shells.rs` and shared self-intersection
pairs in `repair/self_intersection/count.rs`. The remesher keeps f64 points and
converts to the shell's f32 vertices only at the boundary.

## Verification

Native byte equality on `real_43ceba5f` (1274 -> 1262 faces),
`si_spike_through_box` and `si_side_poke_box` (volume-guard rollback),
`real_f5b15a33` (four shells rolled back, one accepted), plus the existing
`folded_cube` >5% bail and chain-3 tie witnesses. Focused parity lanes pass
301/301 tests in both official and seeded lanes.

## Follow-up corrections

A region filled in several parts checks each part against the border
vertices and interior edges of that part only
(`repair_self_intersections.h:1407-1440,1862-1895`). A patch that uses an
edge of another part is incompatible, and the whole region is filled again
without constraints.

`split_shells` keeps the first largest part on a face-count tie
(`std::max_element`). The half-edge `is_border(vertex)` checks all incident
halfedges, matching `Surface_mesh.h:1898-1913`, which fixes the open mesh on
`real_767068c7`. 3D segment intersection projects onto the plane containing
both segments.

The projection functor ports CGAL's AABB tree build and query rather than a
nearest-index BVH (`AABB_traits_3.h`, `AABB_node.h`, `AABB_tree.h`). Each
node splits on the longest axis of its bounding box, reorders primitives by
the first triangle vertex (`Point_from_triangle_3_iterator_property_map`)
using `std::nth_element`, and traverses left child before right child;
leaves cover two or three primitives and every node is pruned only when its
box is strictly farther than the current bound. Query projection ports
`Construct_projected_point_3` (`Kernel/function_objects.h:3024-3280`):
supporting-plane projection, inside test against the plane normal, edge
line projection, and nearest-vertex fallback with the upstream tie order.
`Closest_point` keeps the bound on an equal distance and accepts the new
point when the distance ties but the point differs, so the traversal order
decides ties. This reproduces Native on a folded box fixture (2350 faces,
sha256 prefix `8239700e57db`) and keeps `seed1027.stl`, `seed2135.stl` and
`seed2193.stl` outputs unchanged. On one folded box model from a fresh
1,000-model batch, the exact projections make the DT3 hole search report two
minimum outcomes; Ares returns the typed order-dependent hole refusal
instead of picking a diagonal, which is listed in ARD-0122.

The 196,608-face box takes 3.14 s / 129 MB with its long side on X and
3.15 s / 130 MB with its long side on Z.


## Hole-triangulation block order limit

The 3D Delaunay search space of a large hole is allocated in
`CGAL::Compact_container` cells. Its blocks hold 14, 30, 46, ... cells
(first block 14, increment 16); with `sizeof(Cell) = 72` and two link slots
per block, block `k` requests `(14 + 16k + 2) * 72` bytes. Block 114
requests `132,480` bytes, above glibc's initial 128 KiB `mmap` threshold, so
blocks from there on are no longer at ascending addresses. glibc raises the
`mmap` threshold dynamically (up to 32 MB) when larger mmapped blocks are
freed, so 104,652 is a safe-side limit rather than Native's exact threshold;
the cell-order chain takes that into account. The first 114 blocks hold
`sum_{k=0}^{113} (14 + 16k) = 104,652` cells; the first element of block 114
is cell index 104,652.

A hole whose peak Delaunay cell allocation (live cells plus the new star
before conflict cells are freed, matching CGAL's allocation order) exceeds
104,652 cells can depend on cell addresses, so Ares returns the existing
`SliceError::StlRepairOrderDependentHole` refusal. Planar (dimension 2)
holes also count the infinite cells along the hull, not only finite faces.
Measured peak counts on wavy ring holes: 5,000 vertices 30,976 (passes and
matches Native), 10,000 vertices 62,488 (passes and matches Native after the
border snapping fix, ARD-0127), 20,000 vertices 122,125 (refused). The
cell-order chain removes this refusal and must reproduce Native's output on
the 20,000-vertex wavy ring (`9f52b09a6fb5...`) and on the large real plate
model.
