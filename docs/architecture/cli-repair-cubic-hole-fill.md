# Cubic search for an unfilled mesh boundary

`src/libslic3r/MeshRepair.cpp` in OrcaSlicer v2.5.0 tries grouped planar
regions first. A failed group leaves its loops available individually
(lines 811–833). For each remaining loop `PMP::triangulate_hole` tries a
projected constrained Delaunay triangulation (CDT2). Even when projection
succeeds, one invalid triangle rejects the whole attempt. CGAL 6.2 checks
this in `Triangulate_hole_polyline.h` lines 1522–1541 and returns to
`Triangulate_hole_polygon_mesh.h` lines 196–207. Both headers are under
`Polygon_mesh_processing/internal/Hole_filling`.

In `crates/ares-core/src/project/export_stl/repair`, `cdt2::hole_patch`
keeps accepted projected patches. If the attempt fails on a simple mesh
boundary with at most 100 vertices, use `cubic.rs` for the unrestricted
triangle search in `Triangulate_hole_polyline.h` lines 1190–1271 and
1597–1613. This replaces the special case for a single valid quadrilateral
diagonal. The search works in three dimensions and may produce a folded
patch even on coplanar vertices.

## Boundary and recurrence

Follow `Triangulate_hole_polygon_mesh.h` lines 128–195. Preserve the
ordered target points P of the boundary halfedges. For every edge from
P[i] to the next point, Q[i] is the third point of the incident mesh
triangle on the other side, including the closing edge. Reuse the existing
chord and degeneracy checks in `quad.rs` on sorted loop positions.

The interval [i,k] stores its best weight and splitting vertex. Adjacent
positions have weight (0,0). Process spans of length two through n−1,
then starts i in ascending order. Try every apex m between i and k in
ascending order. Skip invalid children and invalid triangles. For each
remaining candidate, combine the left weight, the right weight, then the
weight of (i,m,k), in that order.

`Weight_min_max_dihedral_and_area` (lines 247–338) minimizes the largest
angle between incident face normals, breaking ties by total triangle
area. For a boundary edge use Q. For an internal child edge use that
child's winning apex. Leave the third edge to the parent unless it closes
the boundary. Compute the bend as 180 degrees minus the absolute oriented
dihedral angle (`Kernel/function_objects.h` lines 1021–1082). The area
is the square root of the squared cross-product length divided by four
under the radical (`constructions/kernel_ftC3.h` lines 409–427). Keep
the first candidate on an exact weight tie. The tables take quadratic
space and the search takes cubic time.

Emit a complete solution through the same postorder `Tracer_polyhedron`
walk as CDT2. An invalid root leaves the original refusal intact. The
3D Delaunay phase for loops above 100 vertices, the subsequent cubic
attempt for sizes 101–200, the upstream cubic disable above 200 vertices,
and the final centroid fan are deferred. Larger loops may still use a
successful CDT2 patch.

## Observable results

On the block-hole family, coincident projected corners prevent a grouped
fill. The two 68-point loops each need 66 triangles from the cubic search.
The two four-point loops still use CDT2. Preserve shell compaction and
winding resolution after the fill.

Compare complete raw `--repair --export-stl` bytes against live Native
for `block-hole`, `block-hole-noisy`, `twisted-43-sincos` and
`untwisted-fine-radius`. These inputs exercise four distinct repaired
meshes. Also check supported Native-resaved project repair and slicing
with the existing CLI comparators in both reference modes.
