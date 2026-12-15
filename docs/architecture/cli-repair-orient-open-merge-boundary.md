# Orient open triangle soups before filling holes

Both sliced repair and raw STL export reach `exact_cleanup_sliced`. An open
boundary can survive exact coordinate cleanup even when the faces on either
side of an interior edge run in the same direction. The hole walker needs a
consistent direction on every such edge.

## Upstream behaviour

In OrcaSlicer v2.5.0, `MeshRepair.cpp` builds independent repair units after
taking the closed shells and cleaning the remainder. `analyze_topology`
(lines 217–252) marks bad edges and pinched vertex fans separately from open
edges. `repair_unit` (1028–1075) converts an oriented manifold directly.
Otherwise it runs `orient_soup` (499–601) before constructing the mesh.

Only edges used twice have twins. The traversal assigns relative face flips,
then changes each connected part's sign only for a negative area vote. An
exact tie preserves the seed sign. Corners connected through uncut twins
share a vertex. Further fans at that point get copies. A failed cut check
still refuses repair here. The separate `orient_with_cgal` branch has no
known reproducer among the open and contradictory soups.

After `close_cracks` and degenerate removal, an open mesh goes through
`merge_duplicated_vertices_in_boundary_cycles` before `fill_holes`. CGAL's
`merge_border_vertices.h` (35–63, 72–204, 225–256, 296–320) walks each
boundary by halfedge identity. It orders equal target points by their
positions on that loop. For partially overlapping intervals between
successive occurrences, it discards the group with the larger span (the
second on a tie) and repeats. Merges skip adjacent vertices and vertices
with a common neighbour. Rejoining a vertex swaps the outgoing boundary
links, separating the touching gaps into individual loops.

## Repair entry and limits

`repair_unit` tests closure after orientation (lines 1059–1066). A soup
can have two uses of every edge and still open when the parity traversal
cuts a conflicting twin. Pass the validated fan-split faces and their
original source groups to hole filling when this happens. Failed cut
validation still refuses repair. A surface that stays closed goes through
the existing closed-shell classification.

Keep the existing fill path for consistently oriented, simple boundary
loops in the cleaned soup. This preserves the existing-edge constraint
on bent quadrilaterals. On the stacked boxes the column endpoint has a
closed fan and an open fan. Splitting it before the existing quadrilateral
check hides the column edge and changes the patch diagonal. Native fills
each bent loop across the top. The original edge indices already give that
result. The general triangulation policy stays with the hole filler.

When the edges do not form such loops, orient the cleaned faces, find loops
on the split indices, then rejoin identical points within each loop and fill
the resulting rings. Only facing loops (normal dot product at most −0.99,
lines 785–797) can form a nested planar region. Perpendicular gaps can
share a point and still fill independently.

After rejoining, extract the cycles again as `fill_holes` does (lines
761–766). `CGAL/boost/graph/border.h` lines 247–262 scan all halfedges
in mesh order. Each unvisited border halfedge starts a cycle at its target.
In a triangle soup, first use of an edge in face and corner order fixes its
halfedge order. A rejoin changes successors and targets but preserves that
order. Scan all surviving border halfedges in this order, following the
updated successors to enumerate each ring. The start determines the
triangulation tracer's root and the order and rotation of exported faces.

Apply this to the remainder of a closed-shell take as well.
Original faces retain their source groups through flips and vertex
changes. Patches get empty groups. Drop flat shells and resolve winding as
before. A remainder can disappear alongside a surviving closed shell. A
whole repair must leave at least one face (`repair_soup`, 1117–1147).
Failed attempts restore the original faces and truncate vertex copies.

Crack snapping, stitching, general triangulation and nested planar regions
remain outside this change.

## Observable cases

- `stl-closed-import-repair/contradiction-rollback.stl` has a closed
  tetrahedron and a ten-face unit. The latter gains four vertex copies
  and one eight-edge border. Rejoining separates two quadrilaterals.
  Their first border halfedges are 7 and 21 in the unit mesh. Walking
  leftover positions in the old loop would instead start the second
  ring at 23. Compare all 18 triangles byte for byte on `--export-stl`
  and `--export-stls`, and compare the sliced G-code with Native.
- Slice an open cube with one reversed face, and one with an equal-area
  orientation vote. Both require consistent sides before the top can fill.
- Remove another triangle beside the reversed face so two holes touch at a
  vertex. Orientation makes one copy. Merging splits the boundary into a
  triangle and a quadrilateral.
- Slice the three `mesh-edge-pairing/odd-*` variants. The detached triangle
  fills into a two-face shell that the flat-shell pass drops.
- Compare repaired STL bytes for the `crossing-gaps` geometry. Native exits
  155 when slicing this input. The synthetic STL exercises export without
  auxiliary project members and already yields twelve triangles at import.
- Preserve the existing bent-loop sliced comparisons and the exact repaired
  `overhang.stl` export. The raw open cube also exposes the planar square's
  triangulation choice, which needs the general hole triangulator.
