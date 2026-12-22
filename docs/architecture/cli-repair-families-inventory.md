# Mesh repair branches after the exact single-shell slice

This inventory covers `MeshRepair.cpp::repair_its` and the helpers it
calls in OrcaSlicer v2.5.0 (`src/libslic3r/MeshRepair.cpp`). It records
the Ares destination for every branch, which inputs Ares refuses, what
Native actually produces on measured fixtures, and which upstream
branches are excluded because they rely on undefined behaviour, crash
handling, or library nondeterminism.

## Routes and call sites

- `--repair` is a transform controlled by
  `OrcaSlicer.cpp:4909,5246-5259`. The transform loop runs before the
  action loop, so it also applies to `--export-stl` and `--slice`.
  Native repairs every volume of every object, logs a warning when
  `ModelVolume::repair` fails at default verbosity, and continues with
  the original volume.
- `Model.cpp:3029-3047` (`ModelVolume::repair`) delegates to
  `MeshRepair.cpp:1185-1213` (`repair_mesh`), keeps the input mesh when
  repair fails or `stats.modified` is false, and otherwise replaces the
  mesh and restores saved painting when `keep_painting` is true.
- `MeshRepair.cpp:1185-1213` (`repair_mesh`) returns true for empty
  indices without invoking repair; catches `CGAL::Failure_exception` and
  reports its message; reports `The mesh does not enclose any volume.`
  when `repair_its` returns false; logs the counters at info level; and
  assigns the rebuilt mesh only when `stats.modified` is set.
  `MeshRepairStats` (`MeshRepair.hpp:11-21`) tracks welded vertices,
  removed triangles, reversed shells, filled holes, removed shells,
  self-intersections, and `modified`; the CLI only acts on success and
  `modified`, with the counters used for diagnostic logging.
- `--info` works on the unrepaired model (`OrcaSlicer.cpp:6335-6340`).
  The only other `mesh.repair()` spelling at `OrcaSlicer.cpp:5217` is
  inside a disabled `#if 0` cut-grid branch.
  There is no implicit `MeshRepair.cpp` call during load. STL load runs
  the separate ADMesh repair path in `TriangleMesh.cpp:95-195`
  (`trianglemesh_repair_on_import`, entered from
  `TriangleMesh::from_stl` at `TriangleMesh.cpp:197-200` with the default
  `repair=true` at `TriangleMesh.hpp:102`), which is why its debug
  messages say
  `TriangleMesh::repair() started/finished`; its `RepairedMeshErrors`
  statistics are import-side diagnostics, separate from
  `MeshRepairStats`. Ares models that import path separately in
  `crates/ares-core/src/stl.rs`.
- Ares shares one repair entry between routes:
  `crates/ares-core/src/project/export_stl/repair.rs::repair_volume`
  is used by raw STL export (`project/export_stl.rs:297-310`) and by
  `project/domain/repair.rs::repair_geometry`, which serves the sliced
  routes and saved-project repair. The export-3MF route reuses the same
  repair entry at the project layer.

## Branch inventory

The steps below follow `repair_its` and `repair_soup` in execution
order. Upstream line numbers are from `src/libslic3r/MeshRepair.cpp`
unless another file is named.

### 1. `repair_its` input filter (`:1149-1183`)

1. Convert all vertices to `Point` (`:1150-1153`).
2. Copy only triangles whose three vertices pass `allFinite()`
   (`:1154-1160`); `dropped` records a size change (`:1161`).
3. Call `repair_soup` (`:1163`), OR `dropped` into `stats.modified`
   (`:1164`), and return early when repair failed or nothing changed
   (`:1165-1166`).
4. Otherwise rebuild the result from shells: `collect_garbage`, append
   vertices as f32, and emit each face in closing-halfedge order
   `(source(h), target(h), target(next(h)))` (`:1167-1180`).

Ares destination: `repair.rs::repair_volume`/`repair`, `points.rs`
(vertex and face order), `front.rs::take_closed_repair`, and the shared
`cleaned_faces`/shell checks. `clean_soup` and `repair_unit` changes are
in `repair.rs`, `front.rs`, `orient.rs`, `merge_vertices.rs`,
`degenerate.rs`, `planar.rs`, `cracks/`, `self_intersection.rs`,
`multi.rs`, and `resolve.rs`.

Refusal and measured behaviour:

- Non-finite triangle vertices are dropped by Native before any CGAL
  call. Ares rejects non-finite vertices earlier, at load/repair:
  `stl.rs:78-85,176-183`, `project/model_xml.rs:150-154`, and
  `project/domain/repair.rs:106-111` return typed errors. Measured
  `nonfinite_tetra` (5 vertices, one NaN triangle): on the raw STL
  route Native exports 284 bytes / 4 triangles (drops the NaN triangle),
  while Ares rejects the STL as malformed (`-6`); on the saved-3MF route
  both engines reject the file at load. This avoids sending non-finite
  coordinates into predicates and is a standing typed refusal, not a
  repair parity claim.
