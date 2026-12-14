# Spec — CDT2 phase for quadrilateral holes on the sliced repair route

## Upstream boundary

`fill_holes` (`MeshRepair.cpp:761-837`) sends every remaining loop
to `PMP::triangulate_hole` with
`use_2d_constrained_delaunay_triangulation(true)` (:827-831). The
CGAL CDT2 phase (`Triangulate_hole_polyline.h`, steps in
`cli-repair-cdt2-hole-fill.md`) fits a plane to the loop (fan
average normal from the cycle start point, planarity against
`(bbox_diagonal/4)^2`, covariance minors), checks simplicity in
projection along that normal, builds the constrained Delaunay
triangulation, marks exterior faces across unconstrained edges,
and rejects the patch if any triangle fails the existing-edge /
degenerate validity predicate (:176-243, :1525-1543).

This slice ports that phase for four-point loops — the class the
corpus census found (every non-planar corpus loop is a
quadrilateral) — covering the both-diagonals-valid case the
shipped quadrilateral rule refuses. For four points the CDT
patch is decided by the Delaunay diagonal in the fitted
projection (the reflex diagonal when the projection is concave),
so no general triangulation machinery is needed yet; loops with
more points stay refused for the follow-up general CDT port and
the dispatcher seam shared with the non-planar branch.

Included:

- Cycle start at the target of the first border edge in cleaned
  face order (the vertex CGAL's walk starts from); fan normals
  from that point, sign-normalized lexicographically, averaged
  unnormalized exactly as CGAL (`normal()` crosses, summed).
- Planarity: centroid plane along the average normal, mean
  squared distance (duplicate first point included, as CGAL's
  point list does) against `(bbox_diagonal/4)^2`; covariance
  principal minors must not all vanish.
- Simplicity and the Delaunay diagonal from filtered signs:
  orientation/incircle determinants over the projected f64
  points use an f64 filter with a permanent error bound, then
  exact evaluation over the same points when the filter cannot
  prove the sign (the exact determinant machinery shared with
  the self-intersection proof, extended with a small bigint for
  f64 inputs) — certification never decides a refusal.
- Validity is the shipped literal predicate (existing-edge sides
  plus the reversed-pair lookup) on sorted patch triples; patch
  faces emit in cycle order for the chosen diagonal, matching
  the shipped quadrilateral emission.

Deferred (stay named refusals): loops with more than four points
(general CDT insertion/constraints), loops where the CDT2 phase
fails any step (upstream falls through to the dynamic program),
and every export route.

## Witness

Parity through Native comparison (`--repair --slice 1`) of a
synthetic fixture mesh in `cli_repair_sliced`, both lanes: a fan
shell under a bent quadrilateral loop (two corners lifted unevenly)
whose both diagonals pass validity, whose fitted-plane test passes
from the cycle start, and whose Delaunay diagonal differs from the
fan diagonal — Native emits the CDT2 patch, the port refuses it
before this slice. The corpus bent-quad families that take the
dynamic program instead stay refused here.
