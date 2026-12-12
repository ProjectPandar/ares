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

## Soundness

Ares' exact proper-intersection test (slice 1,
`repair/self_intersection.rs`) counts a **subset** of the pairs CGAL
reports. CGAL `do_faces_intersect`
(`CGAL/Polygon_mesh_processing/self_intersections.h:223-310`) counts
closed contact: shared-vertex faces whose opposite segment touches the
other triangle, boundary-touching crossings, and coplanar positive
overlap. Ares counts only proper crossings (strict edge piercing,
vertex strictly inside the other triangle, positive-area coplanar
overlap) — every Ares pair is a CGAL pair, but CGAL also reports
boundary contacts Ares does not count. Therefore the distinct-face
count over Ares pairs is ≤ CGAL's distinct-face count for the same
shell. Whenever the Ares proper count already exceeds 5% of faces,
CGAL's count exceeds 5% too, upstream takes the bail, and the shell is
left unchanged — exactly the admission this slice makes. The converse
does not hold: shells where only CGAL's closed-contact pairs exceed 5%
stay refused here. That asymmetry is the sound direction; no
near-threshold correspondence between the two pair sets is claimed or
needed.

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

## Deferred (stays refused after this slice)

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
