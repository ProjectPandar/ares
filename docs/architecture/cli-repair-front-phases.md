# Spec — MeshRepair front and back phases: duplicate cancellation, closed-shell takes, flat-shell drop

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Upstream boundary

All three phases are `src/libslic3r/MeshRepair.cpp` (v2.5.0) functions of
`repair_soup` (:1077-1147), outside the per-unit orient/stitch/fill work:

1. `remove_duplicate_triangles` (:368-419), called by `clean_soup` (:421-445)
   at :443. Groups triangles by their sorted welded vertex triple. Each copy
   carries a parity flag: rotate the triangle so its smallest vertex index
   comes first, then `odd` is whether the second vertex exceeds the third.
   A strict majority parity keeps its first (lowest-index) copy and removes
   the rest. An exact tie removes every copy, unless removing them would
   empty the copy's vertex-connected region, in which case the first
   cancelled copy is restored.
2. `take_closed_shells` (:340-366), called at :1081 before any cleaning.
   Vertex-connected parts whose faces are all closed, consistently wound and
   unpinched are converted to meshes unchanged and erased from the soup; the
   remainder is cleaned and repaired separately. Taken shells come first in
   the output shell order.
3. The flat-shell drop (:1117-1125) runs on every shell after per-unit
   repair, before `resolve_shells`. A shell with fewer than four faces, or
   with `|signed volume| <= 0.1 * tolerance * area`, is removed, where
   `tolerance = 1e-4 * bbox_diagonal` of the whole input point set (:1079).
   `repair_soup` fails only when no shell remains (:1147).

Phase order inside this slice follows upstream order: cancellation during
cleaning, closed takes before remainder repair, flat drop after fill. The
occupant phases in between (border welding ladder, per-unit
orient/stitch/fill, `resolve_shells`) belong to adjacent slices and are not
changed here beyond call-site glue.

## Ares destination

`crates/ares-core/src/project/export_stl/repair.rs` and its submodules,
reached from both routes through `exact_cleanup_sliced`
(`project/domain/repair.rs` sliced route, `project/export_stl.rs` raw export
route). Earlier slices ported exact weld + degenerate drop
(`merged_indices`, `cleaned_faces`), the closed-shell predicate
(`closed_shell`), per-shell admission for unchanged multi-shell meshes
(`repair/multi.rs`), winding reorientation (`repair/orient.rs`) and
exact-planar hole fill (`repair/planar.rs`). Against that base:

