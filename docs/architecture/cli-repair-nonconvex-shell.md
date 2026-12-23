# Spec — `--repair` admits non-convex closed shells proven intersection-free

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

Under `--repair`, `exact_cleanup`
(`crates/ares-core/src/project/export_stl/repair.rs:6`, reached from
`project/domain/repair.rs:96` on the saved/direct slice routes) refuses every
non-convex closed shell at the `outward_convex` gate (`repair.rs:46-49,122`),
while Native accepts it: upstream `repair_its` extracts already-closed
oriented shells unchanged (`MeshRepair.cpp:340-366` `take_closed_shells`,
called at `:1081`) and the measured non-convex L-prism slices byte-identical
with and without `--repair` in both lanes (sizing premise
the sizing premise, measurement (b)).

## Hard condition

Removing the convexity gate alone would admit closed shells **with local
self-intersections** unchanged, where upstream step 6
(`remove_local_self_intersections`, `MeshRepair.cpp:850-874`) repairs the
mesh. That silent divergence is not allowed. Slice 1 therefore admits a
non-convex closed shell only when it is **proven free of self-intersections**
by an exact triangle-triangle test; otherwise it stays refused with a named
reason, deferred to the later self-intersection slice.

## Upstream cite

- `src/libslic3r/MeshRepair.cpp:340-366` — `take_closed_shells`: parts with
  no open/bad faces and no pinched vertices are taken as closed shells.
- `src/libslic3r/MeshRepair.cpp:850-874` — `remove_local_self_intersections`:
  `PMP::self_intersections` (CGAL AABB tree over the exact-predicates
  EPICK kernel, `:83`); pairs covering >5% of faces bail out ("widespread
  overlaps are left to slicing", `:848-859`); removal is guarded by validity,
  closedness, and volume preservation (`:866-871`).
- `src/libslic3r/MeshRepair.cpp:1119-1143` — per-shell post step this slice
  mirrors negatively: shells Native would leave to slicing (widespread
  overlaps) are also left admitted here only when intersection-free — no,
  widespread intersections remain refused under this slice's named reason
  (see Deferred); the guard asymmetry is recorded in the slice premise.

## Included behavior

- `exact_cleanup` drops the convexity half-plane test. Admission for a
  single-shell cleanup becomes: one vertex-connected component
  (`one_soup`), closed oriented χ=2 shell (`closed_shell`: every edge
  exactly two faces in opposite directions, edge-connected), existing
  flat-volume cutoff, **and** either convex (today's fast path, unchanged
  result) or proven self-intersection-free by the exact test below.
- Self-intersection proof: for every pair of faces whose bounding boxes
  overlap, an exact proper-intersection test (orientation signs evaluated
  exactly from the f32 inputs by integer determinant arithmetic, with an
  f64 error-bound fast path — the EPICK predicate contract). Proper means
  crossing interiors: strict edge/triangle crossings and positive-area
  coplanar overlap; shared-edge/shared-vertex contact between adjacent
  faces is not an intersection. Pairs are enumerated through a spatial
  hash over face bounding boxes, not an O(n²) scan.
- Refusal: a closed shell that is non-convex **and** has at least one
  proper self-intersection refuses with reason
  `STL repair requires a self-intersection-free shell`.
- Convex shells take today's path unchanged (including flipped-winding
  convex shells, admitted today and byte-equal to Native).

## Deferred (stays refused after this slice)

- Multi-shell meshes (`one vertex-connected input shell`) — slice 2.
- Open shells / holes (`one closed consistently wound shell`) — slice 3.
- Local self-intersections are **refused**, not repaired (named reason
  above) — slice 5. Widespread self-intersections likewise refuse here
  even though upstream leaves them to slicing; recorded asymmetry.
- Opposite-coincident face pairs, weld-of-closed-shell, non-finite
  vertices, facet-paint remap — unchanged refusals.

## Failure mode

Refusal (existing `map_err` abort), not upstream warn-and-continue
(`OrcaSlicer.cpp:5253-5256`). This slice changes only which closed shells
are admitted; the warn-and-continue policy decision is deferred to its
own premise and is not assumed here.

## Witnesses

Parity (both lanes, full G-code) in `cli_repair_sliced`:
non-convex L-prism saved volume; U-profile prism saved volume resaved
through Native (`--export-3mf`) before slicing; cube control; flipped
cube control. The named self-intersection refusal carries no parity
witness in this slice (it refuses input Native's step 6 repairs); the
later self-intersection slice owns that witness. The pre-existing
`cli_repair_refuses_nonconvex_saved_volume` assertion (Ares refuses input
Native accepts) is replaced by the L-prism parity witness.