- `repair_its` returns an empty `result` and `repair_mesh` leaves the
  original mesh untouched whenever `!ok` or `!stats.modified`
  (`:1165-1166,1210-1211`). Ares returns `Failure::NoVolume` from
  `repair::repair` when no shell survives, restores the input
  vertices/faces, and treats it as an unchanged volume in
  `project/domain/repair.rs` and raw export (`export_stl.rs`).

### 2. `repair_soup` setup and closed shells (`:1077-1103`)

1. Compute one soup tolerance `1e-4 * bbox_diagonal(points)`
   (`:1079-1080`, helper `:162-168`). Ares
   `front.rs::soup_tolerance` and `weld_border.rs` use the same f64
   diagonal over f32 vertices.
2. `take_closed_shells` (`:340-366`) uses `analyze_topology`
   (`:217-252`) and vertex connectivity to remove closed, consistently
   wound, unpinched parts before soup cleanup, converting them with
   `soup_to_meshes(..., true)`/`extract_group` (`:266-300`). This avoids
   welding already-closed parts into coincident non-manifold junctions.
   Ares implements this in `front.rs::take_closed_repair`; parts whose
   exact faces are already closed are passed to the unchanged/fast paths,
   and taken shells precede the repaired remainder in output order.
3. `stats.modified = !triangles.empty()` after taking closed shells
   (`:1082`); if any soup remains, it is cleaned and repaired.

### 3. `clean_soup` and exact duplicates (`:368-453`)

1. `clean_soup` (`:421-453`) sorts vertices by `(x, y, z, original
   index)`, merges exact f32-equal positions onto the smallest original
   index, drops faces with repeated merged vertices (`:437-442`), calls
   `remove_duplicate_triangles`, then compacts vertices in first-use
   order (`:443-452`).
2. `remove_duplicate_triangles` (`:368-419`) groups coincident triangles
   by canonical vertex key sorted by `(key, original index)`. For a
   group with mixed parity, a strict majority parity keeps its first
   copy and removes the rest; an exact tie removes all copies, except
   that the first cancelled copy is restored when its vertex-connected
   region has no surviving face (`:382-417`).
3. Both sorts are `tbb::parallel_sort`, but each comparator ends with the
   original index (`:383,425`), so the resulting order is total and
   deterministic. `UnionFind::unite` (`:103-112`) always chooses the
   smaller index as root, making connectivity independent of union
   order.

Ares destination: `repair.rs::merged_indices` and
`repair.rs::cleaned_faces` implement the same exact weld, repeated-vertex
drop, majority/tie rule, and first-copy restoration. Existing parity
witnesses cover duplicate parity and tie behavior on both routes:
`cli_repair_majority_opposite_duplicate_saved_volume_matches_native`,
`cli_repair_tie_duplicate_in_surviving_region_saved_volume_matches_native`,
`cli_repair_tie_duplicate_own_region_saved_volume_matches_native`,
`cli_repair_stl_route_majority_opposite_duplicate_matches_native`,
`cli_repair_stl_route_tie_duplicate_in_surviving_region_matches_native`,
and `cli_repair_stl_route_tie_duplicate_own_region_matches_native`.
Native removes the duplicate copy in the majority/tie cases and both
engines produce byte-identical raw STL output for the synthetic export
witnesses; the existing `synthetic_3mf` export witness also measures a
5→4 triangle duplicate removal.

### 4. Border topology and welding ladder (`:207-252,455-497,1085-1103`)

1. `analyze_topology` (`:217-252`) counts edge uses, flags open faces
   (one use), bad faces (more than two uses or two uses in the same
   direction), pinched vertices (several fans), and collects unique
   border vertices. `open_fraction` is open edges over unique edges.
   Ares `weld_border.rs::analyze_topology` and
   `repair.rs::oriented_manifold`/`front.rs::take_closed_inner` provide
   the same predicates.
2. `weld_border_vertices` (`:455-497`) caps each vertex radius at
   `tolerance` and one quarter of its shortest incident edge, searches
   the 3×3×3 grid neighbourhood for border pairs within both radii, and
   unions them under the smaller root. The caller repeats cleanup and
   topology after every successful weld, stops when `open_fraction <
   0.5`, and multiplies tolerance by ten up to 100× the initial value
   (`:1085-1103`).
