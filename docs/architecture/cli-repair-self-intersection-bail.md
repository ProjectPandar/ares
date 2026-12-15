# Spec — `--repair` admits closed shells whose overlaps upstream leaves to slicing

## Gap

Under `--repair`, a non-convex closed shell with proper
self-intersections refuses with "STL repair requires a
self-intersection-free shell" (`crates/ares-core/src/project/export_stl/repair.rs`),
even where upstream changes nothing. Upstream
`remove_local_self_intersections` (`src/libslic3r/MeshRepair.cpp:850-874`)
collects intersecting face pairs with CGAL
`PMP::self_intersections` and returns without modifying the shell when
the distinct intersecting faces exceed 5% of the shell's faces
(`20 * faces.size() > shell.number_of_faces()`, `:858-862`; "Widespread
overlaps are left to slicing"). The mesh then reaches slicing unchanged
(the per-shell post step at `:1119-1143` keeps it as-is).

## Contact at a shared vertex

CGAL 6.2 uses the EPICK kernel
(`CGAL/Exact_predicates_inexact_constructions_kernel.h:55–70`).
Its exact 3D orientation predicate evaluates the sign of the determinant
of the three differences from the first point
(`CGAL/Cartesian/function_objects.h:4116–4133` and
`CGAL/predicates/kernel_ftC3.h:118–126`). When the query equals a
triangle vertex, the determinant has a zero column or two identical
columns. Its sign is exactly zero.

In `repair/self_intersection.rs`, `orient3d_sign` returns zero for that
coordinate equality before any arithmetic. This keeps a rounding residue
at a shared vertex from turning contact into an apparent piercing.
`CGAL/Polygon_mesh_processing/self_intersections.h:215–305` still
checks for overlap across a shared edge and tests the opposite segments
of triangles that share a vertex. Keep the proper-intersection tests and
the 5% threshold unchanged.

With exact predicates, strict edge piercings, vertices strictly inside
the other triangle and positive-area coplanar overlaps count toward
CGAL's intersecting pairs. CGAL also counts some boundary contacts.
The proper-pair count can therefore miss a widespread overlap near the
threshold. On other degenerate inputs the checked `i128` determinant can
still return `None`. Its fallback to the floating sign is inexact and
may misclassify pairs. Wider exact arithmetic remains deferred.

Native-resaved `object-layer-profiles/dome.3mf` and
`object-layer-profiles/tree-support-dome.3mf` have no intersecting
pairs. Compare the full ordered plate G-code from the CLI and the public
repair and slice API with Native under `--repair --slice 1`. The folded
cube continues to exercise genuine widespread intersections.

## Included behavior

- In `exact_cleanup`, a non-convex closed shell (the existing
  one-component, closed-oriented, χ=2 and flat-volume conditions
  unchanged) is admitted unchanged when the count of distinct faces in
  proper intersections satisfies `20 * distinct > faces.len()` —
  upstream's bail condition (`MeshRepair.cpp:858-862`) evaluated on
  Ares' proper-pair set.
- Shells with proper intersections at or below 5% stay refused with the
  existing reason. Convex shells keep today's fast path unchanged.
- No mesh modification is introduced: admitted shells keep their
  vertices and faces byte-for-byte, matching upstream's unchanged
  output on the bail path, including the exported face rotation
  contract already emulated for the intersection-free path.

## Deferred

- Sliced repair still reports an error when no shell survives. Continuing
  with the original volume after `NoVolume` on this route remains a
  separate change (`OrcaSlicer.cpp:5246–5258`, `Model.cpp:3029–3048`).

- Intersections at or below 5%: upstream attempts CGAL
  `experimental::remove_self_intersections` (`MeshRepair.cpp:866`,
  hole-filling after deleting the expanded intersecting region) and
  keeps the patch only under validity/closed/volume guards
  (`:866-874`). Porting that patch machinery is a later slice; until
  then these shells refuse here.
- Multi-shell meshes, open shells, opposite-coincident pairs,
  weld-of-closed shells, non-finite vertices — unchanged refusals from
  slice 1.

## Failure mode

Refusal for the deferred class (existing abort), not upstream
warn-and-continue (`OrcaSlicer.cpp:5253-5256`), unchanged from slice 1.
This slice changes only which closed shells are admitted; it does not
adopt warn-and-continue.

## Witnesses

Parity (both lanes, full G-code) in `cli_repair_sliced`, on
Native-resaved inputs (`--export-3mf` first, mirroring the U-shape
witness): a cube corner pushed through the opposite face, and a
subdivided cube with four top vertices folded through the bottom
(32 distinct proper-intersecting faces of 192 by exact count, well over
5%). On both meshes Native's repaired export is identical to its
resaved input (ordered vertices and faces) and `--repair` G-code
equals control G-code, so admission-unchanged is byte-equal end to
end. Controls: the subdivided cube control and the slice-1 non-convex
L-prism. No witness asserts a refusal.
