# Spec — CDT2 phase of hole filling on the sliced repair route

## Upstream boundary

`fill_holes` (`MeshRepair.cpp:761-837`) extracts boundary cycles
(`MeshRepair.cpp:764`), fills nested exact-planar groups first, and
sends every remaining loop to `PMP::triangulate_hole`
(`MeshRepair.cpp:827-831`) with
`use_2d_constrained_delaunay_triangulation(true)` always,
`use_delaunay_triangulation(size > 100)`, and
`do_not_use_cubic_algorithm(size > 200)`. The kernel is
`Exact_predicates_inexact_constructions_kernel` (`MeshRepair.cpp:80`):
predicates are exact, constructions use double arithmetic.

This document specifies only the first phase of that call, the 2D
constrained Delaunay phase, as a candidate for the sliced repair
route (`project/domain/repair.rs`, through
`repair::exact_cleanup_sliced`). The dynamic-program fallback phases
stay refused, as does every export route.

## The CDT2 phase, step by step

All line references are to the CGAL 6.2.1 headers used by the
upstream build.

1. Fitted plane (`triangulate_hole.h:200-221`): the maximum mean
   squared distance is one sixteenth of the squared bounding-box
   diagonal of the loop points (one quarter of the diagonal,
   squared), unless a threshold parameter overrides it. Upstream
   passes no threshold, so the default applies.
2. Average normal (`Triangulate_hole_polyline.h:1384-1424`): fan
   triangles from the loop's first point, skipping collinear fans;
   each fan normal is sign-normalized to the lexicographically
   positive side (first nonzero of x, y, z positive), then averaged.
   The first point is the target of the border halfedge that starts
   the cycle. Cycle order comes from `extract_boundary_cycles`
   (`boost/graph/border.h:247-265`): the first border halfedge in
   mesh halfedge order. An average(x) over fans from a different
   starting vertex is a different vector in general, so the fitted
   plane depends on which border halfedge starts the cycle.
3. Planarity test (`Triangulate_hole_polyline.h:1281-1352`): the
   plane passes through the loop centroid with the average normal.
   The mean squared distance from the loop points to that plane
   must not exceed the value from step 1 (`:1343`). A degenerate
   covariance matrix (all three principal minors zero) also fails.
4. Simplicity test (`Triangulate_hole_polyline.h:1441-1447`):
   the loop projected along the average normal must be simple.
   Projection traits (`Kernel_23/internal/Projection_traits_base_3.h:26-53,56-115`)
   keep the 3D points and compute orientation and oriented-circle
   sides as 3D determinants against the average normal, which is
   the orthogonal projection onto the fitted plane up to orientation.