3. The grid sort (`:475`) includes the border vertex index and is
   deterministic. Ares `weld_border.rs::clean` mirrors the same ladder
   and radius rules. Existing measured witnesses
   `cli_repair_weld_border_slits_saved_volume_matches_native` and
   `cli_repair_weld_border_wider_gaps_beside_closed_box_matches_native`
   compare Native and Ares slicing; the close-cracks spec records the
   measured Native behaviour on `target-zeronormal.3mf` (two slits close
   on the first pass, 21,888 faces kept, no vertices added) and the
   wider-gap fixture (26 unique open edges need a wider tolerance).

### 5. Soup units and `repair_unit` (`:975-1075`)

1. `soup_units` (`:975-1018`) groups vertex-connected parts and merges
   open parts whose bounding boxes overlap after tolerance expansion into
   one repair unit. `repair_soup` computes units in parallel but stores
   each result at its unit index and appends in unit order (`:1103-1115`).
   Ares processes the welded remainder as one ordered stream and then
   separates/clamps shells in `orient.rs::closed_components`,
   `planar.rs::compact_largest`/`compact_units`, and `points.rs`; the
   exposed multi-shell open witnesses
   (`cli_repair_planar_two_shells_saved_volume_matches_native` and
   `cli_repair_box_and_holed_box_saved_volume_matches_native`) match
   Native on both slicing and export.
2. `repair_unit` (`:1028-1075`) extracts and reindexes the unit vertices
   (`extract_group`, `:266-284`). When `oriented_manifold` is false it
   runs `orient_soup` (`:499-601`); on failure it falls back to
   `orient_with_cgal` (`:255-263`) and `keep_input_orientation`
   (`:604-633`). Then it calls `close_cracks` when not closed
   (`:634-643,1059-1060`), `PMP::remove_degenerate_faces` (`:1061`),
   and, if still open, `merge_duplicated_vertices_in_boundary_cycles`
   (`:1064`), `fill_holes` (`:1065`), and another
   `PMP::remove_degenerate_faces` (`:1066`). Finally
   `remove_isolated_vertices`/`collect_garbage` run (`:1068-1069`), and
   closed units are split into shells with `split_shells` (`:302-336`).
3. Ares maps these steps to `orient.rs`, `cracks/*`, `degenerate.rs`,
   `merge_vertices.rs`, `planar.rs`, `cdt*.rs`, `cubic.rs`, `quad.rs`,
   `points.rs`, and `multi.rs`.

#### Orientation (`:499-633`)

`orient_soup` pairs edges used exactly twice as twins, records edges used
more than twice as cuts, assigns face flips by a stack DFS over twins,
votes each part by signed area (strict `< 0` reverses; a tie keeps the
seed sign), duplicates vertices for each fan split, and validates that
no cut edge survives in the same direction or the three-copy pattern.
Ares `orient.rs::twin_corners`, `assign_parity`, `fan_split`, and
`orient_cleaned` port the same parity/vote/fan-split steps, including
open-boundary orientation for the hole-fill path. Invalid cuts (where
upstream would call `orient_with_cgal`) remain a typed
`OPEN_SHELL` refusal instead of using the CGAL polygon-soup fallback;
`keep_input_orientation` is not ported. Existing winding/fan-split
witnesses compare Native and Ares on both closed and open flipped
inputs, including
`cli_repair_winding_*`, `cli_repair_open_flipped_face_saved_volume_matches_native`,
`cli_repair_stl_route_open_flipped_face_matches_native`, and the
inward-shell export witness.

#### Cracks (`:634-643,1059-1060`)

`close_cracks` runs `merge_reversible_connected_components`, then a first
`stitch_borders`; if still open it runs `experimental::snap_borders` with
the soup tolerance and a second `stitch_borders`. Ares ports reversible
component selection, exact cycle stitching, manifold filtering,
self-snapping, and projection in `cracks.rs` with `project.rs`, `snap.rs`,
and `stitch.rs`. Measured Native witnesses in
`docs/architecture/cli-repair-close-cracks.md`: on
`duplicate-minimal.stl` a reversed component reduces a seven-edge
boundary to five, one midpoint match moves 16 border vertices, and all
16 holes close into 48 triangles across 16 flat shells (only the
companion tetrahedron survives when present); a T-junction closes with
six faces. Export parity tests
`cli_repair_cracks_flat_fans_beside_solid_match_native` and
`cli_repair_cracks_t_junction_matches_native` compare raw STL bytes.

#### Degenerate faces (`:1061,1066`)

Upstream calls CGAL `PMP::remove_degenerate_faces` after crack repair and
again after hole filling (`MeshRepair.cpp:1061,1066`; header
`Polygon_mesh_processing/repair_degeneracies.h` in CGAL 6.2.1,
`remove_degenerate_faces` entry `:2018`). Ares
`repair/degenerate.rs::remove` ports the deterministic parts: remove
collinear/repeated-vertex faces in a border loop until stable, clear an
all-degenerate mesh, flip an isolated interior degenerate face across
its longest edge, and collapse a connected degenerate strip. It runs
after orientation (`orient.rs::orient_faces`), after crack repair in
boundary preparation (`merge_vertices.rs::prepare_split`), and after
hole filling (`planar.rs::fill_rings`). When border removal in
`prepare_split` leaves two border targets on one vertex so the face-list
boundary cannot form unique rings, the pre-removal faces and provenance
are restored and the existing open fill path classifies or drops flat
shells.

