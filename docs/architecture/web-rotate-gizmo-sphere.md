# Web rotate gizmo on the selection's bounding sphere

## Source boundary

This slice ports OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) GUI behaviour. Paths
are relative to `src/slic3r/GUI/`.

- `GLGizmoRotate::init_data_from_selection` (`Gizmos/GLGizmoRotate.cpp:235-249`) places each
  ring: `m_center = sphere.first` and `m_radius = Offset + sphere.second`, where `sphere` is
  `Selection::get_bounding_sphere()` and `Offset` is 5 mm (`:49`). The ring is drawn at
  `m_radius` around `m_center` (`:296`). The gizmo re-reads the selection on every render
  except while its own ring is dragged (`:170-171`), and when a drag starts (`:128-131`).
- `Selection::get_bounding_sphere` (`Selection.cpp:1203-1236`) is the smallest sphere that
  encloses the world-space hull points of the selected volumes (`CGAL::Min_sphere_of_spheres_d`
  over `float` points). It returns the centre and the radius.
- `Selection::setup_cache` (`Selection.cpp:2548`) uses the same sphere's centre as the rotation
  pivot.

## Current Ares shell

- Core: `ares-core/src/plater/min_sphere.rs` already ports the minimal sphere, but it returns
  only the centre. `PlaterSession::rotation_pivot` exposes that centre, and wasm exposes it as
  `rotationPivot`. The web uses it only as the pivot of a rotate drag.
- Web: `web/app/src/viewport/gizmos.ts` builds the rings from the three.js box of the instance
  group. It centres them on the box centre and sizes them as `Offset` plus half the box diagonal
  (`THREE.Box3.getBoundingSphere`). On an asymmetric object, the ring is off centre and too
  large, and it is not centred on the point the drag turns about.

## Behaviour

- Core: `min_sphere::bounding_sphere` returns the centre and the radius, both rounded to `float`
  as CGAL returns them. `PlaterSession::bounding_sphere(object, instance)` replaces
  `rotation_pivot` and returns `(centre, radius)` for every volume of the instance. The rotation
  in `selection::rotate` keeps using the centre.
- wasm and the JS adapter: `boundingSphere(object, instance)` replaces `rotationPivot` and
  returns `[x, y, z, radius]`.
- Web: while the Rotate gizmo is open, the viewport asks the core for the selected instance's
  sphere. It places the rings at the centre with radius `Offset + radius`. The sphere is kept in
  the instance group's local frame, so a canvas drag or a ring drag carries the rings with the
  instance, as the per-render `init_data_from_selection` does. A new scene or selection asks
  again. No rings show until the first answer for the instance. A ring press still asks once for
  the pivot, the sphere's centre (`docs/architecture/web-drag-preview.md`).
- `data-gizmo` also publishes the rotate gizmo's world centre and radius (`ring`), and the E2E
  check reads them there.

## Deferred

- Ring orientation in the local frame (`m_force_local_coordinate`, `box_trafo`): the web
  gizmo turns about world axes only.
- Grabbers, snapping ticks and the hover state (`:173-249`, `:296-420`).
- Multi-object and volume selections: the web selects one instance.

## Verification

`web/e2e/rotateGizmoSphere.spec.ts` opens the prism from `plater_rotation_pivot.rs`, on the
triangle (0, 0), (20, 0), (10, 16) and 10 mm high, with its (0, 0, 0) corner at (100, 100, 0).
Its smallest sphere is centred on the triangle's circumcentre at mid-height, (110, 104.875, 5),
with radius `sqrt(11.125² + 5²)`, about 12.197 mm. Its box sphere is centred at (110, 108, 5)
with radius about 13.748 mm. The spec checks that the open Rotate gizmo's ring has that centre and
radius `5 + 12.197`.
