# Border welding before mesh orientation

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

## Deferred crack repair

After orientation, `repair_unit` calls `close_cracks` only if the mesh
is still open (`MeshRepair.cpp:1028-1065`). Reversible component merging,
exact stitching, and snapping followed by a second stitch
(`:634-643`) remain deferred. The two witnesses close before this point.
Existing boundary merging and hole filling remain available downstream.
The following notes describe the CGAL 6.2 calls for that later phase.

## `stitch_borders`, step by step

Entry: `stitch_borders(pmesh, np)` (`stitch_borders.h:1306-1522`)
collects border halfedges per face-connected component and stitches
each boundary cycle (`stitch_boundary_cycle`, `stitch_borders.h:1071-1120`:
first `zip_boundary_cycle`, then collect-and-stitch the remainder).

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

## `snap_borders`, step by step (self-snapping, constant tolerance)

Upstream passes a constant tolerance map, selecting the single-mesh
overload (`snap.h:1530-1548`): collect border halfedges, then
`snap_non_conformal(..., is_self_snapping=true)` (`snap.h:1216-1463`):

1. **Simplify borders — skipped.** `do_simplify_border` defaults to
   false and upstream passes no named parameters, so `simplify_range`
   (`snap.h:77-240`) never runs.
2. **Two-way vertex-vertex snapping** (`snap_vertices_two_way`,
   `snap_vertices.h:687-1379`): unique border positions are boxed by
   `1.01 * tolerance` (`snap_vertices.h:552-590`), intersecting box
   pairs are proximity-filtered to position pairs within the summed
   tolerances, grouped through `Unique_vertex` classes, and moved
   together; stitchable pairs and their vertices are reported as
   locked so the next phase does not re-split them
   (`snap.h:1363-1402`). Equal constant tolerances give a midpoint for a movable pair
   (`snap_vertices.h:969-975`).
3. **One-way vertex-edge snapping (A to B only)** — the B-to-A pass is
   skipped for self-snapping (`snap.h:1439-1445`). Each unlocked
   source border vertex is projected onto the closest target border
   edge (AABB search, `snap.h:959-1214`): candidates rank by
   anisotropic squared distance with the lambda-4 scalar-product
   tiebreak (`snap.h:332-349`); a vertex may move only within its
   tolerance (`snap.h:466`); the target edge is split at the
   projection and the source vertex moved onto it
   (`edges_to_split`, `snap.h:508-528`).

After snapping, upstream stitches again (`MeshRepair.cpp:642`).
Snapping itself never closes the mesh: the second stitch does.
