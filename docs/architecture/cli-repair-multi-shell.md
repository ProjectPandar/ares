# Spec — `--repair` admits crossing and nested multi-shell meshes

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

Under `--repair`, `exact_cleanup`
(`crates/ares-core/src/project/export_stl/repair.rs:8`, reached from
`project/domain/repair.rs:96` on the slice route and from
`project/export_stl.rs:310` on the export-STL route) already handles
the single-shell cleanup and the unchanged multi-shell classes. Two
remaining branches in `repair/multi.rs` still refuse inputs Native
resolves:

- `cross_check` refuses every pair of shells whose surfaces intersect
  or touch. Upstream `MeshRepair.cpp:900-974` (`resolve_shells`) marks
  such shells as crossing, keeps them as solid outward shells, and
  lets `repair_its` rebuild the mesh; crossing is not a refusal.
- `winding_number` estimates winding from a floating solid-angle sum
  and refuses when the sum is not close enough to an integer. Upstream
  instead classifies each non-crossing shell with
  `CGAL::Side_of_triangle_mesh` on the centroid of its largest-area
  face (`inner_sample`, `MeshRepair.cpp:886-897`) and a deterministic
  inside/outside decision per enclosing shell (`:952-967`).

The Native witness `r1-crossing-cubes.stl` (two closed outward cubes
`[0,10]^3` and `[5,15]^3`, 16 vertices, 24 triangles, 1284 bytes)
slices under Native `--repair` with exit 0. Repeated Native runs are
byte-stable after generated-comment and wall-clock normalization under
1 vs 4 CPUs, and export the same 1284-byte STL, so crossing shells are
admitted rather than a typed refusal.

## Included behavior

`exact_cleanup` keeps its signature and single-component path
byte-identical to slice 2a. When the faces partition into more than
one vertex-connected component (original indices, first-face order),
admission is a decision procedure over the per-component steps below,
derived from `MeshRepair.cpp::repair_its`:

1. Partition by vertex connectivity on original indices
   (`take_closed_shells` part definition, `MeshRepair.cpp:136-145,340-366`).
2. Per component, the existing exact cleanup scoped to that component:
   coincident-vertex merge to the lowest original index, degenerate
   drop, same-orientation duplicate drop, opposite-coincident refusal
   (`repair.rs:15-41` today, `clean_soup` upstream subset).