The port reproduces CGAL's halfedge connectivity, face anchors, and
`Surface_mesh` freelist recycling so face order and each triangle's
starting vertex match Native byte for byte:

- Isolated flip (`repair_degeneracies.h:2230-2305`) selects the longest
  edge using `Compare_distance_3` (`p1=target(halfedge(fd))`,
  `p2=target(next(halfedge(fd)))`, `p3=source(halfedge(fd))`; ties pick
  `p1p2`, then `p3p1`, then `p2p3`) and applies
  `Euler::flip_edge` (`Euler_operations.h:1854-1893`), whose anchor
  assignment gives the exact starting vertices Native exports.
- Connected degenerate strips (`repair_degeneracies.h:2310-2825`) are
  ported through the full branch: flood-fill `cc_faces` in face order,
  collect `boundary_hedges` and `inside_hedges`, verify the disk Euler
  relation, pick `ref_vertices` min/max with `Less_vertex_point`, build
  monotone `side_one`/`side_two`, sort unique boundary points, reject
  non-collapsible components (leaving their faces in place as CGAL
  does), relink boundary `next` pointers, remove CC faces/edges/inside
  vertices through the low-level `Surface_mesh::remove_face`
  (`Surface_mesh.h:1123`, reached via
  `graph_traits_Surface_mesh.h:503`) and `remove_edge`/`remove_vertex`,
  split both sides with `Euler::split_edge` (`:232`) and
  `Euler::split_face` (`:291`), and merge side-one vertices onto
  side-two vertices. New faces created by splitting an adjacent
  non-degenerate face inherit that face's provenance so paint remaps as
  on Native; removed strip faces drop their provenance.
- The degree-three cap-collapse block (`repair_degeneracies.h:2183-2210`,
  `remove_center_vertex` at `Euler_operations.h:1290`) is dead code in
  the shipped CGAL 6.2.1: `CGAL::is_border(vd, tmesh)` returns
  `std::optional<halfedge_descriptor>` (`helpers.h:64-79`), so the
  comparison `is_border(vd, tmesh) == GT::null_halfedge()` is always
  false. A probe of the cap fixture confirms `cond_eq_null=0` for every
  vertex, including the interior degree-three vertex, and Native takes
  the isolated-flip path instead of calling `remove_center_vertex`.
  Ares therefore does not port the unreachable cap collapse and matches
  Native's actual flip-then-fill output.
- Determinism: the strip branch iterates ordered sets and vectors in
  CGAL; parallel unit repair in `MeshRepair.cpp:1103-1115` stores each
  unit result at its index, so the output order is deterministic. Ares
  keeps all of these steps sequential.

Unported upstream branches remain typed refusals: non-finite input,
non-planar holes above 100 edges, CGAL local self-intersection
remeshing, and the polygon-soup orientation fallback.

Measured degenerate probes (all synthetic; bytes are complete binary STL
outputs; slice rows compare normalized G-code):

| Fixture | Native `--repair --export-stl` | Ares export |
|---|---|---|
| closed box with zero-area cap face (9v/14t) | 784 bytes, 14 triangles, SHA-256 prefix `baf241cb97d5f3dd` | identical bytes |
| open-top box with collinear border flap (9v/11t) | 684 bytes, 12 triangles, `784c69d333467b58` | identical bytes |
| tetrahedron + isolated collinear facet (7v/5t) | 284 bytes, 4 triangles, `59ea0d6561f5fcaa` | identical bytes |
| collinear 4-loop sheet + tetrahedron (8v/6t) | 284 bytes, 4 triangles, `921365ac189752a6` | identical bytes |
| open tetrahedron with degree-3 cap vertex on edge (5v/5t) | 384 bytes, 6 triangles, `4b97874d32cf7880` | identical bytes |
| open box with collinear top strip (12v/19t) | 1084 bytes, 20 triangles, `2ffef5197acc1783` | identical bytes |

