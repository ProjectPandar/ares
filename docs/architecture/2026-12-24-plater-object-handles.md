# Plater: Move arrows and Scale handles in Object coordinates

Port of the Move gizmo arrows and Scale gizmo grabbers when the plater panel's
World/Object choice is Object, for one whole copy (OrcaSlicer 2.5.0, `40ecc66f7`).
Upstream paths are relative to `src/slic3r/GUI/` unless noted. World mode, body dragging,
rotate rings, several whole objects and a selected part keep their current behaviour. Alignment
and the part panel are deferred to chains 3 and 4.

## Upstream boundary

| Upstream | Behaviour |
| --- | --- |
| `Gizmos/GLGizmoMove.cpp:139-158` | On dragging an arrow, `m_displacement` gets the projected scalar on the arrow's axis (`:326-350`, starting vector from the box centre to the grabber) and `Selection::translate` is called with a relative `TransformationType`, `Instance` when Object coordinates are chosen. |
| `GLGizmoMove.cpp:169-180` | The arrows are drawn in `Selection::get_bounding_box_in_current_reference_system()`'s box frame: `base_matrix = box_trafo`, `grabber[i].center = {box.max[i] + space, 0, 0}` in that frame. |
| `Gizmos/GLGizmoScale.cpp:112-133` | On dragging a grabber, `Selection::scale_and_translate(get_scale(), get_offset(), type)` is called with a relative type, `Instance` in Object coordinates. |
| `GLGizmoScale.cpp:200-228, 236-289` | The grabbers lie on the box frame `box_trafo` (`m_grabbers_tran`): `plane_center` is its bottom centre, `plane_normal` its local Z axis, and `calc_ratio` (`:505-544`) projects the pointer travel from the pressed grabber away from the bottom centre. |
| `GLGizmoScale.cpp:46-65, 442-503` | `get_scale` applies the ratio to the object's scale; `do_scale_along_axis`/`do_scale_uniform` update `m_scale`. Ctrl-anchored offsets stay deferred (the web's World path has no Ctrl anchor). |
| `Selection.cpp:1126-1200` | `get_bounding_box_in_current_reference_system(Instance)` builds `basis_trafo` from `Transformation::reset_scaling_factor`'s matrix without offset (`libslic3r/Geometry.cpp:624-628`: `U * Vᵀ * mirror_matrix`), projects world hull vertices onto its columns to get the box size, and returns the centred box with `T(basis * centre) * basis`. |
| `Selection.cpp:1279-1341` | In instance mode with `transformation_type.instance()`, `translate` sets `offset + get_rotation_matrix() * displacement` (`:1288-1290`). `get_rotation_matrix` (`Geometry.cpp:476-479`) is `extract_rotation_scale`'s rotation (`Geometry.cpp:431-464`), which moves a mirror onto the scale axis. |
| `Selection.cpp:1627-1706` | `scale_and_translate` in relative Instance mode applies `T(world_pivot) * T(offset) * R * S * diag(relative) * T(-local_pivot)` with `world_pivot = dragging_center - offset`, `local_pivot = matrix_no_offset⁻¹ * world_pivot` and `computeRotationScaling`'s `R, S` (`:1655-1663`); since `R*S` is the old linear part, a relative Object scale right-multiplies the old linear part by the diagonal factor about `dragging_center`. |
| `Geometry.cpp:779-792, Geometry.hpp:531` | For a mirrored matrix (`det < 0`), `TransformationSVD` factors out the X mirror (`m0 * diag(-1,1,1)`) and `reset_scaling_factor` multiplies it back on X, so the handle basis keeps the reflection. |
| `GLGizmoMove.cpp:133-137`, `GLGizmoScale.cpp:230-234` | On release `do_move("Gizmo-Move")` and `do_scale("Gizmo-Scale")` each take one snapshot. |

### Mirrored copy: handles and move use different decompositions

For a copy mirrored on X and then turned 45° about Z, `M = Rz45 · diag(-1,1,1)`:
- the handle basis is `reset_scaling_factor`'s `U · Vᵀ · mirror_matrix` = `M` itself, so the X arrow
  points along `M e_x = (-√2/2, -√2/2, 0)`;
- Object move uses `get_rotation_matrix()` = `extract_rotation_scale`'s proper rotation `R = Rz45`
  (the mirror stays in the scale factor `diag(-1,1,1)`), so `Selection::translate(Instance)` adds
  `Rz45 · (10, 0, 0) = (7.0710678, 7.0710678, 0)` for a 10 mm positive drag along that arrow.

The two decompositions therefore disagree by the mirrored axis: dragging the X arrow outward moves
the copy in the opposite world direction (`(+7.0710678, +7.0710678, 0)` for a drag towards
`(-7.0710678, -7.0710678, 0)`). Ares ports that result as upstream produces it; the preview shows
the same offset change. Scale handles and scale math agree because both use the reflected basis
(right-multiplying the instance linear part by the diagonal factor).

## Ares destination

- `crates/ares-core/src/plater/coordinates.rs`: `InstanceFrame` (`center`, `pivot`, `size`,
  `axes`, `move_axes`), an `instance_frame` query and public coordinate-aware
  `translate_instance_in` / `scale_instance_in` for one copy; Object paths reuse chain 1's `R`
  move translation and `M · diag(f)` relative scale. World paths call the existing functions.
- `crates/ares-wasm/src/plater/transform/handles.rs` (new): `instanceFrame` JSON query;
  `translate` and `scale` take `"world" | "object"`. The TypeScript client protocol/worker carries
  the same choice.
