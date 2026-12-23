# Spec — shell resolution after hole filling on the sliced repair route

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Upstream boundary

`repair_soup` (`MeshRepair.cpp:1077-1147`) repairs each unit
(`repair_unit`, `:1028-1075`: orient, `close_cracks`, fill), then runs
a flat-shell / self-intersection cleanup (:1119-1147), then
`resolve_shells` (:900-971) over **all** remaining shells: each shell
gets a sign from its signed volume (:906), shells whose surfaces
intersect are crossing solids, and every non-crossing shell must
separate zero from nonzero winding measured at its largest face's
centroid (`inner_sample`, :886-897) against its enclosing shells
(:952-968). Shells the classification drops are erased; shells whose
target sign differs from their input sign are reversed
(`PMP::reverse_face_orientations`, :967-970).

This slice ports that resolution step for the shells the sliced
route's exact-planar fill produces (`fill_holes` planar-loop case,
`:761-837`, as ported in `planar.rs`): after filling, the filled
shells go through the same classification the multi-shell path
already applies to oriented shells (`multi::classify_shells`), and
its remove/reverse decisions are applied to the filled faces. A
filled shell that closes inward is therefore reversed instead of
refused; a filled shell the classification removes is dropped with
its provenance group.

Included:

- The classification itself is reused unchanged (sign, crossing by
  proper/closed surface contact, enclosing winding at the
  largest-face centroid, drop on `solid_outside == solid_inside`,
  reverse on target sign ≠ input sign).
- Application conventions mirror the orient path
  (`orient.rs::classified_faces`): removed shells drop out with
  their provenance; reversed shells swap their second and third
  corners and skip the closing-halfedge rotation; kept shells
  rotate as before. Patch faces keep empty provenance groups.
- If every filled shell is removed, the fill refuses (upstream
  `repair_soup` returns false on an empty shell set, :1147).

Deferred (stay named refusals):

- The flat/self-intersection cleanup before resolution (:1119-1134):
  a filled shell that is flat by absolute volume, or with proper
  self-intersections over the 5% allowance, still refuses through
  the same per-shell checks the classification entry applies.
- Splitting filled shells at pinched vertices (`split_shells`,
  :302-338): a filled shell is classified whole by edge pairing,
  not decomposed into fan shells first.
- Resolution after fills this port does not yet admit (general
  `triangulate_hole`, nested planar groups) and on the raw export
  route, which still calls exact cleanup only.

## Witness

Parity through Native resave (`compare_resaved`, `--repair --slice 1`)
in `cli_repair_sliced`, both lanes, on a synthetic mesh spliced into
the tracked fixture member: an open pyramid wound inward, so the
planar fill closes it inward and resolution must reverse it. The
corpus instance of the predicate is
`tests/profiles/filament-gcode-slots/sparse-runtime.stl` (4 faces,
one exact-planar quad loop closing inward; Native repair modifies
it on both export routes in both lanes). Before this slice the port
refuses the inward-filled shape with the closed-shell refusal;
after, the filled slice is byte-equal to Native's.