3. Per component, `closed_shell` (every edge twice in opposite
   directions, edge-connected, χ=2 with the component's used count).
4. Per component, flat check with `|signed volume|` against the
   existing dimension-scaled cutoff recomputed over the component
   (`MeshRepair.cpp:1120` uses absolute volume; required so an
   inverted inner shell is not flat-refused).
5. Per component, the slice-1/2a self-intersection decision: convex
   components admitted; non-convex components admitted only when
   their proper-intersection distinct-face count is zero or above
   the 5% widespread bail (`MeshRepair.cpp:858-862`), exactly as
   slice 2a at `:63-70`.
6. Per component, the weld-of-closed check (`repair.rs:71-76` scoped):
   cleaned faces differ from the component's original faces while the
   originals already form a closed shell → refuse.
7. Cross-component intersection: overlapping component bounding boxes
   are tested with the same exact proper-intersection test plus the
   closed-contact test as `surfaces_intersect` in
   `MeshRepair.cpp:938-948`. A hit marks **both** shells crossing; it
   is no longer a refusal.
8. Resolve classification (`MeshRepair.cpp:900-974`):
   - Sign per component from signed volume (`signed_volume`, `:838-847`):
     `-1` when negative, otherwise `+1`.
   - Enclosing candidates are shells whose bounding box contains the
     candidate shell's bounding box, excluding itself.
   - A crossing shell is a solid: its target orientation is `+1`.
   - For every non-crossing shell, take `inner_sample`: the centroid
     of the largest-area face (`:886-897`). For each enclosing shell
     `k`, test the sample with CGAL `Side_of_triangle_mesh` semantics
     (`ON_BOUNDED_SIDE` only; boundary is not bounded side). When
     bounded side, add `crossing[k] ? 1 : sign[k]` to `winding`.
   - `solid_outside = winding != 0`,
     `solid_inside = winding + sign[j] != 0`;
     `drop[j] = solid_outside == solid_inside`;
     `target[j] = solid_inside ? 1 : -1`.
   - Apply drops and reversals in original order (`multi/admit.rs`;
     `MeshRepair.cpp:1167-1180` rebuild order).
9. Side-of-mesh classification uses exact orientation predicates on
   the f64 sample/vertices, matching CGAL's vertical-ray traversal
   (`Point_inside_vertical_ray_cast.h` / `Ray_3_Triangle_3_traversal_traits.h`):
   ray starts at the sample along ±z based on the shell bounding-box z
   midpoint; projected triangle orientation, 3D orientation against the
   query, and edge orientations determine interior crossings; an
   intersection on a triangle, edge, projected edge line, degenerate
   projection, or coplanar ray is degenerate and retries with a
   deterministic generic ray; the parity of interior crossings is the
   bounded-side answer. `ON_BOUNDARY` and `ON_UNBOUNDED_SIDE` both map
   to not inside. Retry directions are deterministic, so the decision
   is independent of CPU count and wall-clock time.

Admission requires the decided result to be **unchanged**: every
component's cleaned faces equal its original faces. Crossing pairs are
kept, and other advances may still drop or reverse shells; when they
do, the rewritten result is exported in rebuild order. Unchanged
meshes are left untouched, matching Native's `stats.modified == false`
path (`MeshRepair.cpp:1081,1210-1211`).

## Named refusals (this slice)

Still refused, each with its existing or a new named reason:

- A component failing closed_shell, flat, or slice-1/2a intersection
  steps (existing reasons, scoped per component).
- Opposite-coincident faces within a component (existing reason).
- Weld-of-closed within a component (existing reason).
- A component whose exact cleanup changes its faces in a
  multi-component mesh: `STL repair requires unchanged shells in a
  multi-shell mesh`.
- A component that fails classification after admission (for example
  drop/reverse of a shell when the rewrite is unsupported): existing
  typed refusal paths, never a silent partial result.
- Non-finite vertices (unchanged; load routes refuse first, and
  `domain/repair.rs:79-85` is unchanged), facet-paint remap
  (`domain/repair.rs:49-55`, unchanged).

The old `cross_check` refusal (`STL repair requires intersection-free
shells in a multi-shell mesh`) and old solid-angle refusal
(`STL repair cannot classify a nested shell in a multi-shell mesh`)
are removed: Native accepts crossing and nested shells, so Ares must
not refuse them. No test asserts those refusals.

## Routes

- Slice route (`--repair --slice`): reached through
  `domain/repair.rs`; witnesses are the `cli_repair_sliced`
  comparisons on Native-resaved inputs, including crossing outward
  boxes and crossing inverted-shell variants.
- Export-STL route (`--repair --export-stl`): shares `exact_cleanup`
  (`project/export_stl.rs:310`); Native counterpart exists (repair
  transform before export). Mesh witnesses assert ordered-equal
  exported facets for crossing outward boxes, crossing with an
  inverted shell, and the inverted-inner case.
- Export-3MF route (`--repair --export-3mf`): Native applies the
  same repair transform before export (`OrcaSlicer.cpp:4909,5246-5261`,
  `Model.cpp:3029-3048`). Ares invokes `project.repair_volumes()` /
  `ImportedStl::repair_volume()` on every export-3MF sub-route
  (unsliced/sliced saved and plain 3MF, STL inputs;
  `docs/architecture/export-3mf-repair-routes.md`), so crossing/nested
  classification and shell rewrites reach this route too. Unchanged
  multi-shell cases pass unchanged; modified multi-shell cases that
  need a still-unimplemented repair class return the same typed
  `UnsupportedProjectFeature` refusal as the slice route instead of
  exporting the loaded mesh.

## Deferred (stays refused or out of scope)

- Multi-shell meshes needing unsupported per-component cleanup,
  closed-shell failure, flat components, or shell rewrite where the
  upstream CGAL renumbering cannot be reproduced. Every repair route,
  including `--export-3mf`, returns the named typed refusal rather
  than exporting the unchanged loaded mesh.
- Open shells, holes, mixed winding, components needing cross-shell
  welding to close — later families.
- Non-finite vertices on any route (row 12): no port; load refusal
  behavior is unchanged.
- Single-component meshes: behavior byte-identical to slice 2a.

## Witnesses

Parity in `cli_repair_sliced` and `export_stl` through Native resave,
both lanes: two crossing outward cubes and crossing boxes with one
inverted shell (classification/rewrite path), plus the existing nested
outward/mixed and disjoint-inverted witnesses. Existing repair cohort
(cube control, flipped cube, L-prism, U-prism, widespread corner,
folded cube, direct-STL route) unchanged.
