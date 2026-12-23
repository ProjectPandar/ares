# Spec — `--repair` fills exact-planar holes on the sliced routes only

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

After exact cleanup, the single-shell repair branch
(`crates/ares-core/src/project/export_stl/repair.rs`, `closed_shell`)
refuses every shell that is not already closed. The remaining census
refusals at the base are 249 `open_needs_close` inputs, of which 150 are
boundary-only (holes, consistently wound, no non-manifold edges).
Upstream closes such holes in `fill_holes`
(`MeshRepair.cpp:761-837`): boundary cycles are extracted, exact-planar
nested groups are filled first by `fill_planar_region`
(`MeshRepair.cpp:693-749`), and every remaining loop goes through CGAL
`PMP::triangulate_hole` (`MeshRepair.cpp:827-831`) with the 2D
constrained Delaunay phase always enabled. A planar loop therefore
takes the CDT2 path in `triangulate_hole`: its points are projected
onto their fitted plane and triangulated there, so the patch lies in
the loop plane.

## Why the triangulation choice cannot change sliced output

For a loop whose points lie in one plane, every triangulated patch
spans exactly the same planar region: the polygon bounded by the loop
in that plane. Slicing intersects mesh triangles with layer planes;
the intersection of a planar patch with a layer plane is determined
by the polygon outline in the loop plane (where the layer line crosses
the polygon boundary), never by which diagonals tile the interior.
Top/bottom surface classification likewise sees only the plane, its
normal, and the total covered area, all independent of the diagonal
choice. G-code is therefore invariant over all triangulations of a
planar patch, while exported meshes are not: an exported STL/3MF
writes the patch triangles themselves, so byte parity there requires
CGAL's exact connectivity. This slice exploits the first fact and
respects the second: the fill is wired only into the sliced repair
path, and the export routes keep refusing hole inputs.

Measurement behind the boundary (premise at the base commit):
Ares slicing byte-matches Native on both the open and the filled form
of the same mesh in every cross-checked representative, so slice
parity is exactly "produce the same filled surface". Horizontal-cap
fills leave G-code unchanged, but diagonal fills change it (one
representative: 10434 vs 5581 stripped G-code lines), which rules out
admitting the unfilled mesh. It does not rule out this slice: a
diagonal *planar* loop (a missing side face) is filled by the plane
polygon under any triangulation, and the side-face witness below
proves byte equality against Native's CDT2-filled mesh.

## Included behavior (shared repair path)

Wired through `project/domain/repair.rs` (`repair_geometry`), which
today calls the shared `exact_cleanup_indexed`. The sliced entry point
becomes: run the existing exact cleanup unchanged; only when it
refuses with the closed-shell reason, attempt the planar fill below on
the original faces; any other refusal (opposite-coincident faces,
multi-shell decisions, dirty multi-component shells) propagates as
today. `exact_cleanup` itself is untouched. The direct raw-STL
`--export-stl` route (`project/export_stl.rs:311`, direct call) keeps
its behavior, while every route using `project/domain/repair.rs`
(slicing, saved 3MF export, and the export-3MF routes documented in
`export-3mf-repair-routes.md`) shares this planar fill.

Planar fill admission, all on the cleaned faces (exact weld by
lowest original index, degenerate faces dropped, same-parity
duplicates dropped — the existing `cleaned_faces` semantics):

- one vertex-connected component over the cleaned faces;
- every undirected edge is used once (boundary) or twice in opposite
  directions (paired): no non-manifold edge, no inconsistent winding;
- at least one boundary edge, and every boundary vertex has degree
  two in the boundary graph (each hole is one simple cycle);
- every cycle is simple in projection onto its Newell plane and
  exact-planar: maximum distance from the Newell plane at most
  `1e-4 * bbox_diagonal` over used vertices, the `tolerance` scale of
  `fill_holes` (`MeshRepair.cpp:1080`, loop planarity `:777-779`);
- no cycle is nested inside another cycle of the same shell
  (coplanar point-in-polygon test); nested planar groups upstream
  belong to `fill_planar_region` and stay refused here;
- the fill is a deterministic ear-clipping triangulation of each
  cycle in its plane, oriented opposite the boundary edge directions,
  with the same cyclic rotation the existing cleanup applies to
  rewritten faces (`MeshRepair.cpp:1175-1177` export rotation, as
  already mirrored for welded faces).

After filling, the result must pass the same gates as the existing
admission: `closed_shell` (edge-paired, consistent, one component,
no pinched fan), the flat-shell volume cutoff, and the
self-intersection decision (non-convex shells with proper
intersections at or below 5% stay refused; the widespread bail is
unchanged). Failure of any check returns the original closed-shell
reason, so the refusal surface only shrinks by the admitted class.

Facet paint: the exact cleanup returns one provenance group per
output face (the source faces that mapped to it). Surviving faces
keep their group, so leaf facet paint transplants by provenance
(split paint and conflicting duplicate paint keep refusing, as on
the unchanged cleanup path). Filled faces have no source face and
carry an empty group: the annotation remap (`FacetsAnnotation::remap_onto`,
`group_leaf_entry` over an empty group yields no entry) leaves
them unannotated, and the face-property remap gives them the
default empty property. Upstream instead reassigns painting
geometrically through its saved state (`Model.cpp:3038-3045`,
`restore_painting` at `Model.cpp:2179-2202`); new faces there can
receive paint from neighbouring source triangles, which the
provenance remap does not reproduce.

## Deferred (stays refused)

- Non-planar loops (bent or curved), including the CDT2-eligible but
  non-exact-planar class: a faithful CDT2-connectivity port is the
  follow-up slice, with per-mesh proof against Native. (Shape of the
  class: a cube with top and one side face removed has one bent loop;
  upstream fills it, this port keeps refusing it.)
- Loops over the Delaunay/cubic fallbacks in `triangulate_hole`,
  fan fills, and nested planar groups (`fill_planar_region`).
- Inconsistent winding and non-manifold edges (orientation repair
  upstream, `orient_soup`/`orient_with_cgal`), multi-component shells
  with holes (the multi-shell unchanged requirement is untouched).
- Raw STL `--export-stl` export keeps refusing holes because it calls
  `project/export_stl.rs` directly. Upstream fills on all routes
  (`OrcaSlicer.cpp:5246-5261` transforms precede all actions), and the
  raw export boundary needs a faithful `triangulate_hole` port to
  close. `--export-3mf` routes use the shared repair path and admit
  exact-planar holes; non-planar loops remain deferred below.
- Tolerance crack welding (`close_cracks`, `weld_border_vertices`)
  and `merge_duplicated_vertices_in_boundary_cycles` beyond the
  exact weld: shells whose holes only appear after those steps keep
  refusing.

## Witnesses

Parity through Native resave (`compare_resaved`, `--repair --slice 1`)
in `cli_repair_sliced`, both lanes, on synthetic meshes spliced into
the tracked fixture member:

- cube with its top face removed (horizontal planar loop): admitted,
  G-code byte-equal to Native's filled slice;
- cube with one vertical side face removed (diagonal-in-plane planar
  loop whose fill the layer planes cross): admitted, G-code
  byte-equal — the triangulation-independence witness, since the
  ear-clipping diagonal need not be CGAL's;

Census reach of the admitted class at the base: 7 of the 249 remaining
refusals (2 distinct meshes, both horizontal caps in the corpus; the
synthetic side-face case has no corpus instance but is the same
admission predicate).
