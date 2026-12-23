# Border welding and crack repair

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Repair order

In `MeshRepair.cpp:1077-1103`, `repair_soup` computes the tolerance from
all input points, takes closed shells, then cleans and welds the remaining
soup before forming repair units. Ares shares the sliced and raw STL
repair entry in `project/export_stl/repair.rs`. Its closed-shell path in
`repair/front.rs` already separates the remainder. Apply the ladder in
`repair/weld_border.rs` to that remainder, or to the whole soup when no
shell was taken, before orientation or hole filling. This preserves the
whole-input tolerance and excludes taken shells from the edge counts.

1. Run the existing exact cleanup (`MeshRepair.cpp:368-452`). Drop
   collapsed faces and resolve duplicate groups. Compact vertices in
   first-use order so the smaller index in a weld identifies the same
   point as upstream. Retain the mapping to input vertices and source
   faces for export and paint annotations.
2. Count each unordered edge once (`:217-241`). The numerator of
   `open_fraction` counts edges used by one face. Only after counting
   these edges does upstream deduplicate their endpoints for welding.
   With no edges the fraction is zero.
3. Start at `1e-4 * bbox_diagonal`. For each vertex cap the radius at
   one quarter of its shortest incident edge. Search the containing grid
   cell and its 26 neighbours for border points within **both** radii
   (`:455-497`). Unite each matching pair under the smaller compact index
   (`:105-111`). The representative keeps its coordinates.
4. Count each non-root border vertex once and accumulate the count in
   `welded_vertices`. After every positive count, remap the faces, repeat
   cleanup including degenerate removal, compose the provenance groups
   and rebuild topology. After each attempt, stop when fewer than half
   the unique edges are open. Otherwise multiply the tolerance by ten,
   up to 100 times the initial value (`:1089-1098`).

## Sliced witnesses

In `target-zeronormal.3mf` two collinear slits at y=15 and z=±0.5
close in the first pass. Both surviving endpoints have x≈−1.78e−15.
Native keeps the 21,888 faces and adds no vertices. The closed soup
still needs winding repair. Its saved-volume slice differs from the
unrepaired control.

A second volume has an intact box beside six separated cube panels.
The first pass joins the front and back to the caps. The remaining
16 open edges among 26 unique edges require a wider tolerance for
the sides. Counting unique endpoints or including the intact box
would stop the ladder early. Both witnesses compare the repaired
slice with Native, including the complete G-code.

## Crack repair after orientation

When a mesh remains open after orientation or a fan cut, run
`close_cracks` (`MeshRepair.cpp:634-643,1059-1065`) before merging
repeated vertices within each boundary. In `project/export_stl/repair`,
`merge_vertices.rs` supplies the oriented boundaries. The new
`cracks` module fits between that reconstruction and duplicate merging.
Only remaining holes reach the existing filler. Keep face order and
paint origins across reversal, stitching and edge splits. Any failed
attempt must leave the caller's original coordinates intact.

### Reversible components

CGAL 6.2 `orientation.h:1456-1619` groups faces by shared edges. Within
each boundary cycle it filters every repeated undirected geometric edge.
Among the remaining directed edges, exactly two identical occurrences on
different components link those components. A same-component match or a
larger multiplicity excludes the affected cycles from reversal selection.
Take eligible components in decreasing face count, breaking ties by
component index. Reverse each still eligible neighbour, removing it from
consideration. The default face limit is zero (unlimited). Any reversal
triggers an internal stitch. Then run the unconditional first stitch of
`close_cracks`. A closed mesh skips snapping and the final stitch.

### Exact stitching

`stitch_borders.h:1329-1388,1438-1448` stitches each cycle first,
then matches across the surviving boundaries, then stitches the new
cycles again. Within a cycle, zip before collecting the remaining pairs
(`:1091-1116`).

1. **Zip within a cycle** (`zip_boundary_cycle`, `stitch_borders.h:892-1050`):
   walk the cycle; two consecutive border halfedges of the *same* cycle
   whose endpoints are geometrically equal in reverse order
   (`Equal_3`: exact double equality, `:941`) and whose edge is
   non-degenerate (`:942`) form a zip start. Expand outward pairing
   consecutive geometrically compatible halfedges (`:1009`), refusing
   to zip into the same face (`:967`) or through a degenerate edge.
   The kept halfedge of each pair is the keeper's choice
   (`Default_halfedges_keeper` returns the first, `:104-112`).