- `web/app/src/state/store.ts` and a new selection helper: the World/Object choice lives in the
  app state shared by the panel and viewport, with the chain 1 reset rules enforced on selection
  changes (single copy keeps it to another; several objects, parts and empty selection reset to
  World). `ViewportView.tsx` only passes the choice, selected instance and frame query through to
  new files.
- New viewport modules build the Move/Scale gizmos from an oriented frame, extend the drag state
  with the pressed axis/frame, and compute the Object preview as the matrix the release will
  produce. World mode keeps the existing box builders and preview math byte-for-byte.

## Expected values

Cube fixture: 10 mm cube at (110, 110, 5) (`tests/parity/orca_cli_ender3.3mf`). `Rz45` is a 45°
turn about Z.

| Case | Derivation | Expected |
| --- | --- | --- |
| N1 by Move arrow: turned 45° Z, Object, X arrow dragged +10 mm along its arrow | frame basis `Rz45`, X axis `(√2/2, √2/2, 0)`; scalar 10 becomes Object displacement `(10,0,0)`; `Rz45·(10,0,0) = (7.0710678,7.0710678,0)` | offset `(117.0710678, 117.0710678, 5)`, linear `Rz45`; preview matrix equals it |
| N3 by Scale grabber: turned 45° Z, Object, +X grabber (grabber 1) dragged to ratio 1.2 | grabber at `(110+5/√2, 110+5/√2, 0)`, bottom `(110,110,0)`, normal `(0,0,1)`; factor `(1.2,1,1)` right-multiplies linear | linear `Rz45·diag(1.2,1,1)`, offset `(110,110,5)`, Size `12,10,10`; preview matrix equals it |
| Mirrored copy: mirror X then turn 45° Z, Object | axes `M = Rz45·diag(-1,1,1)`, X axis `(-√2/2,-√2/2,0)`; move rotation `R = Rz45`; X arrow +10 drag | offset `(117.0710678,117.0710678,5)` opposite the arrow, linear `M`; preview same |
| Mirrored copy Scale +X grabber ratio 1.2 | grabber at `(110-5/√2, 110-5/√2, 0)`, plane normal `(0,0,1)`; factor `(1.2,1,1)` | linear `M·diag(1.2,1,1) = Rz45·diag(-1.2,1,1)`, offset unchanged |
| Two-copy object (`tests/parity/plater-scale/two-instances.3mf`), copy A turned 45° Z | B stays identity from the chain 1 turn; Object Move X +10 on A gives A `(90+7.0710678, 110+7.0710678, 5)`, sync `NONE` keeps B `(130,110,5)`; Object Scale `(1.2,1,1)` on A gives A `Rz45·diag(1.2,1,1)` and B `diag(1.2,1,1)` by sync `GENERAL`, offsets unchanged | A/B transforms above; saved slices equal both Native lanes |

The Object preview is the matrix the release produces before the canvas drop: a Move uses
`T(s · R_move_col(axis)) · M`, and a Scale uses `T(pivot) · M_linear · diag(f) · T(-pivot_local)`
with `pivot = dragging_center`, `pivot_local = M_linear⁻¹ (pivot - offset)`. The drag cases in the
tests preserve the bed contact, so preview, release transform and Native slice agree.

While a preview is shown, the Object handle frame matches what `instance_frame` would answer for
the previewed matrix. The change since the cached frame is the affine map
`M = group.matrix · baseMatrix⁻¹`. A Move shifts the frame centre (and pivot) by the world
translation, since a translation changes neither size nor axes. A Scale keeps the frame's axes
and the drag's pivot; when both the rest and previewed linear parts have orthogonal columns `M`
is diagonal in those axes plus a translation, so the centre is `M` applied to the cached centre
(covering scaling about the pivot and any move) and the size is `|f|` times the cached size.
Otherwise, as for a skewed linear part, it transforms every volume vertex through the previewed
group and volume matrices and projects it onto those axes, exactly the vertex projection of
`Selection::get_bounding_box_in_current_reference_system` (`Selection.cpp:1159-1176`).
The box therefore follows the scaled object during the drag, including when the instance offset
is not the box centre (where the offset changes but the box centre can stay). A skewed linear
part, such as an object turned and then scaled in World coordinates before entering Object mode,
is not handled by column lengths: projecting the skewed transformed vertices onto the axes gives
the true box extents. On release the core's refreshed frame replaces the preview frame at the
same rest pose.

## Included and deferred

- **Included:** Move arrows and Scale grabbers oriented by the Object frame, drag ratio/projection
  along the object's axes, object-frame preview, mirrored move disagreement ported as upstream,
  selected-copy editing, one snapshot per arrow/scale drag.
- **Deferred:** Ctrl-anchored scaling offsets (existing web World path has none), rotate rings in
  Object axes (not reachable upstream), body dragging and arrow keys (world), several whole
  objects / selected part behaviour changes, alignment (chain 3), part panel (chain 4).

## Verification

- `crates/ares-cli/tests/orca_parity/plater_object_handles.rs`: Native-backed tests for the
  coordinate-aware drag entry points and `instance_frame` on turned, mirrored and two-copy cases;
  where Native slices, both lanes compare the saved project.
- `web/e2e/plateObjectHandles.spec.ts`: real drags of the Move arrow (N1) and Scale grabber (N3),
  a mirrored copy, and a copy of a two-copy object, checking the preview matrix during the drag,
  the released matrix in one undo step, and both Native lanes on the sliced plate.