Native keeps the closed zero-area shell as-is; on open flaps it removes
the degenerate face before filling the opening, on the collinear sheet
it falls back to a centroid fan around the loop (`fill_with_fan`,
`:751-759`), and on the collinear strip it collapses the connected
degenerate faces into a fan of the adjacent face across the strip
boundary (`strip_collapse`: faces `(A,BS1,Y)`, `(B,BS1,A)` and
`(X,BS1,B)`). The cap fixture takes the flip path: Native exports
`(p,q,b)`, `(p,b,c)`, `(p,c,a)`, `(q,p,a)`, `(q,c,b)` and fills the
remaining hole, matching Ares after the anchor fix. On `--slice`,
`strip_collapse` produces matching G-code (4539 lines) and
`cap_collapse` both engines exit 156 with the empty-first-layer
diagnostic. New parity tests on both routes:
`cli_repair_closed_zero_area_face_saved_volume_matches_native`,
`cli_repair_open_top_degenerate_flap_saved_volume_matches_native`,
`cli_repair_isolated_collinear_facet_saved_volume_matches_native`,
`cli_repair_collinear_loop_centroid_fan_saved_volume_matches_native`,
`cli_repair_cap_collapse_saved_volume_matches_native`,
`cli_repair_strip_collapse_saved_volume_matches_native`, and
`export_stl_repair_{closed_zero_area_face,open_top_degenerate_flap,isolated_collinear_facet,collinear_loop_centroid_fan,cap_collapse,strip_collapse}_matches_native`.

#### Hole filling (`:664-837`)

`fill_holes` (`:761-837`) extracts boundary cycles, computes Newell
normals/offsets and planarity with the soup tolerance, groups opposing
coplanar nested loops by bounding-box containment, orders the widest
loop first, and calls `fill_planar_region` (`:693-748`). That region
filler uses a 2D constrained Delaunay triangulation (`Cdt`, `:655-661`),
`mark_nesting` from infinity (`:664-690`), retains odd nesting faces in
triangulation order, checks orientation against all border edges, and
adds the patch atomically; a failed group leaves loops for individual
filling.

For each remaining loop it calls `PMP::triangulate_hole` with
`use_2d_constrained_delaunay_triangulation(true)`,
`use_delaunay_triangulation(size > 100)`, and
`do_not_use_cubic_algorithm(size > 200)` (`:827-831`), then
`fill_with_fan` around the centroid when the patch is empty and the
border halfedge still exists (`:751-759,832-833`).

Ares behavior and destination:

- `planar.rs::fill_planar_holes`/`fill_rings`/`region`, `cdt.rs`
  implement the planar grouping and nested-region CDT.
