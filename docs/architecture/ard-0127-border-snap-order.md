# Border snapping and close-cracks fidelity

## Scope

`MeshRepair.cpp:634-643` closes open shells with
`PMP::experimental::snap_borders(mesh, Constant_property_map(tolerance))`
after stitching. This decision records the upstream behavior ported from
CGAL 6.2.1 and the precision boundary needed to keep the resulting mesh
byte-identical.

## Tolerance and vertex-vertex snapping

`close_cracks` supplies one constant tolerance (`1e-4` of the soup bbox
diagonal). The `Constant_property_map` constructor stores it and its `put`
is a no-op (`CGAL/property_map.h:621-640`), so
`assign_tolerance_with_local_edge_length_bound` (`Snapping/snap.h:63-119`)
does not alter the map during `snap_borders`. Every vertex therefore uses
the same tolerance; the local edge-length bound is not active on this path.

`snap_vertices_two_way` (`Snapping/snap_vertices.h:762-1144`) groups
vertices by exact `(point, patch)` in a `std::map` ordered lexicographically
by point (`:786-805`), finds pairs with a `Kd_tree` fuzzy sphere of radius
`2 * tolerance` (`Kd_tree.h`, `Fuzzy_sphere.h:42-125`), and keeps pairs
whose squared distance is at most `(0.5 * (tol_a + tol_b))^2`. The stored
pair distance is capped at that bound (`:233-243`), and pairs are ordered
by this value in a Boost multi-index `ordered_non_unique` container
(`:839-871`), preserving insertion order for equal keys.

For a single mesh the A map and B map still use separate nodes/pointers.
The selection loop (`:900-936`) erases the source entry of `uv_a` and the
target entry of `uv_b`; the same-mesh erasures of `uv_b`/`uv_a` do not
match the A/B maps' distinct node addresses. Reverse and same-vertex pairs
therefore remain eligible and a vertex can be moved more than once. Each
selected pair updates `vs_a` and then `vs_b` to
`p + (tol_a / (tol_a + tol_b)) * (q - p)`, skipping vertices for which any
incident non-border face has `collinear(source, new_point, target(next))`;
updates to `vs_a` are visible to the `vs_b` check. Locking
(`snap_vertices.h:1068-1135`, `Snapping/helper.h:99-127`) runs after all
updates over every selected pair, including pairs whose endpoints were
already equal.

The vertices of one point are listed in `border_halfedges` order, by
halfedge index. The first one gives the position the pair moves from, and
an earlier pair may have moved only some of them.

The predicates `collinear`, `compare_distance` and
`compare_squared_distance` are exact in EPICK, so Ares evaluates them
exactly as well. Constructions round: `Construct_projected_point_3` tests
the far end of the segment with `(b - a) * (p - b) >= 0`, not with the
rounded parameter. Scalar products add from left to right.

Ares builds the same `Kd_tree` (`Sliding_midpoint` splitter, bucket size
10, `Point_container` partition + sliding adjustment;
`Kd_tree.h:69`, `Splitters.h:160-200`, `Point_container.h:337-386`) and
ports libstdc++'s bidirectional `std::partition` (`stl_algo.h:1411-1437`)
so the leaf order and fuzzy-search hit order match. Pairs are emitted in
the map outer order and tree hit order, then stably sorted by the capped
squared distance before the source/target erasure loop.

## Vertex-edge snapping and splits

`snap_non_conformal_one_way` (`Snapping/snap.h:953-1160`) collects source
queries in `border_halfedges` order and inserts target border segments into
an `AABB_tree` in that same order. `Projection_traits::intersection`
(`snap.h:387-470`) skips an edge when the query equals an endpoint, takes
`Construct_projected_point_3` on the segment, computes alignment with the
segment direction, and replaces the best candidate when the new squared
distance is four times smaller, or within the factor-four window and has a
larger absolute dot product (`:332-349`). `do_intersect` prunes a node only
for node-to-query distance strictly below `sq_tolerance` (`:472-476`), and
`find_splittable_edge` (`:541-637`) finally compares the exact squared
distance from the query to the closest segment itself with `sq_tolerance`
(`snap.h:590-596`), not the distance to the rounded projected point. In
EPICK, `Compare_squared_distance_3` is a filtered predicate, so this
comparison is exact; Ares evaluates it with exact `f64` big integers. The
T-junction regression has a seam gap equal to the tolerance where the
rounded projected distance is `25.00000000000003` and the exact distance is
`25`.

Ares ports the AABB tree build (segment source reference point, longest
node-bbox axis, libstdc++ `nth_element`, two/three-primitive leaves,
left-first traversal) and the strict bound test. `split_edges`
(`snap.h:660-940`) sorts splitters by distance from the halfedge source,
rejects `target(next(opposite(h))) == splitter`, endpoint positions,
duplicate positions, degenerate quad diagonals (both `collinear` tests),
and moves that make an incident face collinear or its normal angle
non-acute; self-snapping reprojects each tentative split point onto the
current edge. Accepted splits are processed in halfedge-descriptor order.
Ares applies the same edits and rejections.

## Precision boundary

Snapped coordinates are `double` in Native throughout the rest of the
unit. Ares now keeps them in `f64` through `degenerate::remove`,
`merge_vertices::rejoin`, `planar::fill_holes` (including `cdt2` and
`dt3::hole_patch`/`cubic::opposite_points`) and the second degenerate
removal, converting to `f32` only on export. Truncating right
after `cracks::close` changed centroid sums and cocircular CDT ties on a
10,000-vertex wavy ring and on two jittered rings around the snap tolerance
(radius/z jitter 0.05 and 0.15).

## Evidence

Small synthetic rings with spacing from 0.3 to 3 times the tolerance
reproduce the original difference at n=100, spacing = tolerance: Native
6/6 stable outputs per ring (hashes identical). The regression tests cover
the 100-point spacing = tolerance ring, a 12-point regular ring with 12
equal-distance adjacent pairs (k-d tree tie order), and a T-junction next to
a seam at exact tolerance (vertex-to-edge AABB traversal, split, and exact
distance comparison); Native is 6/6 stable on the tie ring and T-junction.
A sweep of 300 random rings (n 100-300, spacing 0.3-3x tolerance, radius/z
jitter 0.05 and 0.15) matched Native on all 300 outputs, and a 10,000-vertex
wavy ring matches Native's `adf8ffc2d538807a` bytes.
