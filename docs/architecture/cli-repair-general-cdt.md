# Constrained Delaunay hole filling in mesh repair

The reference build uses CGAL 6.2 (`CGAL/version.h:20`,
`src/libslic3r/CMakeLists.txt:627`). The separate OrcaSlicer v2.5.0
dependency recipe pins 6.2.1 (`deps/CGAL/CGAL.cmake:6-12`). Line
references below use the reference build's 6.2 headers.
`MeshRepair.cpp:761-837` first tries to join coplanar boundary loops
and then fills remaining holes separately. Both operations use a
constrained Delaunay triangulation (CDT). They differ in projection,
domain marking and face enumeration. These differences are observable
in exported triangle coordinates, orientation, and order.

## Single boundary

Walk the border halfedges in mesh creation order. The first point is
the **target** of the first border halfedge. This is the source of the
reversed edge on the incident cleaned face. Preserve that start for
projection, validity and output (`Triangulate_hole_polygon_mesh.h:130-192`).

For `PMP::triangulate_hole`, follow `Triangulate_hole_polyline.h:1281-1547`.
Use the sign-aligned fan average normal, the fitted-plane distance check
and simplicity in projection. The planar case goes through the same CDT
as a bent loop that passes these checks. Insert the vertices, then recover
the consecutive boundary constraints including the closing edge. A flood
from infinity crosses only unconstrained edges. For each interior triangle,
sort its three boundary indices `i < j < k`, check the existing-edge and
nondegeneracy predicate and store `lambda[i,k] = j`. A rejected CDT leaves
the loop for the subsequent hole-filling phases. Preserve the existing
unique-valid-diagonal result for a quadrilateral when the CDT fails.

`Constrained_Delaunay_triangulation_2.h:203,725-733` enables perturbation
on flips. Test the opposite vertex of the **adjacent** face. A nonzero
incircle sign decides the edge directly. An exact zero invokes the
lexicographic perturbation in `Triangulation_2.h:3591-3628`, using the
projection axes of `Kernel_23/internal/Projection_traits_base_3.h:444-460`.
For a convex cocircular quadrilateral the diagonal excludes the
lexicographically greatest projected vertex. This makes the decision
independent of the range insertion permutation. Protect recovered edges
while inserting later points and legalizing unconstrained edges. Reject
coincident projections and constraints requiring extra vertices.

### Face order and first vertex

CGAL 6.2 `Triangulate_hole_polyline.h:1522-1546` calls
`Tracer_polyhedron` (`Triangulate_hole_polygon_mesh.h:46-85`) on the
interval `[0,n-1]`. Visit `[i,j]`, then `[j,k]`, then emit `[i,k]`.
An interval of length one is a border edge. The two-edge interval uses
the intervening point directly. Every split strictly shortens the
interval. An explicit stack can perform the walk without making the
process stack depend on the hole size.

`Euler::add_face_to_border` and `Euler::fill_hole`
(`boost/graph/Euler_operations.h:1412-1453,1186-1202`) assign different
representative halfedges. `MeshRepair.cpp:1175-1178` exports the source,
target and next target of that halfedge. A non-root interval emits
`[k,i,j]` on its new edge. The root emits `[j,k,i]` on the edge returned
by the right child. For a triangular hole the root uses `P[i+1]` and
emits `[i,j,k]`. This rule applies to every loop size, including the
unique-diagonal path. Shell compaction acts on the resulting faces in
a separate step.

## Coplanar regions

`MeshRepair.cpp:761-819` groups planar loops by opposing Newell normals,
plane distance and bounding-box containment. The widest loop sets the
orientation. `fill_planar_region` at lines 693-749 uses border **sources**
and the basis at lines 696-698. Insert each loop's points and constraints
before starting the next loop. Mark nesting from infinity, incrementing
at constrained edges (`mark_nesting`, lines 664-691). Iterate odd finite
faces in triangulation storage order, verify all directed border edges
and add the patch faces in that order. Constraint insertion and a failed
addition follow
[cli-repair-flat-region-cdt.md](cli-repair-flat-region-cdt.md). A successful
join may combine previously distinct components. Keep source face
provenance aligned through the join and post-fill shell resolution.

## Observable checks

Compare complete repaired exports with live Native for an open cube with
one flipped face and a longer nonconvex opening. The square exercises
cocircular tie breaking. The longer loop exercises interval traversal and
constraint recovery. Check the existing sparse-runtime and bent-quadrilateral
cases too. Probe the cube missing its front and top before admitting that
bent hexagon. Its projection must pass the upstream checks.

For grouped loops, compare complete binary STL exports of a plain 3MF
square frame in both reference modes. Its two wall components become
one shell. Each pair of loops bounds an annulus and the channel must
remain open. Also compare the saved frame after slicing. Slicing alone
cannot distinguish diagonals on a flat cap.

The block-hole family exercises the fallback after a failed group.
Its two coincident sets of projected corners fail the vertex-count
check at MeshRepair.cpp:720-723. The 68-point boundaries on the inner
component produce folded patches with non-Delaunay diagonals in the
reference mesh. They need the subsequent cubic search at this size
(MeshRepair.cpp:825-833). Repaired mesh comparisons on this family
therefore also depend on that separate phase.
