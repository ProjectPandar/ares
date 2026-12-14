# Spec — weld-border ladder and `close_cracks` phases on the sliced repair route

## Upstream boundary

Before units are formed, `repair_soup` runs the weld-border ladder
(`MeshRepair.cpp:455-497`, loop at `:1089-1100`): for tolerance
`t = 1e-4 * bbox_diagonal`, then `10t`, then `100t` while
`t <= 100 * tolerance`, weld border vertices (single-use-edge
endpoints) whose squared distance is at most the square of the
smaller per-vertex radius, where `radius[v]` starts at `t` and is
minimized with a quarter of every incident edge length
(`:461-467`); union-find roots at the smaller index (`:95-100`), so
coordinates never move. After every rung that welds anything,
`clean_soup` and `analyze_topology` re-run (`:1091-1095`); the loop
breaks when `open_fraction < 0.5` (`:1096-1097`, defined at `:239` as
integer-divided border-vertex count over unique edges). The welded
count feeds `stats.welded_vertices` (`:1094`); the sliced entry has
no stats consumer, so only the count's loop/gating effect is ported.

`repair_unit` (`MeshRepair.cpp:1028-1076`) orients the unit soup, then,
while the mesh is not closed, runs `close_cracks` (`MeshRepair.cpp:634-643`):

1. `PMP::merge_reversible_connected_components` (:636);
2. `PMP::stitch_borders` (:637);
3. if still open, `PMP::experimental::snap_borders` with a constant
   per-vertex tolerance map (:641), then `stitch_borders` again (:642).

Only if the mesh is still not closed does upstream merge duplicated
vertices in boundary cycles and fill holes (:1062-1065). The tolerance
is the soup-wide `1e-4 * bbox_diagonal(points)` computed at
`MeshRepair.cpp:1080`. This slice ports the weld-border ladder only (below); steps 2-3
(exact stitch, then snap + stitch) stay deferred — no measured
witness reaches `close_cracks` at the loader precision (see the
witness section) — as does step 1 (reversible-component merging).
All CGAL line references are to the 6.2 store headers the oracle
builds with (`stitch_borders.h`, `internal/Snapping/snap.h`,
`internal/Snapping/snap_vertices.h` under
`CGAL/Polygon_mesh_processing/`). The kernel is EPICK
(`MeshRepair.cpp:80`): point equality and predicates are exact on the
double points converted from the f32 load.

Prerequisite: orient-on-open from the winding slice must run first —
`orient_soup` (`MeshRepair.cpp:499-601`) twin parity assignment works
on open soups (boundary twins carry no constraint), and both CGAL
phases below assume consistently oriented faces around each border
halfedge. This slice stacks on that branch.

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
   (`snap.h:1363-1402`). The exact move target for a pair (which
   endpoint survives) is fixed by the grouping code in
   `snap_vertices.h:700-1100` and must be pinned against the witness
   during implementation; the measured witness below shows one
   endpoint surviving, not a midpoint.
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

## Witness: `target-zeronormal.3mf` (sliced route)

At the loader's f32 weld the mesh has 8 boundary edges forming two
four-point loops whose points are collinear on y=15 (z=+/-0.5,
x in {-0.417..., -1.8e-15, +1.8e-15, +0.417...}), plus 572
inconsistently wound edge pairs (measured in the triangulate-hole
premise, evidence `worker4/meshrepair-triangulate-hole-premise-1214/`).
Attribution (corrected during implementation): the slits are closed
by the weld-border ladder before orienting, not by snap. The ladder
radius at the epsilon vertices is `min(1e-4 * diag ~= 2e-3, 0.25 *
shortest incident edge ~= 0.417) ~= 2e-3`, dwarfing the 3.6e-15
separation; the union-find root is the smaller ITS index, which for
both loops is the -1.8e-15 vertex, and no coordinates move. Native's
repaired mesh accordingly contains only the -1.8e-15 endpoints at
y=15 (no 0.0 midpoint vertices, which vertex-vertex snapping with
its lambda=1/2 move (`snap_vertices.h:969-975`) would have produced,
and no +1.8e-15 vertices), with **zero added or removed triangles
and zero new vertices** (f32-exact triangle-set diff; the six faces
incident to the merged vertices carry the surviving -1.8e-15
coordinate in the decimal 3MF diff). After the ladder the mesh is
closed, orienting only flips the 572 inconsistent pairs, and
`close_cracks` is never entered. The sliced `--repair` G-code
differs from control (orientation flips), which is the parity
observable.

## Included and deferred behaviour

Included (this slice, stacked on orient-on-open):

- the weld-border ladder as written above, at the soup level: after
  the exact clean and before every orient/fill attempt (front takes
  included — closed parts have no border vertices, so the ladder's
  effective set is the remainder, matching upstream's
  take-closed-then-ladder order), with the ported clean re-run after
  every welding rung and provenance groups merged/dropped through
  each clean exactly as face groups merge there;
- `close_cracks` steps 2-3 are traced above but not ported: no
  witness reaches them yet (post-orient exact-coordinate border
  pairs across fan-split copies would be the first such case).

Deferred:

- `close_cracks` entirely (exact stitch, vertex-vertex snapping,
  vertex-edge snapping with edge splits): inputs whose cracks
  survive the ladder and orienting stay refused until a witness
  reaches the phase;
- `merge_reversible_connected_components` (`MeshRepair.cpp:636`);
- the `weld_border_vertices` tolerance ladder (`MeshRepair.cpp:455-497`,
  `:1089-1100`) — a soup-level phase before units, not part of
  `close_cracks`;
- raw/export routes for snapped outcomes (snapping moves vertices;
  the sliced route is the witness route, as for the earlier repair
  phases);
- `merge_duplicated_vertices_in_boundary_cycles` and hole filling
  after close_cracks (downstream phases, unchanged here).

## Order relative to neighbouring slices

Orient-on-open (winding slice) lands first: stitch/snap assume
consistent orientation. Duplicate cancellation / take-closed /
flat-drop (front slice) are soup-level and already applied before
units. After close_cracks, the existing filled-shell resolution
(`resolve.rs`) and planar/general fill phases run unchanged for
loops that remain open.