- `cdt2.rs::hole_patch` implements the projected constrained Delaunay
  path for loops whose fitted-plane check passes (`cdt2.rs::planar`,
  mirroring `is_planar_2`; the centroid is accumulated as a sum then
  divided, matching CGAL's `CGAL::centroid`). It traces faces in
  `Tracer_polyhedron` order (`:1522-1546`) and validates each triangle
  with `quad.rs`.
- For loops with at most 100 edges, `cdt2.rs` falls back to
  `cubic.rs::fill` (3D minimum max-dihedral/area search, CGAL
  `Triangulate_hole_polyline.h:1190-1271`), then `planar.rs` uses
  `centroid_fan`.
- For loops above 100 edges, a successful projected CDT2 patch is still
  used (deterministic). If the projected attempt fails, `cdt2.rs` returns
  `None` and `planar.rs` refuses the loop (`OPEN_SHELL`) rather than
  calling the 3D Delaunay search (`MeshRepair.cpp:825-831`), whose output
  varies from run to run. Measured: a planar 101-edge bucket matches
  Native exactly after the centroid fix on both routes (export 20184
  bytes / 402 triangles, SHA prefix `602523c2d49bc337`; slice `rc=0`,
  8939 lines, header-only raw SHA difference); a wavy 101-edge bucket
  is filled by Native (export 20184 bytes / 402 triangles,
  `47a9fbf0d8a2172f`; slice `rc=0`, 9200 lines) while Ares returns the
  typed `OPEN_SHELL` refusal on both routes. New tests:
  `cli_repair_flat_101_edge_hole_saved_volume_matches_native` and
  `cli_repair_planar_large_hole_stl_matches_native`.
- After filling, Ares calls `degenerate::remove` (`fill_rings`) and
  compacts/reorders vertices and shells with `points.rs` and
  `planar.rs::compact_largest`, matching the closing-halfedge rotation
  used by `repair_its:1167-1180`.

Other measured hole witnesses already ported are listed in
`docs/architecture/cli-repair-planar-hole-fill.md`,
`cli-repair-general-cdt.md`, `cli-repair-cdt2-hole-fill.md`, and
`cli-repair-cubic-hole-fill.md`; their parity tests cover planar top and
side holes, stacked bent quadrilaterals, the planar frame annulus, and
the cubic block-hole family on both routes.

### 6. Flat-shell drop (`:1117-1125`)

For each shell, upstream drops it when `number_of_faces() < 4` or
`|signed_volume| <= 0.1 * tolerance * area`, where `tolerance` is the
whole-input soup tolerance. Ares implements the same cutoff in
`front.rs::shell_is_flat`/`soup_tolerance` and the absolute-volume check
in `multi.rs::shell_measure` and `front.rs::admitted_shells`. Existing
slice and export tests (`cli_repair_flat_shell_beside_voluminous_*`)
compare a flattened companion shell beside a voluminous box; the
all-degenerate two-triangle input measures both engines leaving the
original mesh unchanged (`rc=0` export 184 bytes / 2 triangles;
`--slice` exits 206 with the no-layer diagnostic).

### 7. Local self-intersections (`:850-874`)

`remove_local_self_intersections` collects CGAL self-intersection pairs,
sorts the involved face set, and leaves the shell unchanged when
`20 * faces.size() > number_of_faces` (`:856-862`). Otherwise it calls
`PMP::experimental::remove_self_intersections(faces, shell,
preserve_genus(false))`, collects garbage, and keeps the result only if
it is a valid closed mesh with signed-volume change at most
`1e-3 * |volume|`; otherwise it restores the backup (`:864-873`).
Returned pairs lead to `split_shells` and flat-piece removal
(`:1126-1136`).

Ares uses exact proper intersection predicates in
`self_intersection.rs` (`proper_intersecting_faces`, exact integer/f64
orientation signs). A convex shell skips the check; a non-convex shell
with any proper intersections involving at most 5% of faces is refused
with `STL repair requires a self-intersection-free shell`. When proper
intersections exceed 5% of faces, Ares mirrors the upstream bail and
admits the shell unchanged instead of remeshing. The local
`PMP::experimental::remove_self_intersections` repair branch is not
ported; it is a typed refusal rather than a partial remesh.

Measured widespread witness `local_self_intersection` (subdivided box,
602 vertices / 1200 triangles): Native and Ares both export 60084 bytes /
1200 triangles with SHA prefix `a194020d0ba97d24`; the exported triangle
sequence is ordered-equal to the input after accounting for the 3MF
placement translation `(100, 100, 15)`. Slice both `rc=0` with 8221
lines. Existing slice tests `cli_repair_folded_cube_saved_volume_matches_native`
and `cli_repair_widespread_corner_saved_volume_matches_native` cover the
same bail on corpus-like fixtures.

### 8. Shell resolution (`:900-974`)

`resolve_shells` builds per-shell bounding boxes and signs from signed
volume, finds overlapping/enclosing boxes (`overlapping_boxes`,
`:152-160`), builds AABB trees before parallel intersection queries
(`:927-936`), marks crossing shells (`surfaces_intersect`, `:876-884`),
and samples the largest-area face centroid (`inner_sample`, `:886-897`)
to compute winding from enclosing shells. Crossing shells stay solid
(target +1); otherwise `solid_outside = winding != 0`,
`solid_inside = winding + sign != 0`, `drop = solid_outside ==
solid_inside`, and target sign is +1 if `solid_inside` else -1; shells
with target != sign are reversed (`:952-971`). `stats.modified` is set
for removed/reversed shells or self-intersections (`:1144`).

Ares destination: `multi.rs::classify_shells/classify_filled/classify`,
`crossing_of`, `cross_check`, `enclosing_winding`, `sample_point`, and
`winding_number`, applied by `resolve.rs::resolve_admitted`,
`orient.rs`, and `multi/admit.rs::admit_unchanged`. Unchanged closed
shells classified by `resolve_shells` are rewritten instead of refused:
`admit_unchanged` emits surviving shells in first-face order, drops
removed shells with their vertices and provenance, rotates kept faces to
CGAL's closing-halfedge anchor (`rotate_right(1)`), swaps the second and
third corners of reversed shells, and records each surviving shell's
sorted original vertex indices through `points::Order::taken`, matching
`extract_group`/`repair_its` rebuild order (`MeshRepair.cpp:952-971,
1140-1180`). Typed refusals still protect ambiguous or crossing
classifications: `STL repair cannot classify a nested shell in a
multi-shell mesh` when a sample lies on a surface and `STL repair
requires intersection-free shells in a multi-shell mesh` for crossing
shells on the unchanged multi-shell admission path.

Measured multi-shell rewrite witnesses (complete binary STL, slice
G-code compared after repair): nested outward boxes (16 vertices /
24 triangles) drop the inner shell, exporting 684 bytes / 12 triangles
with SHA prefix `e74deb29f2d9a76d`; two disjoint boxes with the second
wound inward reverse that shell, exporting 1284 bytes / 24 triangles
with SHA prefix `4ebbec04995f12cc`; three nested boxes with the middle
and inner shells wound inward keep the middle inverted and reverse the
inner, exporting 1884 bytes / 36 triangles with SHA prefix
`35f768c3d79cf1d0` and matching 4941-line slice G-code after the
rewrite; interleaved input produces identical bytes because shell
grouping and per-shell vertex sorting are deterministic. New tests
`cli_repair_nested_outward_shell_removed_matches_native`,
`cli_repair_disjoint_inverted_shell_reversed_matches_native`,
`cli_repair_nested_mixed_shell_rewritten_matches_native`,
`cli_repair_export_stl_nested_outward_shell_removed_matches_native`,
`cli_repair_export_stl_disjoint_inverted_shell_reversed_matches_native`,
and
`cli_repair_export_stl_nested_mixed_shell_rewritten_matches_native`
cover both routes; existing multi-shell witnesses cover two disjoint
boxes, an inverted inner shell, and two L-prisms on both routes
(`cli_repair_two_boxes_*`, `cli_repair_inverted_inner_*`,
`cli_repair_two_l_prisms_*`,
`cli_repair_export_stl_inverted_inner_matches_native`, and
`cli_repair_stl_route_disconnected_*`).

### 9. Empty result and failure (`:1144-1213`)

If no shells remain after resolution, `repair_soup` returns false,
`repair_its` returns false without rebuilding `result`, and `repair_mesh`
returns false with `The mesh does not enclose any volume.`. Ares returns
`Failure::NoVolume` from `repair.rs` and leaves the original volume
untouched; `domain/repair.rs` and raw export treat that as an unchanged
volume. Existing no-volume witnesses and typed refusals are documented
in `docs/architecture/cli-repair-saved-no-volume.md`.

## Ares refusal map

The shared repair entry (`repair.rs` and its submodules) rejects these
cases with typed unsupported-feature errors instead of retrying through a
different algorithm:

- `STL repair requires one closed consistently wound shell after exact
  cleanup` (`repair.rs::OPEN_SHELL`): failure from exact single-shell
  closure (`repair.rs::exact_single`), closed-shell takes
  (`front.rs::take_closed_repair`), orientation (`orient.rs::orient_faces`),
  crack and boundary reconstruction (`merge_vertices.rs::prepare_split`),
  hole filling (`planar.rs::fill_rings`), and admitted-shell checks
  (`front.rs::admitted_shells`). It covers open, non-manifold, or
  unfillable inputs that the ported orientation, crack, and hole paths
  cannot close.
- `STL repair requires one vertex-connected input shell`
  (`repair.rs::exact_single`): guard for a face set that is not one
  vertex-connected soup before multi-shell admission takes over.
- `STL repair requires an outward convex shell enclosing volume`
  (`repair.rs::exact_single`, `multi.rs::build_shell`): a closed component
  fails the volume/flat check; flat-only input later falls back to shell
  taking and the no-volume outcome instead of writing a zero-volume mesh.
- `STL repair cannot weld an already closed indexed shell`
  (`repair.rs::exact_single`, `orient.rs::orient_faces`,
  `multi/admit.rs::admit_unchanged`): cleanup would rewrite a shell whose
  indices already close consistently; upstream keeps such shells on the
  closed-shell path.
- `STL repair requires a self-intersection-free shell`
  (`repair.rs::exact_single`, `front.rs::admitted_shells`,
  `multi.rs::build_shell`): a non-convex shell has proper intersections
  involving at most 5% of faces, where upstream would call
  `PMP::experimental::remove_self_intersections`; that experimental
  remesher is not ported.
- Multi-shell admission refusals in `multi.rs` / `multi/admit.rs`:
  `STL repair requires unchanged shells in a multi-shell mesh` when
  exact cleanup would modify a component that was not already closed;
  `STL repair requires intersection-free shells in a multi-shell mesh`
  for crossing shells; `STL repair cannot classify a nested shell in a
  multi-shell mesh` when the winding sample lies on a surface.
- Load and route integration refusals: `mesh repair refuses non-finite
  vertices` (`project/domain/repair.rs::repair_geometry`, alongside finite
  checks in `stl.rs:76-88,175-185` and `project/model_xml.rs:145-155`),
  and `mesh repair cannot remap facet paint state of a modified volume`
  (`project/domain/repair.rs`) when a modified volume's per-face paint
  provenance cannot be represented.

## Nondeterminism and UB exclusions

- **Large non-planar holes (>100 edges):** `PMP::triangulate_hole` enables
  the 3D Delaunay search for `size > 100` (`MeshRepair.cpp:827-831`), and
  upstream's own comment at `:825` states the search among Delaunay
  triangles varies between runs. Ares refuses loops whose projected CDT2
  fails and whose size is above 100, while keeping deterministic
  projected CDT2 patches for planar large loops. Measured `flat_hole_101`
  (now matching) versus `wavy_hole_101` (refused) is recorded above.
- **Non-finite input:** Native drops triangles containing non-finite
  vertices in `repair_its:1154-1160` before predicates. Ares rejects
  non-finite vertices at load/repair (`stl.rs`, `model_xml.rs`,
  `domain/repair.rs`) with typed errors instead of admitting NaN/Inf
  into orientation and triangulation predicates. Measured
  `nonfinite_tetra` above.
- **Local CGAL self-intersection remeshing:** `experimental::
  remove_self_intersections` (`:866`) is an experimental remesher with
  exception/rollback handling. Ares does not port it; inputs with a
  small local proper-intersection set are typed-refused, while the
  upstream widespread (>5%) bail is mirrored and measured.
- **CGAL polygon-soup orientation fallback:** `orient_with_cgal`
  (`:255-263`) and `keep_input_orientation` (`:604-633`) are not ported;
  invalid cuts from `orient_soup` refuse with `OPEN_SHELL` rather than
  relying on the fallback's arbitrary per-part orientation and area-vote
  tie behavior.
- **TBB scheduling does not make these branches nondeterministic:**
  `UnionFind::unite` chooses the smaller root, parallel sorts include the
  original index tie-break (`:383,425,475`), `soup_to_meshes` writes
  `meshes[i]`, `resolve_shells` writes indexed arrays, and AABB trees are
  fully built before queries (`:927-936`). `PMP::self_intersections`
  pair order is parallel, but upstream immediately folds it into a
  `std::set<Face>` for the threshold/remesh input and only counts pairs
  for statistics; Ares counts distinct properly intersecting faces with
  order-independent OR accumulation. `mobius_strip` (14v/14t,
  non-orientable/open) measures both engines returning the no-layer
  slice result (rc 206) and identical 784-byte / 14-triangle raw export
  output.

## Test coverage by family

| Family | Slice witness(es) | Export-STL witness(es) |
|---|---|---|
| Open edges / holes | `cli_repair_planar_top_hole_*`, `cli_repair_planar_side_hole_*`, `cli_repair_bent_quad_*`, `cli_repair_flat_101_edge_hole_*`, `cli_repair_cubic_*` | `cli_repair_planar_frame_stl_matches_native`, `cli_repair_planar_large_hole_stl_matches_native`, `cli_repair_stl_route_open_flipped_face_matches_native`, `cli_repair_stl_route_concave_hexagon_matches_native`, `cli_repair_cubic_*_raw_matches_native`, `export_stl_retains_open_*` |
| Flipped normals | `cli_repair_winding_*`, `cli_repair_open_flipped_face_*`, `cli_repair_open_odd_*` | `cli_repair_stl_route_open_flipped_face_matches_native`, `cli_repair_export_stl_inverted_inner_matches_native`, `cli_repair_stl_route_disconnected_inward_matches_native` |
| Multi-shell | `cli_repair_two_boxes_*`, `cli_repair_inverted_inner_*`, `cli_repair_two_l_prisms_*`, `cli_repair_planar_two_shells_*`, `cli_repair_nested_outward_shell_removed_matches_native`, `cli_repair_disjoint_inverted_shell_reversed_matches_native`, `cli_repair_nested_mixed_shell_rewritten_matches_native` | `cli_repair_export_stl_inverted_inner_matches_native`, `cli_repair_export_stl_nested_outward_shell_removed_matches_native`, `cli_repair_export_stl_disjoint_inverted_shell_reversed_matches_native`, `cli_repair_export_stl_nested_mixed_shell_rewritten_matches_native`, `cli_repair_stl_route_disconnected_*`, `cli_repair_stl_route_flat_shell_beside_voluminous_matches_native` |
| Degenerate facets | `cli_repair_{closed_zero_area_face,open_top_degenerate_flap,isolated_collinear_facet,collinear_loop_centroid_fan,cap_collapse,strip_collapse}_saved_volume_matches_native` | `export_stl_repair_{closed_zero_area_face,open_top_degenerate_flap,isolated_collinear_facet,collinear_loop_centroid_fan,cap_collapse,strip_collapse}_matches_native` |
| Duplicates | `cli_repair_{majority_opposite_duplicate,tie_duplicate_in_surviving_region,tie_duplicate_own_region}_saved_volume_matches_native` | `cli_repair_stl_route_{majority_opposite_duplicate,tie_duplicate_in_surviving_region,tie_duplicate_own_region}_matches_native`, `cli_repair_removes_redundant_geometry_before_binary_export` |

All parity tests run live Native through the seeded/official runner and
compare exit status, streams, inventory/report, and normalized G-code or
binary STL bytes; every listed test is active rather than skipped when
the Native runner environment is configured.

## Deferred refusals

The remaining typed refusals are deliberate and documented rather than
silent fallbacks: non-finite vertices; local self-intersection remeshing
within the 5% threshold; invalid orientation cuts needing CGAL
`orient_polygon_soup`; non-planar holes above 100 edges needing the 3D
Delaunay search; and facet-paint remaps that cannot be represented by
per-output-face provenance.
