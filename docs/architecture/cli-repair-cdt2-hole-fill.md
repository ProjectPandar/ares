# Spec — CDT2 phase of hole filling on the sliced repair route

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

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

This document first specifies the 2D constrained Delaunay phase
(step by step below), then defines the admitted class for the
sliced repair route (`project/domain/repair.rs`, through
`repair::exact_cleanup_sliced`): exact-planar loops (shipped
earlier) plus four-point loops where exactly one diagonal passes
the shared validity predicate, a class whose patch every upstream
phase agrees on. The general dynamic-program phases stay refused
outside that class, as does every export route.

## The CDT2 phase, step by step

All line references are to the CGAL 6.2.1 headers used by the
upstream build.

1. The default maximum mean squared distance is one sixteenth of
   the squared Z span of the loop (`triangulate_hole.h:199–220`,
   `Cartesian/Iso_cuboid_3.h:237–250`). OrcaSlicer passes no
   threshold override.
2. Average normal (`Triangulate_hole_polyline.h:1384-1424`): fan
   triangles from the loop's first point, skipping collinear fans
   (an exact test);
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
   must not exceed the value from step 1 (`:1343`). Lattice loops hit
   that value exactly, so Ares projects the points in the same order of
   operations (`kernel_ftC3.h:262-312`). A degenerate
   covariance matrix (all three principal minors zero) also fails.
4. Simplicity test (`Triangulate_hole_polyline.h:1441-1447`):
   the loop projected along the average normal must be simple.
   Projection traits (`Kernel_23/internal/Projection_traits_base_3.h:26-53,56-115`)
   keep the 3D points and compute orientation and oriented-circle
   sides as 3D determinants against the average normal, which is
   the orthogonal projection onto the fitted plane up to orientation.
   The normal is the state of the traits. Orientation, oriented circle
   and the comparisons along one axis are exact for that rounded normal
   (`Filtered_projection_traits_3.h:32-75`); `Compare_xy_2`, which orders
   cocircular points and the edges to flip, is not filtered and works on
   rounded values. `cdt/plane.rs` follows both. A loop that is not simple
   fails in Ares when its constraints are recovered.
5. Constrained Delaunay triangulation
   (`Triangulate_hole_polyline.h:1449-1493`): points are inserted as
   a range (spatially sorted by the triangulation's range insertion;
   the perturbation makes the result independent of that order),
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

## Deferred Delaunay, cubic and fan fallbacks

After a failed CDT2 attempt, the number of border halfedges selects
the remaining searches (`MeshRepair.cpp:820-834` and
`Triangulate_hole_polyline.h:1565-1614`).

| Halfedges | Searches in order, stopping on success |
| --- | --- |
| Up to 100 | Cubic |
| 101 to 200 | 3D Delaunay, then cubic |
| Over 200 | 3D Delaunay |

Both searches minimize the maximum dihedral penalty, then total area.
An exact tie keeps the first candidate. Delaunay visits incident
facets, while cubic visits apex indices in increasing order
(`Triangulate_hole_polyline.h:247-338,895-961,1138-1176,1227-1270`).
The tracer emits both subpatches before their parent triangle
(`Triangulate_hole_polygon_mesh.h:34-95`). For **any** loop size, if
the patch is empty and the halfedge remains on the border, the caller
adds a centroid and a triangle per edge in cycle order
(`MeshRepair.cpp:751-759,832-833`).

The general searches and centroid fan remain deferred until a corpus
case makes their choice observable. At loader precision the decimated
cube has no open edge, and border welding closes both slits in
`target-zeronormal.3mf` before hole filling. The 17-edge sheet in
`mirror-minimal.3mf` encloses no volume after filling, so the flat
shell check discards it. None distinguishes a general patch in the
repaired output. The quadrilateral rules below and in
[the quadrilateral spec](cli-repair-cdt2-quad.md) still apply.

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
- In the welded soup A–C coincides with the vertical corner edge
  shared by the two side walls. After fan splitting, the open fan
  can have a distinct index at A. In the stacked `overhang.stl`
  case both loops exceed the height threshold at step 3. The cubic
  search closes each loop with diagonal B–D.