- `cleaned_faces` merged same-parity duplicates with grouped provenance but
  refused opposite-parity duplicates ("STL repair of opposite coincident
  faces"). Cancellation replaces the refusal.
- Multi-shell meshes were admitted only when every shell was already closed
  and unchanged (`multi::admit_unchanged`); a closed shell beside a repairable
  remainder refused the whole mesh on the exact-cleanup path, and the
  downstream orient/planar paths re-cleaned the whole soup including the
  closed part.
- A filled shell that closed flat (the two-triangle shell a single filled
  triangle produces) refused the whole fill: `closed_edges` requires at
  least four faces and the flat test refuses, so no shell was ever dropped
  while keeping its siblings.

## Included behavior

### Duplicate cancellation in `cleaned_faces`

Grouping, parity, majority, tie cancellation and region restoration follow
:368-419 on the welded faces, in source order. The survivor of a group is
the first entry of the winning parity; in a tie every entry is removed, then
the first entry is restored when its vertex-connected region (over the
degenerate-dropped soup before cancellation) contains no surviving face.
Output faces keep source order (the restored copy appears at its own source
position). No refusal remains for coincident faces of either parity.

Provenance: the upstream soup carries no provenance, so cancellation has no
upstream counterpart to match; the rule here only affects facet paint
remapping and grouping downstream. The survivor carries its own source plus
the other winning-parity sources, which keeps the previous same-parity
grouping behaviour; minority and tie-cancelled sources drop out of
provenance. A tie-restored copy carries only its own source.

### Closed-shell takes in the sliced entry

In `exact_cleanup_sliced`, after the exact-cleanup attempt refuses, the entry
partitions the cleaned (post-cancellation) faces by vertex connectivity over
welded indices. Parts satisfying `closed_shell` are taken: they leave the
soup handed to the orient and planar paths, and their cleaned faces (with
cleaned provenance, remapped to original source indices) precede the
repaired remainder in the output, mirroring :340-366 shell order and the
taken-first ordering the orient path already used. The remainder is repaired
by the existing orient-then-planar attempts on its own source faces; their
provenance indices are remapped back to the original face numbering. When
no part is taken the previous whole-soup attempts run unchanged, and when
the remainder repair refuses the whole mesh refuses as before.

Taken parts keep the existing single-shell admission checks (convexity with
the self-intersection allowance) except the flat test, which becomes the
drop below: upstream takes a closed part unconditionally at this stage and
removes it later only if it encloses nothing.

### Flat-shell drop after fill

An edge-closed shell (every edge paired twice in opposite directions,
allowing two faces) with fewer than four faces, or with
`|signed volume| <= 0.1 * tolerance * area` for the whole-input tolerance
above, is removed instead of refusing the mesh. The check runs per shell in
the planar fill admission and on taken parts; remaining shells keep their
order and provenance. If every shell is dropped the mesh refuses with the
original closed-shell reason, matching `repair_soup` returning false.

## Deferred behavior

- Border-vertex welding ladder (:455-497), snap/stitch borders, and
  duplicated-vertex merging in boundary cycles: adjacent slices.
- `orient_soup` on open shells and the CGAL orientation fallback
  (:255-263): adjacent slice. Inputs needing them stay refused.
- General hole triangulation beyond exact-planar loops and quad patches,
  and nested planar loop groups: adjacent slice.
- Post-fill shell reversal inside `resolve_shells` (:900-971) beyond the
  classification already ported: adjacent slice.
- Local self-intersection removal (:850-874): the existing refusal and the
  over-5% bail behaviour are unchanged.
- Raw-route continuation when repair fails (the mesh continues unchanged):
  decided by the raw-route slice; this slice only changes which inputs the
  shared entry admits.

## Witnesses

Parity cases compare Ares against live Native runs in both lanes (official
and seeded); no expected constants are committed.

- Corpus `stl-closed-import-repair/excluded-high-valence.stl`: closed
  tetrahedron plus three copies of one isolated triangle. Native repair
  exports the tetrahedron only and slices four triangles. End to end this
  needs all three phases: cancellation to one triangle, the tetrahedron
  taken while the triangle fills to a two-face shell, and the flat drop
  removing it. Sliced and raw routes.
- Corpus `stl-closed-import-repair/excluded-open.stl` and
  `excluded-degenerate.stl`: tetrahedron plus one isolated facet each;
  must stay admitted unchanged (regression witnesses for the take path).
- Corpus `support-blocker-sliced/bridge.stl`: closed part beside a pinched
  part; admitted only if the remainder path admits the pinched part once
  the closed part is taken out of its soup.
- Synthetic inputs built in the test modules (binary STL soup for the raw
  route, saved volumes for the sliced route): a closed shell carrying a
  majority-opposite duplicate group; a tie group inside a region with other
  surviving faces; a tie group forming its own two-sided region beside a
  closed shell (region restoration, then flat drop); a flat closed shell
  beside a voluminous one (drop keeps the sibling).
- `arrange-hull/duplicate-minimal.stl` still fails repair upstream.
  `profiles/filament-gcode-slots/sparse-runtime.stl` uses post-fill reversal.
- `stl-closed-import-repair/contradiction-rollback.stl` takes its closed
  tetrahedron before orienting and filling the remainder. See
  `cli-repair-orient-open-merge-boundary.md`.