5. Constrained Delaunay triangulation
   (`Triangulate_hole_polyline.h:1449-1493`): points are inserted as
   a range (spatially sorted by the triangulation's range insertion),
   then loop edges are inserted as constraints in loop order
   (`:1483`). Insertion restores the Delaunay property by flips that
   fire only on a strictly positive oriented-circle side
   (`Delaunay_triangulation_2.h:560-570,608,952-975`): a cocircular
   quadruple keeps whichever diagonal the insertion history built.
   Points that project onto the same point merge, which changes the
   vertex count and fails the phase (`:1470-1476`).
6. Interior marking (`Triangulate_hole_polyline.h:1495-1520`):
   a breadth-first walk from the infinite face crosses only
   unconstrained edges; unmarked finite faces form the patch
   candidate. Dimension and vertex count are rechecked (`:1516-1520`).
7. Validity (`Triangulate_hole_polyline.h:1525-1543`): every patch
   triangle, indices sorted, must pass the validity predicate built
   in `Triangulate_hole_polygon_mesh.h:150-182`. That predicate
   (`Is_valid_existing_edges`, `Triangulate_hole_polyline.h:176-212`)
   rejects a triangle that uses, as a side, any mesh edge joining
   two loop vertices that are not consecutive along the loop, and
   rejects 3D-degenerate triangles (`:215-243`). One special case:
   the side between the smallest and largest loop indices is
   looked up as the reversed pair (`:206`), which the sorted
   container never contains, so that side is effectively unchecked
   while the other two sides are checked. A single invalid triangle
   fails the whole phase.
8. Patch connection (`Triangulate_hole_polygon_mesh.h:34-95`): a
   recursive tracer walks the loop index range using the triangle
   table from step 7 and closes border halfedges with Euler
   operations, so patch faces are oriented opposite the boundary
   edge directions of the existing faces.

If any step fails, upstream falls through to the Delaunay/cubic
dynamic program (or, for loops over 200, to a fan at the caller in
`MeshRepair.cpp:750-759,833-836`). Neither fallback is in scope here.

## Which observable makes this byte-relevant on the slice route

An exported mesh writes patch triangles themselves, so export
parity needs the exact connectivity. Those routes stay refused, as
in the planar slice.

On the sliced route the observable is the G-code. A non-planar loop
lifted from its projection spans a different 3D surface for every
choice of interior diagonals: layer planes intersect that surface
along segments that move with the diagonal choice. When the patch
crosses layer heights, different patches produce different G-code;
measured on the reference mesh below, the repaired slice differs
from the unrepaired control by thousands of lines. So for
non-planar loops that pass the phase, byte fidelity needs the same
diagonals, including the cocircular tie behaviour of step 5.

For exact-planar loops every triangulation spans the same planar
region, so the shipped ear-clipping fill stays as it is and this
phase does not replace it: planar patch diagonals are cocircular
ties, and while the sliced surface is independent of them, keeping
the deterministic ear clipping avoids relying on tie behaviour
that slicing cannot observe.

Precision note: the sliced route converts loaded vertices to the
repair path's point type before cleanup, while upstream works on
double points with exact predicates. Coordinates that are exactly
representable in both types keep the same predicate signs; near a
cocircular boundary, rounding could flip a sign that upstream
resolves exactly. The corpus loops below are strict (no cocircular
quadruple in either fitted plane), so this does not arise there,
but a general port would need the same care.

## Corpus finding: the eligible class mostly does not take this phase

The earlier reach count classified loops by steps 2–4 only (plane
fit and simple projection): 124 files, 10 distinct meshes, every
non-planar loop a quadrilateral. Re-running the remaining steps
(5–7) on those meshes changes the classification:

- 117 files (8 distinct meshes) are one mesh family: two stacked
  boxes, each missing a corner. Each shell has one bent
  quadrilateral loop A–B–C–D where A is the bottom corner below C
  and B, C, D are top corners. Native's added faces for this mesh
  are the triangles A–B–D and B–C–D (diagonal B–D): measured from
  the repaired export against the control export.
- In both fitted-plane variants (the average normal depends on the
  cycle starting vertex parity: (50, 50, 0) direction or
  (50, 50, 100) direction for the smaller box), the constrained
  Delaunay candidate is the other diagonal, A–C: strictly Delaunay
  (incircle determinants nonzero in both projections), forced by
  the collinear projected triple in the first variant and by the
  reflex vertex in the second.
- The A–C diagonal is also a mesh edge: the vertical corner edge
  shared by the two side walls. Step 7 therefore rejects the
  candidate patch, the phase fails, and upstream's cubic dynamic
  program (loop size 4, so cubic search is enabled) closes the
  loop with diagonal B–D, the only diagonal whose triangles pass
  step 7. That is the patch Native emits.

So for this family the byte-relevant patch comes from the dynamic
program, not from the CDT2 phase. A CDT2-only port that implements
step 7 honestly must refuse these loops; one that skips step 7
would emit the A–C patch and a different G-code stream. Seven
files on two distinct meshes (the planar cube cap and the small
diamond) are exact-planar and already admitted by the shipped
planar fill.

Each shell of the reference mesh is also a separate vertex set in
the member scan, so a volume holding both shells would need
per-shell filling in addition to the phase port; the dynamic
program blocker already decides this family on its own.

## Included and deferred behaviour

Included in this specification (no implementation follows from it
yet): the phase steps 1–8 above as the exact admission predicate
for a non-planar loop on the sliced route, and the statement that
exact-planar loops keep the shipped ear-clipping path.

Deferred, unchanged:

- Loops whose CDT2 candidate fails step 7 (`Is_valid` existing-edge
  or degenerate checks), including the whole 117-file family above:
  upstream closes them through the dynamic program, which a
  faithful port would need to reproduce including its weight
  function (`Weight_min_max_dihedral_and_area`) and tie-breaking.
- Cocircular configurations in the fitted projection, where the
  diagonal depends on spatial-sort insertion history plus
  constraint order (step 5), and near-boundary predicate signs
  under the repair path's point type.
- Loops over the dynamic program and fan fallbacks, nested planar
  groups, non-simple loops, inconsistent winding, non-manifold
  edges, and every export route.

## Witness status

No witness mesh from the distinct ten can pass with a CDT2-only
implementation: the eight non-planar meshes take the dynamic
program upstream, and the two planar meshes are already covered.
Synthetic bent loops can be made CDT2-valid only by removing every
mesh edge between non-consecutive loop vertices, a shape with no
instance in the counted corpus. Coding the phase now would
therefore change no corpus outcome while adding a second fill
path whose only reachable class is already admitted; the decision
needed first is whether the dynamic program enters scope.