2. **Collect duplicated pairs** (`collect_duplicated_stitchable_boundary_edges`,
   `stitch_borders.h:386-470`, `fill_pairs` `:337-373`): border
   halfedges are keyed in a `std::map` by `Less_for_halfedge`
   (`stitch_borders.h:61-96`): endpoints unordered by `Less_xyz_3`,
   then lexicographic on the sorted point pair. The second halfedge
   with an equal key forms the only candidate pair; a third marks the
   pair non-manifold. A pair is stitchable only if exact endpoint
   equality holds crossed (`source(h1)=target(h2)` and
   `target(h1)=source(h2)`, `:360-361`) and the two halfedges do not
   belong to opposite sides of the same face (`:364-365`); per
   connected component, a pair is emitted only with its whole
   multiplicity class manifold (`:460-470`).
3. **Manifold filter** (`filter_stitchable_pairs`, `stitch_borders.h:687-792`):
   union-find the vertices each pair would merge; group incident
   halfedges by their post-merge master-endpoint pair. Any group with
   more than two halfedges, or two halfedges not both border edges,
   marks all its endpoint vertices unstitchable; pairs touching such
   a vertex are dropped and the union-find rebuilt (`:780-792`).
4. **Stitch** (`run_stitch_borders`, `stitch_borders.h:564-685`):
   process kept pairs in collection order — redirect the merged
   vertices' incident halfedges to the union-find masters
   (`:588-625`), relink next/prev across the pair (`:630-645`), splice
   the kept halfedge into the removed halfedge's face cycle
   (`:650-670`), remove the second halfedge's edge and the merged
   vertices (`:673-685`).

In welded-index space (the Ares loader has already welded exact-equal
f32 points) exact stitch pairs only arise between fan-split vertex
copies carrying identical coordinates; a boundary edge whose two
geometric copies are the same indexed edge is already internal.

### Self-snapping

The single-mesh overload in `internal/Snapping/snap.h:1530-1544` uses
the original soup tolerance for every vertex. Border simplification is
off. The following sequence uses CGAL's default isotropic metric.

1. Group border vertices by position, exclude self matches and pair the
   nearest available groups first. The maximum distance is half the sum
   of their tolerances. Equal tolerances place both groups at the midpoint.
   Skip a move that makes an incident triangle collinear. Lock stitchable
   edges and the shorter side of collinear pairs. Lock the matched vertices
   when both sides are collinear (`snap_vertices.h:217-265,762-817,894-1144`).
2. For each unlocked vertex, project to unlocked border segments excluding
   incident endpoints. A fourfold advantage in squared distance wins.
   Otherwise prefer the segment more parallel to the incoming edge
   (`snap.h:332-349,387-467,569-625,1006-1065`). Self-snapping uses one
   vertex-to-edge pass. Process split points along each edge, reprojecting
   as the segment shrinks. Keep a split only if it preserves the incident
   normals and produces nondegenerate triangles. Choose the diagonal by
   the dot product of the new face normals (`:725-929,1417-1448`).
3. Stitch again. Keep the surface mesh's representative halfedges for
   binary export (`MeshRepair.cpp:1175-1177`).

### Raw export witnesses and limits

On `duplicate-minimal.stl` one reversed component triggers a stitch that
reduces a seven-edge boundary to five. A single midpoint match moves 16
border vertices. All 16 holes close. The 48 resulting triangles belong to
16 flat shells. In a single STL with an additional closed tetrahedron,
only the tetrahedron survives. A second tetrahedron has a T-junction near
a long border. Projection, splitting and two stitches close it with six
faces. Compare both raw STL export modes with Native byte for byte.

Whole-volume failure and its warning belong to the raw export caller and
are deferred here. The existing hole triangulation and shell checks retain
responsibility for any remaining boundaries. General polygon-soup fallback,
self-intersection correction and independent repair-unit scheduling remain
outside this change.
