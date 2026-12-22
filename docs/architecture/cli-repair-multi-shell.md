# Spec — `--repair` admits unchanged multi-shell meshes

## Gap

Under `--repair`, `exact_cleanup`
(`crates/ares-core/src/project/export_stl/repair.rs:8`, reached from
`project/domain/repair.rs:96` on the slice route and from
`project/export_stl.rs:310` on the export-STL route) refuses every
multi-component mesh at the one-soup check (`repair.rs:9-13`), while
Native admits the measured multi-shell classes unchanged: two disjoint
convex boxes, a closed box containing an inverted inner shell, and two
disjoint non-convex shells all export through Native `--repair`
ordered-equal to the resaved input in both lanes, with G-code equal to
the no-repair control. Ares slicing without `--repair` already matches
Native on these inputs; only the `--repair` admission is missing.

## Included behavior

`exact_cleanup` keeps its signature and its single-component path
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
7. Cross-component: any proper intersection between faces of
   different components refuses (`resolve_shells` crossing shells,
   `MeshRepair.cpp:938-948`, are not admitted).
8. Resolve classification (`MeshRepair.cpp:900-974`): per component,
   sign from signed volume; enclosing components by bounding-box
   containment; sample at the centroid of the largest-area face
   (`inner_sample`, `:886-897`); winding from enclosing signs;
   drop/reverse decided by the upstream formulas.

Admission requires the decided result to be **unchanged**: every
component's cleaned faces equal its original faces, and step 8 drops
and reverses nothing. Faces are then left untouched. This matches
Native's unmodified outcome, where `stats.modified` stays false and
the mesh is taken as-is (`MeshRepair.cpp:1081,1210-1211`).

## Named refusals (this slice)

Still refused, each with its existing or a new named reason:

- A component failing closed_shell, flat, or slice-1/2a intersection
  steps (existing reasons, scoped per component).
- Opposite-coincident faces within a component (existing reason).
- Weld-of-closed within a component (existing reason).
- A component whose exact cleanup changes its faces in a
  multi-component mesh: `STL repair requires unchanged shells in a
  multi-shell mesh`.
- Cross-component proper intersections: `STL repair requires
  intersection-free shells in a multi-shell mesh`.
- Step 8 would drop a component: `STL repair cannot remove a shell
  in a multi-shell mesh`; would reverse a component: `STL repair
  cannot reverse a shell in a multi-shell mesh`.
- Resolve sample on an enclosing surface (winding ambiguous):
  `STL repair cannot classify a nested shell in a multi-shell mesh`.
- Non-finite vertices (unchanged; load routes refuse first, and
  `domain/repair.rs:79-85` is unchanged), facet-paint remap
  (`domain/repair.rs:49-55`, unchanged).

No test asserts these refusals; they guard inputs outside the
measured unchanged classes without claiming parity for them.

## Routes

- Slice route (`--repair --slice`): reached through
  `domain/repair.rs`; witnesses are the `cli_repair_sliced`
  comparisons on Native-resaved inputs.
- Export-STL route (`--repair --export-stl`): shares `exact_cleanup`
  (`project/export_stl.rs:310`); Native counterpart exists (repair
  transform before export). Mesh witness: binary STL facet triples
  ordered-equal to Native for the inverted-inner case.
- Export-3MF route (`--repair --export-3mf`): Native applies the
  same repair transform before export (`OrcaSlicer.cpp:4909,5246-5261`,
  `Model.cpp:3029-3048`). Ares invokes `project.repair_volumes()` /
  `ImportedStl::repair_volume()` on every export-3MF sub-route
  (unsliced/sliced saved and plain 3MF, STL inputs;
  `docs/architecture/export-3mf-repair-routes.md`). Unchanged
  multi-shell cases pass unchanged; modified multi-shell cases that
  need a repair class this port does not implement return the same
  typed `UnsupportedProjectFeature` refusal as the slice route instead
  of exporting the loaded mesh.

## Deferred (stays refused)

- Multi-shell meshes needing any change: per-component cleanup,
  shell removal, shell reversal (above). Admitting a changed result
  would need Native's CGAL renumbering of a modified export
  (`MeshRepair.cpp:1165-1180`), which this port does not reproduce.
  Every repair route, including `--export-3mf`, returns the named
  typed refusal rather than exporting the unchanged loaded mesh.
- Crossing or touching shells (step 7 refusal).
- Flat components (upstream drops them at `:1120`; refusing matches
  today's single-shell refusal).
- Open shells, holes, mixed winding,components needing cross-shell
  welding to close — later families.
- Non-finite vertices on any route (row 12): no port; load refusal
  behavior is unchanged.
- Single-component meshes: behavior byte-identical to slice 2a.

## Witnesses

Parity in `cli_repair_sliced` through Native resave, both lanes:
two disjoint convex boxes; box with inverted inner shell; two
disjoint non-convex L-prisms. Mesh witnesses ordered-equal to
Native: export-STL facets and export-3MF mesh for the inverted-inner
case. Existing repair cohort (cube control, flipped cube, L-prism,
U-prism, widespread corner, folded cube, direct-STL route) unchanged.
