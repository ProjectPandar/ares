# Spec — `--repair` admits closed shells of any genus, pinched fans excluded

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

The closed-shell predicate in `exact_cleanup`
(`crates/ares-core/src/project/export_stl/repair.rs`, `closed_shell`)
requires Euler characteristic two (`used + faces == edges + 2`) on top of
edge pairing and edge-connectedness. That proxy excludes pinched vertex
fans, but it also refuses every closed, consistently wound shell of
genus != 0, although upstream takes such parts unchanged: `take_closed_shells`
(`MeshRepair.cpp:340-366`) accepts a vertex-connected part when
`analyze_topology` (`MeshRepair.cpp:217-250`) reports no `open_face`
(edge used once), no `bad_face` (edge used != 2 times, twice in one
direction, or a degenerate `a == b` use, `:207-214,228-236`), and no
`pinched` vertex (`:243-250`: a vertex whose incident triangle corners
fall into several fans, fans joined across manifold edges at `:234-236`).
The census behind this slice (2088 committed test inputs at the base)
found 185 inputs refused with the closed-shell reason whose raw meshes
are edge-paired and consistent but have Euler characteristic 0, -2, or
other non-2 values; Native repair leaves the measured representatives
(chi 0 and chi -2) completely unchanged, mesh and G-code.

## Included behavior

`closed_shell` keeps its signature and its other conditions (at least
four faces, every edge exactly two uses in opposite directions, one
edge-connected component, used-vertex set returned). The Euler
equality is replaced by the upstream pinched-vertex test over the
same cleaned faces:

1. Corner fans: union-find over the `3 * faces.len()` corners. For
   every edge with exactly two directed uses in opposite directions
   (the only kind left after the pairing conditions above), unite the
   first corner of each use with the next corner of the other use
   (`MeshRepair.cpp:234-236`).
2. A vertex is pinched when its corners carry more than one fan root
   (`MeshRepair.cpp:243-250`). The shell is closed only when no used
   vertex is pinched.

This predicate is shared, so the relaxation applies uniformly to the
single-shell path, to each component of the multi-shell path, and to
the weld-of-closed check. Admission beyond the predicate is unchanged:

- cleaned faces equal to the input faces are admitted untouched when
  the existing flat-volume and self-intersection decisions pass
  (a genus != 0 shell is never convex, so it takes the exact
  proper-intersection decision: proven free, or over the 5% widespread
  bail `MeshRepair.cpp:858-862`; at-or-below 5% with intersections
  stays refused);
- the weld path (cleaned faces differ, input not already a closed
  indexed shell) is unchanged in behavior and face rotation;
- multi-shell meshes keep the unchanged requirement, the
  cross-component intersection refusal, and the `resolve_shells`
  classification gate from the multi-shell slice.

## Deferred (stays refused)

- Pinched shells (several fans at one vertex): upstream sends them to
  soup repair (`MeshRepair.cpp:1087` onward); this port keeps refusing
  them through the closed-shell reason, now by the direct pinch test
  instead of the Euler proxy.
- Open shells and holes, inconsistent winding, non-manifold edges
  (the rest of the closed-shell reason's current reach, ~259 census
  inputs): upstream `clean_soup`/`orient_with_cgal`/`fill_holes`
  territory, a later slice.
- Cross-component refusal reach: `cross_check` refuses on bounding-box
  overlap plus the port's closed-touch test (face normals and edge
  crosses only, no in-plane axes for coplanar pairs), which
  over-refuses disjoint shells whose faces merely share a plane
  region with overlapping boxes. Measured true crossings stay refused
  here; narrowing the touch test is deferred and untouched by this slice.
- Opposite-coincident faces, flat shells, facet-paint remap,
  non-finite vertices: unchanged refusals, no census reach in the
  measured corpus for the first three.

## Witnesses

Parity through Native resave (`compare_resaved`, `--repair --slice 1`)
in `cli_repair_sliced`, both lanes, on synthetic meshes spliced into
the tracked fixture member:

- a box with one square through-hole (genus 1, Euler characteristic 0);
- a box with two square through-holes (genus 2, Euler characteristic -2);
- one volume holding a disjoint convex box and a holed box (exercises
  the per-component predicate on the multi-shell path).

Mesh witness: export-3MF ordered vertex/face equality against Native
for the holed box, on the Native-resaved input (the route applies no
repair transform on either side; upstream's unchanged decision makes
the exported meshes equal). Existing `cli_repair` cohort (cube
control, flipped cube, L-prism, U-prism, widespread corner, folded
cube, multi-shell cases, direct-STL route) unchanged.

## Failure mode

Refusal with the existing closed-shell reason, not upstream
warn-and-continue (`OrcaSlicer.cpp:5253-5256`), unchanged from the
earlier slices.
