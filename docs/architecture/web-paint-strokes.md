# Web Paint Strokes and Gap Fill

This closes the painting-tool review against OrcaSlicer v2.5.5 `TriangleSelector.cpp` and
`GLGizmoPainterBase.cpp`. It follows [web-support-painting.md](web-support-painting.md) and
[web-paint-channels.md](web-paint-channels.md).

## Brush arithmetic

- Angle limits use scalar `cosf` (`scalar_math::sincosf::cos`) on the f32 angle
  (`TriangleSelector.cpp` calls `cosf` in `select_patch`, `seed_fill_select_triangles` and
  `bucket_fill_select_triangles`): overhang limits are `-cosf(f32 PI * angle / 180)` and fill limits are
  `f64(cosf(...)) - EPSILON`. The old f64 `cos` rounded differently for 38 of the 91 whole slider angles.
- Cursor scaling uses `Transformation::get_scaling_factor` (`plater/transformation::scaling_factor`, the
  polar scale diagonal), not column lengths, so a part rotated inside a non-uniformly scaled instance
  takes the correct uniform/non-uniform path and radius.
- Uniform cursor radius and squared radius come from the double quotient
  `f32(radius_world / sf0)` and `f32(sqr(f64(radius_world) / sf0))`.
- The cursor's `trafo_normal` is the inverse transpose of the float linear matrix (Eigen's f32 cofactor /
  determinant), while the overhang normal matrix is the f64 inverse transpose cast to f32, with both
  following Eigen's `cofactor * (1 / det)` order.
- The probe compares transforms with skew (part rotated inside a non-uniform instance), uniform scales
  1.5 and 3, exact 30/45/60 degree slopes at slider 29/44/59, UI-step radii and above/front cameras;
  `triangle-paint.cpp` reads paint strings through `ModelVolume::supported_facets.set` and
  `get_triangle_as_string`.

## Strokes, projection and undo

`PlaterSession::begin_paint_tool` keeps one `FacetSelector` per model part while the tool is open
(`GLGizmoPainterBase::m_triangle_selectors`, `update_from_model_object`). A press only updates that
selector and returns its painted leaves for the overlay; `release_paint` serialises once
(`update_model_object`) and records one edit. Snapshot, selection changes, undo/redo and closing the tool
drop or rebuild the live selectors. The web runs one step at a time and joins pointer moves into the next
step's newest position.

`get_projected_mouse_positions` (`GLGizmoPainterBase.cpp:547-660`) is ported: the web casts rays at
one-pixel samples from the current screen position back to the last one and stops at the first miss;
the core (`plater/paint_stroke.rs`) groups samples by part, keeps same-facet endpoints, projects
non-collinear groups onto their plane, applies Douglas-Peucker (`Polyline::simplify`,
tolerance `scale_(radius) / 10`), projects back and finds the closest facet, then emits one capsule per
neighbouring pair. A miss forgets the last screen position so returning to the model paints no band.
The pointer button comes from the press (pointermove reports `-1`): a Support right drag paints state 2,
while Color Painting lets the right button pass through to the camera.

The browser spec covers one undo entry for a multi-move drag, right drag saving state 2 everywhere,
leaving/re-entering the model without a band, and Color right drag orbiting without painting.

## Panel

Brush tool, radius, smart fill angle and check boxes live in the tool stores and survive object changes
and reopening. Only the highlight angle is reset once when Support Painting opens, to the support
threshold (`on_set_state(On)`). The viewport draws the Circle/Sphere brush cursor and Support's overhang
slope shading (`normal_z = -cos(limit)`), and Ctrl+wheel adjusts radius by 0.2 or smart fill angle by 1.

## Corrections: projected positions, release and closest facet

- `PlaterSession::release_paint(object, channel)` serialises every live selector of the object on the
  channel as one edit (`GLGizmoFdmSupports.cpp:599-620`); the Wasm/JS `releasePaint` call has no
  volume argument. `paint_brush_stroke` returns one `PaintStep` for every touched model part, and the
  viewport draws all of them. The release is one undo snapshot even when a fast drag crosses several
  parts.
- The stroke projection keeps consecutive volume groups; Triangle, Fill and Smart Fill loop over
  every simplified position of every group, matching `GLGizmoPainterBase.cpp:882-965`, rather than
  using `samples[0]`. The probe protocol now also exposes `triangle`, `fill` and `closest` queries.
- Plane simplification uses `geometry::simplification::douglas_peucker` on `Point` coordinates and
  `CoordinateScale` (`scaled_delta`, `checked_scale_rounded`, `unscale`), preserving the 1e-6 scale
  divide/multiply behaviour.
- `closest_facet` (`MeshRaycaster::get_closest_facet`, `MeshUtils.cpp:600-606`) uses the AABB tree in
  `facets_annotation/selector/remap/tree.rs` (float tree bounds, double closest-point distance,
  left-first traversal and strict `<` improvement). The parity test compares face, edge and corner
  queries with the libslic3r reference.
