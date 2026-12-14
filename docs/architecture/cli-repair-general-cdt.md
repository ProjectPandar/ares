# Spec — general CDT core and `fill_planar_region` on the sliced repair route

## Upstream boundary

Two CGAL CDT consumers share one core in
`MeshRepair.cpp`:

- `fill_planar_region` (:693-749): projects grouped facing
  planar loops onto the plane of the outermost loop's Newell
  normal (basis at :696-698), inserts their points into a
  `Constrained_Delaunay_triangulation_2` loop by loop
  (points then constraints per loop, :705-719), marks nesting
  by constrained-edge crossing parity (`mark_nesting`,
  :664-691), takes the odd-nesting faces as the patch, and
  verifies every directed border edge occurs in the patch
  (:724-749; vertex-count mismatch from projected duplicates
  fails the fill).
- The CDT2 hole phase (`Triangulate_hole_polyline.h:1449-1520`):
  all points inserted as a range, constraints in loop order,
  exterior faces marked by BFS from the infinite face across
  unconstrained edges only.

Loop grouping for the wrapper is `fill_holes` :761-825: boundary
cycles with Newell normals/offsets and planarity within the
repair tolerance, facing loop pairs (normal dot < -0.99) in one
plane with bbox containment grouped as one region, outermost
loop first; remaining loops go to `triangulate_hole` (:827-831).

This slice ports the shared CDT core (insertion, constraint
recovery, legalization) and the `fill_planar_region` wrapper
over it, in that commit order, as one RR when the wrapper is
the first observable witness. It lands on the orient-open /
merge-dup base (2a/2d) so the block-hole loops reach the fill
in upstream order; the dispatcher seam for the dynamic-program
branch sits where a CDT attempt fails.

## Core algorithm

Points are the projected f64 loop points (basis per caller).
Predicates are the 2b filtered pair (f64 determinant with
permanent error bound, exact big-integer fallback over the same
points) — certification never decides a refusal; a true zero
sign keeps CGAL's strict-positive flip semantics.

1. Incremental Delaunay insertion in caller order (point
   location, split, legalize by strict incircle flips).
   Duplicate projected points refuse (CGAL merges them and the
   vertex-count check fails).
2. Constraint insertion per loop edge by crossed-edge
   flipping: flip a crossed edge only when its quadrilateral
   is convex (both new triangles keep positive orientation);
   repeat until the constraint is present. No flippable
   crossed edge refuses the loop (named deferral; no Steiner
   points, matching `No_constraint_intersection_tag` usage).
3. Legalization of non-constraint edges (strict incircle
   flips, convex quads only) to the constrained Delaunay
   triangulation. Cocircular ties keep insertion history.
4. Marking per caller: hole-phase exterior BFS across
   unconstrained edges from the infinite face, or
   crossing-count nesting parity for the wrapper.

First check inside the slice: the bent-hexagon synthetic
(cube missing top+front) — compare the core CDT patch against
Native's repaired-export patch. Equality admits it as an
additional E2E witness; inequality (Native took the cubic
program) leaves it refused at the seam and the block-hole
export witnesses carry the slice.

## Wrapper (`fill_planar_region`)

- Group facing planar loops exactly as :785-825 (planarity
  within `1e-4 * bbox_diagonal`, facing normals, same-plane
  offset, bbox containment, tolerance-expanded); outermost
  loop by bbox extent sets basis orientation.
- Fill each group through the core CDT in
  `fill_planar_region` order (per-loop points+constraints,
  nesting parity, directed border-edge closure check,
  all-or-nothing per group).
- Dispatcher order in the planar fill: grouped planar regions
  first (upstream :805-825), then single exact-planar loops
  (shipped ear clip), the one-diagonal quad rule, the quad
  CDT2, and the general CDT as the remaining-loop attempt;
  any failure after CDT is the named seam for the dynamic
  program branch. Post-fill shell resolution (slice 1) applies
  to the filled shells as built.

Deferred: dynamic-program and fan fills, constraint
intersection recovery, loops over the size cap stated in code,
export routes beyond the witness route below.

## Witnesses (triangles observable)

G-code parity alone cannot distinguish triangulations of a
planar region, so the witnesses write the repaired mesh and
compare against live Native in both lanes:

- Block-hole family (7 corpus members, incl.
  `hole-to-polyhole/block-hole.3mf`): `--repair --export-3mf`
  on the Native-resaved input, exported mesh member compared
  byte-for-byte with Native's export (and the raw
  `--export-stl --repair` route once the base carries W4's
  routing). Requires the 2a/2d base: orient-open reaches the
  loops, merge-dup makes each gap one loop.
- Bent-hexagon synthetic (above) if the core check admits it:
  same export comparison.

The shipped single-loop planar witnesses must keep passing
unchanged (ear-clip path untouched for ungrouped loops).
