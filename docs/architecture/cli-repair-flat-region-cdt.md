# Flat-region CDT insertion and a failed patch addition

This slice continues the coplanar region phase in
[cli-repair-general-cdt.md](cli-repair-general-cdt.md), whose projection,
grouping and nesting rules stay unchanged.

## Upstream boundary

`OrcaSlicer/src/libslic3r/MeshRepair.cpp:677-748` (`fill_planar_region`)
uses `CGAL::Constrained_Delaunay_triangulation_2::insert_constraint`
(`include/CGAL/Constrained_triangulation_2.h:798-884`) with
`No_constraint_intersection_tag`. A constraint already crossed by another
constraint throws. Otherwise the crossed faces are found by
`find_intersected_faces` (`:902-995`, with `includes_edge` in
`include/CGAL/Triangulation_2.h:1131-1174` and the line walk in
`include/CGAL/Triangulation_2/internal/Triangulation_line_face_circulator_2.h`),
removed and retriangulated by `triangulate_hole` and
`triangulate_half_hole` (`:1412-1446`, `:1581-1682`).
`Constrained_Delaunay_triangulation_2::triangulate_hole` overrides that step
(`include/CGAL/Constrained_Delaunay_triangulation_2.h:977-988`): it calls the
base implementation with a `new_edges` list, then
`propagating_flip(new_edges)` (`:619-705`). The half-hole triangulation
records each created triangle's diagonal `Edge(newlf,2)` in creation order
(`Constrained_triangulation_2.h:1638-1639`); `propagating_flip` keeps those
edges in a `flat_set` ordered by `Cdt_2_less_edge` (`:54-86`, comparing the
coordinates of the `ccw` then `cw` vertex, never face addresses), always
takes the smallest edge, erases the four wing edges of the faces it flips
(`:658-677`), flips the diagonal with the same perturbed cocircular tie rule
as point insertion, and reinserts the four new wing edges (`:685-702`).
Face creation reuses freed slots (`include/CGAL/Compact_container.h:438-495`)
and face iteration uses storage order
(`include/CGAL/Triangulation_data_structure_2.h:1519-1525`).
The patch is collected by odd nesting in that order.

The official lane uses CGAL 6.2.1 and the seeded lane 6.2. On these headers
the two versions have equal lines: `Constrained_Delaunay_triangulation_2.h`,
`Constrained_triangulation_2.h`,
`Triangulation_2.h`, `Triangulation_data_structure_2.h`,
`Compact_container.h`, `Triangulation_ds_face_base_2.h`,
`Triangulation_2/internal/Triangulation_line_face_circulator_2.h`,
`Triangulation_ds_circulators_2.h`, `Constrained_triangulation_face_base_2.h`,
`Surface_mesh/Surface_mesh.h` and `boost/graph/Euler_operations.h` differ
only in URL/Id/SPDX comments.

## Included

- `repair/cdt.rs` follows CGAL's point insertion and face slots, and
  replaces edge flipping in `insert_constraint` with the exact search,
  half-hole triangulation, constraint marking, face deletion and slot reuse
  of the cited CGAL code. New faces are allocated from the freed slots in
  the same order, so the finite face order and the patch triangles match.
- `repair/cdt/insert.rs` ports point insertion, including Delaunay
  `flip_around`; `repair/cdt/constraint.rs` ports `find_intersected_faces`,
  `includes_edge`, `triangulate_half_hole` (collecting `new_edges` in
  creation order) and `triangulate_hole`; `repair/cdt/legalize.rs` ports
  `propagating_flip(new_edges)` with the coordinate-ordered edge set and
  perturbed tie rule.
- A patch triangle whose directed edge already belongs to a mesh face is
  rejected by `Surface_mesh::add_face` (`Euler_operations.h:739-940`).
  `fill_planar_region` adds triangles in patch order, and checks that every
  border edge is present in the patch before adding any face
  (`MeshRepair.cpp:731-734`). When a later triangle fails, the already added
  faces are dropped with low-level `Surface_mesh::remove_face`
  (`Surface_mesh.h:1123-1128`), which marks the faces removed but leaves
  their halfedges and newly created edges in the mesh. Native builds with
  NDEBUG (`OrcaSlicer/CMakeLists.txt:523`), so CGAL's preconditions are
  disabled (`CGAL/assertions.h:30-50`); the remaining single-loop fills
  leave `CGAL::is_closed(mesh)` false (`MeshRepair.cpp:1083`), `repair_soup`
  returns false (`:1119-1121`), `repair_mesh` reports "The mesh does not
  enclose any volume." (`:1215-1218`), and the caller keeps the original
  volume (`Model.cpp:3029-3048`). Ares ports that outcome: if the patch's
  first colliding face has at least one successful triangle before it, the
  unit returns the keep-input result instead of filling the group's loops
  separately. See [ARD-0121](ard-0121-flat-region-partial-add-keeps-input.md).

## Deferred

- A colliding first patch triangle leaves the mesh unchanged in the
  reference path (no `remove_face` call); the group falls back to
  single-loop filling as before.
- A constraint crossing an existing constrained edge fails the group and
  falls back; the reference throws `Intersection_of_constraints_exception`
  there, which `fill_planar_region` catches before touching the mesh.
- The NDEBUG keep-input outcome was checked on the cited witnesses and on
  243 synthetic half-added collisions with no opposite witness found; patch
  additions that fail for a vertex whose border status is invalid (rather
  than an existing directed edge) are not separated from the edge collision
  condition.

## Witnesses

Two public tests compare the complete exported STL against live Native in
both lanes:

- a 20-vertex concave nested-annulus mesh whose top annulus patch differs
  only by the insertion-reordered triangle slots;
- a 68-vertex/102-triangle nested U-shaped loop whose constraint crosses
  triangles with both halves at least four edges, so omitting the
  post-constraint `propagating_flip` leaves a different exported STL;
- a 126-vertex/120-triangle mesh from the failing real volume (`4f4acc40`)
  where the reference keeps the input after the half-added patch.

The real `4f4acc40` file was run three times per lane with complete exported
output: all six runs equal and identical to the input, so the exception does
not depend on addresses.