So for this family the byte-relevant patch comes from the dynamic
program, not from the CDT2 phase. A CDT2-only port that implements
step 7 honestly must refuse these loops; one that skips step 7
would emit the A–C patch and a different G-code stream. Seven
files on two distinct meshes (the planar cube cap and the small
diamond) are exact-planar and already admitted by the shipped
planar fill.

Each shell of the reference mesh is also a separate vertex set in
the member scan, so a volume holding both shells needs per-shell
filling in addition to the phase port.

## Phase-independent quadrilateral admission

For a loop of four points there are exactly two triangulations:
diagonal (0,2) with triangles (0,1,2) and (0,2,3), or diagonal
(1,3) with triangles (0,1,3) and (1,2,3), in loop-index order.
Validity (step 7 above) is the only filter every upstream phase
shares: the CDT2 phase checks it and fails the phase on any
invalid triangle (`Triangulate_hole_polyline.h:1535-1540`), and
the dynamic program only searches triangulations whose triangles
pass it. So when exactly one diagonal passes validity, every
phase that succeeds upstream produces that diagonal: CDT2 either
picks it or fails validity and the dynamic program still has only
that candidate. The result then relies on neither the Delaunay
tie behaviour of step 5 nor the dynamic program weight rules.

Admission for a non-planar loop is therefore:

- the loop has exactly four points;
- exactly one of the two diagonals passes the validity predicate
  ported faithfully from `Is_valid_existing_edges` plus the 3D
  degenerate (collinear) check (`Triangulate_hole_polyline.h:176-243`),
  with existing edges collected as in
  `Triangulate_hole_polygon_mesh.h:150-182`.

With zero passing diagonals neither CDT2 nor cubic can triangulate
the quadrilateral using just its vertices. The caller can still add a
centroid. With two passing diagonals the choice needs the phase
machinery described in the quadrilateral spec.

The reversed-pair lookup at `Triangulate_hole_polyline.h:206`
cannot change which diagonal passes for four points. For diagonal
(0,2), triangle (0,1,2) checks the diagonal only through the
reversed pair (2,0), which the sorted container of (min, max)
pairs never holds, but triangle (0,2,3) checks it as its
(v0, v1) side. Symmetrically for diagonal (1,3): triangle
(1,2,3) misses it through the reversed pair while triangle
(0,1,3) checks it as its (v1, v2) side. Each diagonal is checked
exactly once either way, under any rotation of the loop indices.
The port keeps the literal three-sided check anyway, so the
behaviour matches even outside the counted class.

Patch orientation follows the loop order: triangles are emitted
in cycle order, which traverses every boundary edge opposite its
sole existing face, matching the tracer in step 8.

Per-shell admission: a volume may hold several vertex-disjoint
shells, each with its own loops. Filling runs per shell (exact-
planar ear clipping, or the quadrilateral rule above), then each
filled shell must pass the same closed, volume, and
self-intersection checks as the single-shell path, and shells
must not properly intersect each other. Shells that only touch
(interface contact with no proper crossing) stay admitted, as
upstream keeps both shells in `resolve_shells`; properly
crossing shells stay refused, matching the multi-shell path.
The unchanged multi-shell admission is untouched.

## Included and deferred behaviour

Included: exact-planar loops keep the shipped ear-clipping path;
non-planar four-point loops are admitted exactly when one
diagonal passes validity, per the section above, with per-shell
filling and checks when a volume holds several shells. All of it
runs only on the sliced repair route; export routes keep refusing
hole inputs.

Deferred, unchanged:

- The general Delaunay and cubic searches and the centroid fan
  described above, including the zero-valid-diagonal case.
- The general CDT2 phase of steps 1–8 (fitted plane, insertion
  order, cocircular ties) for loops outside the class above.
- Cocircular configurations in the fitted projection, where the
  diagonal depends on spatial-sort insertion history plus
  constraint order (step 5), and near-boundary predicate signs
  under the repair path's point type.
- Nested planar groups, non-simple loops beyond four points,
  inconsistent winding, non-manifold edges, and every export route.

## Witness status

The counted family supplies the witnesses: the 68-file mesh
(`3mf-resource-build/positive.3mf` geometry) plus two further
distinct meshes from the same family at different scales, each
native-resaved and slice-compared in both lanes. Both loops of
each mesh have exactly one validity-passing diagonal, so the
admission above decides them without phase machinery.
