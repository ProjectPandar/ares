# Vertex order after boundary joins and shell separation

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` assigns
vertex indices independently in each repair unit. The order is visible
in the vertices and triangle references of a saved 3MF.

## Source

In `src/libslic3r/MeshRepair.cpp`, closed takes precede the cleaned
remainder (340–364, 1081–1114). Cleaning numbers surviving vertices by
first use (421–451). Each extracted group follows ascending indices in
that table (265–284, 1031–1033). Orientation appends fan copies in
corner order (568–579).

1. Joining repeated boundary vertices redirects incident halfedges and
   removes the duplicates (CGAL 6.2.1
   `Polygon_mesh_processing/merge_border_vertices.h:232–258,345–354`).
   After filling and isolated-vertex removal, `repair_unit` collects
   garbage before splitting shells (1059–1072). This step applies even
   if only one shell remains.
2. `split_shells` (302–336) copies the smaller components using the
   sorted indices of the vertices each uses (265–298). The first largest
   component stays in place. Keeping it removes unused vertices and
   triggers a second collection. This precedes flat-shell removal and
   winding resolution (1117–1144).
3. Each collection fills the first vacant slot with the last live
   vertex until the scans meet, then updates references
   (`Surface_mesh/Surface_mesh.h:2598–2616,2663–2710`). `repair_its`
   concatenates surviving shell tables and offsets their face indices
   (1164–1179).

## Rust boundary and checks

Under `crates/ares-core/src/project/export_stl/repair`, carry the
allocation order from `points::Order` through shell separation in
`orient` and `planar`. Keep the closed prefix and renumber each unit
at the two collection points. Preserve face order, direction, source
groups and the unchanged-volume path. This covers existing fan copies
and boundary joins. Additional fan cuts, recycling deleted slots during
insertion and new repair operations remain outside the scope.

Compare live Native resaves under `--repair --export-3mf` using all
member names and uncompressed bytes in order. A stable filter changes
which vertices fill the gaps left by a detached flap in
`mesh-edge-pairing/odd-reverse.3mf` and a rejoined boundary in
`stl-closed-import-repair/contradiction-rollback.stl`. A single order
across both shells interleaves the retained and copied vertices of
`mesh-edge-pairing/shared-interleaved.3mf`. Binary STL output must keep
the same ordered coordinates.
