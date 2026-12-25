# Self-intersection count matches `PMP::self_intersections`

## Upstream boundary

`MeshRepair.cpp:850-874` calls `PMP::self_intersections` on each shell and
collects the distinct faces in the returned pairs. When
`20 * faces.size() <= shell.number_of_faces()` (at most 5%) Native tries
`remove_self_intersections`; above 5% it leaves the shell unchanged
("Widespread overlaps are left to slicing"). The pairs come from
`Polygon_mesh_processing/self_intersections.h:215-305,340-522`: face
bounding boxes are compared with `box_self_intersection_d`, and each
candidate pair uses `do_faces_intersect` with the EPICK exact predicates
(`orientation`, `coplanar_orientation`). Degenerate collinear faces are
not put into the box list and add `(f, f)` to the set.

## Included

- The pair predicate follows `do_faces_intersect`:
  - adjacent faces sharing a directed mesh edge count only when the four
    vertices are coplanar and `coplanar_orientation(v0, v1, v2, v3)` is
    positive;
  - faces sharing a vertex (but no edge) count when the opposite segment
    of one triangle intersects the other triangle inclusively;
  - all other pairs count when `do_intersect(Triangle_3, Triangle_3)` is
    true, including coplanar edge/point contacts and non-coplanar
    edge/vertex contacts, not only proper crossings or strict interior
    containment;
  - a collinear degenerate face marks itself involved and is skipped by
    the box query.
- Candidate pairs come from an AABB tree of the non-degenerate face
  boxes; faces are tested with exact orient3d/orient2d signs on the f32
  inputs (the existing filtered exact predicates), so no constructed
  coordinates enter a sign.
- The 5% threshold and the refusal/keep-input split in `shells.rs` stay
  unchanged. This makes `real_43ceba5f` (and similar <=5% contact cases)
  refuse until the remesher; >5% contact cases such as `nm_moebius` and
  `real_fcfb0b62` are admitted unchanged like Native.

## Deferred

- CGAL `experimental::remove_self_intersections` for <=5% (chain 4).
- Multi-shell AABB intersection (`multi.rs::shells_cross`) keeps its
  existing proper/contact predicate.

## Witnesses

Public test `export_stl_repair_self_intersection_contacts_match_native`
uses the 49-vertex/94-face `nm_moebius` shell: Ares' old proper count was
below 5% and refused, while CGAL counts the shared-vertex/edge contacts
above 5% and Native keeps the shell. The existing folded-cube test is the
proper-crossing >5% control.
