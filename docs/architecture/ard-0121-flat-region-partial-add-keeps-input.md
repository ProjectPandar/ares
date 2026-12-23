# ARD-0121: Keep the input when a half-added flat-region patch stays unclosed

## Decision

`MeshRepair.cpp:745-754` adds the planar-region patch one face at a time
with `Surface_mesh::add_face`. When a later face cannot be added, it calls
the low-level `Surface_mesh::remove_face` (`Surface_mesh.h:1123-1128`) on
the already added faces and returns false. `remove_face` only marks the
face removed and overwrites the face's halfedge index with the freelist
link; it does not unlink the halfedges or remove the edges those faces
created. The remaining `fill_holes` single-loop calls therefore run on
the stale boundary halfedges, and after `collect_garbage` the unit still
has border halfedges: `CGAL::is_closed(mesh)` is false
(`MeshRepair.cpp:1083`). `repair_soup` then returns false at
`MeshRepair.cpp:1119-1121`, `repair_mesh` returns false at
`MeshRepair.cpp:1215-1218` with "The mesh does not enclose any volume.",
and the caller (`Model.cpp:3029-3048`) keeps the original volume.

Native is compiled with NDEBUG (`OrcaSlicer/CMakeLists.txt:523`), which
defines `CGAL_NDEBUG` and `CGAL_NO_PRECONDITIONS`
(`CGAL/assertions.h:30-50`). The `PMP::triangulate_hole` border-halfedge
precondition (`triangulate_hole.h:191`) is compiled out; the official
and seeded binaries contain neither its assertion text nor
`triangulate_hole.h`. What decides the result is therefore the
`!CGAL::is_closed(mesh)` check after the NDEBUG single-loop fallback,
not a caught `CGAL::Failure_exception`. Rebuilding the harness with
`-DNDEBUG` showed the same keep-input output for `4f4acc40` and the
126-vertex reduction; the non-NDEBUG harness was what printed the
precondition violation earlier.

The mechanism is the new edges created by the successful `add_face`
calls: `Euler::add_face` sets one halfedge of each new edge to the new
face and the opposite halfedge to `null_face`
(`Euler_operations.h:833-838`). `remove_face` only marks the added faces
removed, so their own halfedges still have a non-null face descriptor
(`is_border` is false for them), but the opposite halfedges of those new
edges remain `null_face`. The single-loop pass starts from the pre-patch
boundary halfedges. Even when such a stored halfedge is still a border
(so `PMP::triangulate_hole` can run on that cycle) and when the centroid
fallback fills it, the internal edges created by the removed faces are
not edges of the original loop cycles; their opposite halfedges stay
`null_face` through `collect_garbage`, so `CGAL::is_closed(mesh)` is
false. The leftover links are deterministic (`remove_face` marks faces
and `add_face` keeps indices in order); runs with heap shuffling and both
CGAL 6.2 and 6.2.1 give the same result.

An instrumented NDEBUG harness recorded, per half-added case, patch size,
failing index, whether each stored loop halfedge was still a border when
its single fill started, the number of remaining border cycles, the
faces returned by each fill (and fan), and `is_closed` after
`collect_garbage`. In 3,000 randomized injection inputs, 65 cases failed
after at least one added face: 29 had at least one stored halfedge still
a border, 36 had none; all 65 had `closed_gc=0`, and none closed. On
purposeful cases failing at index 1 or 2 on two different base meshes
(`min` and a transformed `min3`, plus `ucand_rev` at index 2), the
stored halfedges remained border (`bits=11`) with one remaining cycle on
`min`/`min3` and two on `ucand_rev`, and all still ended `closed_gc=0`.
A first-face failure (no face was removed and no new edge was left
behind) takes the existing single-loop fallback.

## Search for the opposite witness

Synthetic collisions were injected into public nested-loop meshes and
run with the NDEBUG harness: 11,782 generated inputs produced 243
half-added collisions (failed at a non-zero added-face count), and all
243 kept the input. The real `4f4acc40` and its 126-vertex reduction
also keep the input. No half-added patch that Native repairs successfully
was found in this search, including the purposeful index-1/2 cases.

## Consequence

The observable result is reproduced with the original triangles, vertex
order and painting. No invalid CGAL halfedge state is emulated, and no
uninitialised or freed memory is read in this path: `remove_face` leaves
allocated, initialized halfedges and faces marked removed; the outcome is
independent of face-slot or heap layout.
