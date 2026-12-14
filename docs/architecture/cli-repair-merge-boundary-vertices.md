# Spec — merge duplicated vertices in boundary cycles after orienting (sliced route)

## Upstream boundary

In `repair_unit` (`MeshRepair.cpp:1028-1075`), after `orient_soup`
fan-splits pinched fans by duplicating vertices (:560-600) and
`close_cracks` runs (:1059-1060), the mesh goes through
`PMP::merge_duplicated_vertices_in_boundary_cycles` (:1064) before
`fill_holes` (:1065): "Rejoin vertices the orientation split where
holes break their fan, so each gap is one loop." The CGAL routine
(`merge_border_vertices.h`) extracts boundary cycles and, within
each cycle, merges vertices that share the same point, subject to
the merge not creating degenerate faces.

This slice ports that step on the sliced route, in upstream
position: orient the cleaned soup (the ported `orient_soup` core,
now also over open soups — reuse of the closed-soup port without
its closed gate), merge duplicated vertices within each boundary
cycle, then fill with the existing exact-planar/quad fill and
post-fill resolution. The CGAL orient fallback
(`orient_polygon_soup`, :1051-1055) stays deferred and refused, as
do `close_cracks` snap staging and every fill variant beyond the
already-ported planar class.

Included:

- Boundary cycles are walked over single-use edges in hole
  direction, following vertex identity and, where a fan split
  broke the cycle, exact-coordinate successor vertices — each gap
  becomes one loop.
- Within a cycle, vertices with identical coordinates are merged
  to one representative, skipping any merge that would degenerate
  a face.
- The oriented-then-merged faces enter the same planar fill and
  post-fill resolution as the consistent-winding path; provenance
  maps back through the cleaned faces (patch faces keep empty
  groups). Failure at any step keeps the closed-shell refusal.

Deferred (stay named refusals): the CGAL orient fallback and its
input-orientation vote, `snap_borders`, nested planar groups and
general `triangulate_hole` loops, raw export routes.

## Witness

Parity through Native comparison (`--repair --slice 1`) of a
synthetic fixture mesh in `cli_repair_sliced`, both lanes: an
open-top cube with one side face flipped. Orientation flips it
back but fan-splitting duplicates the top-loop corners it touches,
branching the boundary cycle; only the merge step rejoins the loop
so the planar fill can close it. Before this slice the port
refuses it; after, the slice is byte-equal to Native's. The corpus
family this step serves is the boundary+winding group
(`block-hole` and kin), whose remaining nested-loop fill lands in
the following slice.
