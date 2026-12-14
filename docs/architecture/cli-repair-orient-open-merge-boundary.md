# Spec — orient open soups and merge duplicated boundary vertices (repair routes)

## Upstream boundary

`MeshRepair.cpp:1028-1075` (`repair_unit`, v2.5.0), in order:

1. If the unit is not already an oriented manifold
   (`bad_face`/`pinched` present, :1036-1041), `orient_soup` :499-601 runs on the
   cleaned unit soup *whether or not it is open*: twin edges are those used exactly
   twice (:505-514), a parity BFS assigns flips with a per-part area vote (:521-550),
   faces flip by `flip != (vote < 0)` (:553-564 — a zero vote keeps the seed sign; it
   is not a failure), fans are split by duplicating vertices (:566-584), and only the
   cut-edge validation can return false (:586-600). Boundary edges take no part in
   twins or fan unions; an open soup orients exactly like a closed one.
2. `close_cracks` :1059-1060 (stitch/snap staging — deferred here, see below).
3. If still open, `PMP::merge_duplicated_vertices_in_boundary_cycles` :1064:
   "Rejoin vertices the orientation split where holes break their fan, so each gap
   is one loop." CGAL's routine (`merge_border_vertices.h` in CGAL 6.2.1) walks each
   boundary cycle, groups cycle vertices by identical point, and merges each group
   subject to `sanitize_candidates` (:72-140): when the consecutive-position
   intervals of two groups partially overlap (neither disjoint nor nested), the
   group with the larger position range is dropped entirely, repeatedly — so a
   merge that would create invalid combinatorics never happens, and overlapping
   groups stay split.
4. `fill_holes` :1065 — the already-ported exact-planar/quad fill is reused here;
   general/nested fill variants stay deferred to their own slice.

The CGAL orient fallback (`orient_with_cgal` :255-264 +
`PMP::orient_polygon_soup` + `keep_input_orientation` :604-632, taken only when
`orient_soup` returns false at the cut validation) is **not ported**: premise
measurements (verbatim upstream code harness over the corpus witnesses) show
`orient_soup` succeeding on every known input, so the fallback has no observable
witness and would be a defensive branch. Cut-validation failure keeps the existing
closed-shell refusal.

## This slice

In `crates/ares-core/src/project/export_stl/repair/`:

- `orient.rs`: drop the boundary-group refusal in `orient_cleaned` (edges used once
  no longer refuse; they already carry no twin) and the zero-vote refusal in
  `assign_parity` (zero vote → seed sign, as upstream). The closed-soup entry
  `orient_faces` keeps its closed/classify checks, so closed behaviour is unchanged
  except for the zero-vote case now orienting upstream-style.
- New `merge_vertices.rs`: `merge_duplicated_in_boundary_cycles` over hole-directed
  boundary cycles (single-use edges walked in reverse, following vertex identity
  and exact-coordinate successors where a fan split broke the walk), merging
  identical-point vertices per cycle after CGAL's interval sanitize — dropped
  groups stay unmerged; survivors merge to their first cycle vertex.
- Wiring in `exact_cleanup_sliced` (`repair.rs`), upstream order between the
  closed-orient entry and the planar fill: cleaned soup → `orient_cleaned` →
  merge duplicated boundary vertices → cleaned-space planar fill (the existing
  `plan_fill` admission, applied per shell as today) → provenance (oriented faces
  keep their cleaned groups; patch faces empty). Any failure restores the original
  faces and keeps the closed-shell refusal, exactly as the existing attempts do.
  The raw STL route reaches this through the same sliced entry it already calls.

Fan-split copies appended by orienting stay appended on success (the sliced route
forwards the grown vertex array, as the closed orient path already does); on
failure the caller truncates/restores as today.

## Stacking dependency

This slice stacks on the front-phase slice (duplicate-triangle cancellation,
take-closed extraction, flat/<4 shell drop in place of refusal) and on the
post-fill resolution and CDT2 quadrilateral slices. The odd-family witnesses
need the flat drop: orienting fan-splits a singleton face off the main shell,
the planar fill closes its 3-loop into a two-face shell, and only the drop
admits the remaining closed shell. Failing-first was run on this stacked base.

## Witnesses

Parity against live Native in both lanes:

- Sliced route (`cli_repair_sliced`, resaved-by-Native corpus inputs):
  `mesh-edge-pairing/odd-original.3mf`, `odd-reverse.3mf`, `odd-rotated.3mf`
  — Native repairs 13→12 triangles (a filled two-face shell is
  dropped); Ares refuses before this slice. (`crossing-gaps.3mf` is
  not a sliced witness: Native itself exits 155 slicing it, repaired
  or not, so no sliced parity case exists for it at this slice.)
- Sliced route, synthetic: open-top cube with one side face flipped
  (`flipped-face-cube`) — orienting flips the face back but fan-splitting duplicates
  the top-loop corners it touches, branching the boundary cycle; the merge step is
  what rejoins the loop for the planar fill. Refused before, byte-equal after.
- Raw route, synthetic STLs (`export_stl` repair-route tests): the same
  flipped-face open cube (its quad patch diagonal is decided by the stacked
  CDT2 phase) and the `crossing-gaps` mesh as a synthetic STL — Native
  completes its raw repair export (13→12 triangles) even though slicing it
  exits 155, so the export route is its parity witness. The corpus `.3mf`
  files themselves cannot ride the raw route (Ares raw STL export refuses
  auxiliary archive members before repair — a separate entry slice).
- Negative controls stay refused: `contradiction-rollback.stl` (needs general fill
  after merge-dup; still refused), `duplicate-minimal` inputs (still refused).

Deferred (stay named refusals): CGAL orient fallback (above), `close_cracks`
stitch/snap staging, nested facing planar groups and general `triangulate_hole`
loops.
