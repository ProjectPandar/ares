# Plater: World and Object coordinates for one whole copy

Port of the coordinate selector and the Position, Scale and Size fields of
`GizmoObjectManipulation` for one selected copy (OrcaSlicer 2.5.0, `40ecc66f7`).
Upstream paths are relative to `src/slic3r/GUI/` unless noted. Until this slice the panel and the
plater session edited the fields in world coordinates only, always the first copy of the selected
object, and "Reset scale" took three undo steps.

## Upstream boundary

| Upstream | Behaviour |
| --- | --- |
| `Gizmos/GizmoObjectManipulation.cpp:115-205` (`update_settings_value`) | For one full instance in Object (`Instance`) coordinates: Position is `0` (labelled "Relative", `:880-885`); Size is the box along the instance's axes (`get_bounding_box_in_current_reference_system`, `Selection.cpp:1126-1196`); the unscaled size is `get_full_unscaled_instance_local_bounding_box` (`:1088-1105`); Scale is `size / unscaled * 100`. In World coordinates they are the world box, `get_unscaled_instance_bounding_box` (`:1008-1027`) and the offset (`:127`). |
| `GizmoObjectManipulation.cpp:317-349` (`change_position_value`) | An edit sets the cached field on one axis and translates by the difference. A value equal to the cached rounded value within `EPSILON` (1e-4) does nothing. `TransformationType` is relative, plus `Instance` in Object coordinates. |
| `Selection.cpp:1279-1341` (`translate`) | In instance mode with `transformation_type.instance()`, the instance offset becomes `offset + get_rotation_matrix() * displacement` (`:1288-1290`); the rotation is `extract_rotation_scale`'s proper rotation (`libslic3r/Geometry.cpp:431-464`), with its scale and mirror factor excluded. The linear part is unchanged. Then `synchronize_unselected_instances(NONE)` (`:1328-1330`; only Z follows) and `ensure_not_below_bed()` (`:1334-1335`). |
| `GizmoObjectManipulation.cpp:408-461` (`change_scale_value`, `change_size_value`) | The edited axis replaces the cached Percentage or Size; the resulting absolute factors are divided by the full unscaled instance box: world box in World coordinates, local box in Object coordinates. Values `<= 0` or equal to the cached rounded value within `EPSILON` do nothing. |
| `GizmoObjectManipulation.cpp:463-481` (`do_scale`) | `TransformationType` is absolute, or `Instance` in Object coordinates; the uniform toggle copies the edited axis's factor to all three; `limit_scaling_ratio` caps each axis at `MAX_NUM` 9999.99 mm (`:484-490`). |
| `Selection.cpp:1627-1706` (`scale_and_translate`) | An absolute factor becomes relative through `original_box.size() * scale / current_box.size()` (`:1632-1646`); `original_box` is the world unscaled box in World and the full unscaled local box in Object. In Object coordinates the new instance matrix is `T(world_pivot) * T(offset) * R * S * diag(relative) * T(-local_pivot)`, where `world_pivot = dragging_center - offset`, `local_pivot = matrix_no_offset^-1 * world_pivot` and `R, S` come from Eigen `computeRotationScaling` (`:1655-1663`). In World coordinates it is `T(dragging_center) * diag(relative) * T(-dragging_center) * M` (`:1664-1666`). Then `synchronize_unselected_instances(GENERAL)` (`:1693-1697`). |
| `GizmoObjectManipulation.cpp:609-616` (`reset_scale_value`) | One snapshot named "Reset scale", then the three Scale axes set to 100 in the current coordinate system. |
| `GizmoObjectManipulation.cpp:845-855, 1373-1383` | Move offers World and Object, and only World for several full objects. Scale offers World, Object and Part, with Part removed for one whole object and both removed for several. Rotate is fixed at World (`Gizmos/GLGizmoRotate.cpp:603-612`). |
| `Gizmos/GLGizmoMove.cpp:111-116, 443-464`, `Gizmos/GLGizmoScale.cpp:304-315`, `Gizmos/GLGizmosManager.cpp:430-438` | One choice is shared by the panels. With one whole object selected, `get_selected_single_volume` returns null and leaves the index pair `-1,-1`, so moving straight to another whole object keeps the choice (`:446-448`). Selecting a part changes the pair and Move sets Object, Scale sets Part. Several whole objects fall back to World (`:846-854, 1373-1383`). An empty selection deactivates the gizmo (`GLGizmosManager.cpp:436`); reopening it resets the last indices to `-2,-2` and sets World for a whole object (`GLGizmoMove.cpp:111-116, 443-464`). |
| `GizmoObjectManipulation.cpp:628-644` | Changing the coordinate choice takes no undo step. |

## Ares destination

- `crates/ares-core/src/plater/coordinates.rs`: `CoordinateType` (`World`, `Object`), the
  Object/World position field values, the Object box sizes, the Object translation
  (`offset + R * d`), and the coordinate-aware absolute scale conversion and transform. It calls
  the existing `Selection` sync, bed limit and drop steps in the same order as chain 0: edit,
  sync, `ensure_not_below_bed` (moves only), plates, Auto Drop.
- `crates/ares-core/src/plater/session.rs` and `scale.rs`: delegate the Position, Scale, Size and
  field-value entry points to it. Existing world behaviour stays byte-identical.
- `crates/ares-wasm/src/plater/transform/coordinates.rs`: `setPosition`, `setScale`, `setSize`,
  `scaleAndSize` and `positionFields` take `"world"` or `"object"`. The TypeScript client and
  worker protocol carry the same choice.
- `web/app/src/sidebar/ObjectManipulation.tsx`: one World/Object selector in "Object operations",
  Rotate labelled World; Position becomes "Relative" with zeros in Object; the panel edits the
  instance selected in the list (`selectedInstance`, else the first); while a volume is selected
  the fields are disabled; reset scale takes one snapshot; a field edit equal to the shown value
  takes no snapshot. The selector starts at World, keeps its choice across one whole object to
  another, falls back to World for several whole objects and after an empty or part selection.

## Expected values

Derived from the formulas above; lengths in mm. Cube fixture: 10 mm cube at (110, 110, 5)
(`tests/parity/orca_cli_ender3.3mf`). `Rz45`, `Rx30` are rotations about the named axis.

| Case | Derivation | Expected |
| --- | --- | --- |
| N1: turned 45° about Z, Object Position X 10 | `d` in Object axes is `Rz45 * (10, 0, 0)`, added to the offset; the rotation is unchanged | offset `(110 + 10/√2, 110 + 10/√2, 5)`, linear `Rz45` |
| N2: tilted 30° about X and grounded at `z = 5·(cos 30° + sin 30°) = 6.8301270189`, Object Position Z 10 | Object Z is world `Rx30 * (0, 0, 10) = (0, -5, 8.6602540378)`; the copy floats to `z 15.490127`, then `do_move` drops its lowest point (at height 10) to 0 | offset `(110, 105, 6.8301270189)`, linear `Rx30` |
| N3: turned 45° about Z, Object Size X 12, uniform off | before: Size shows `10, 10, 10` (object box, not world box `14.1421356, 14.1421356, 10`); original local box `10, 10, 10`; current object box `10, 10, 10`; absolute factor `(1.2, 1, 1)` makes relative `(1.2, 1, 1)`; `Rz45 * diag(1.2, 1, 1)`, pivot is the cube centre so the offset stays | linear `Rz45 * diag(1.2, 1, 1)`, offset `(110, 110, 5)`; fields Size `12, 10, 10`, Scale `120, 100, 100` |
| Scaled and turned: World Scale X 120, turn 45° about Z, Object Size Y 12 | current object box `(12, 10, 10)`, original `(10, 10, 10)`, absolute factor `(1.2, 1.2, 1)` gives relative `(1, 1.2, 1)`; `Rz45 * diag(1.2, 1, 1) * diag(1, 1.2, 1)`; offset unchanged | linear `Rz45 * diag(1.2, 1.2, 1)`, offset `(110, 110, 5)` |
| Mirrored along X then turned 45° about Z, Object Position X 10 | `extract_rotation_scale` of `Rz45 * diag(-1, 1, 1)` is proper rotation `Rz45` and scale `diag(-1, 1, 1)`; displacement `Rz45 * (10, 0, 0)` | linear `Rz45 * diag(-1, 1, 1)`, offset `(110 + 10/√2, 110 + 10/√2, 5)` |
| Same mirrored object, Object Size X 12 | object box and local box are `(10, 10, 10)`; relative `(1.2, 1, 1)`; `(R*S) * diag(1.2, 1, 1)` keeps the mirror and scales the object's X column | linear `Rz45 * diag(-1.2, 1, 1)`, offset unchanged |
| Copies with different Z turns, Object Position X 10 then Z -2 on the 45° copy | `Rz45 * (10, 0, -2) = (7.0710678, 7.0710678, -2)`; sync `NONE` gives the other copy the new Z 3, keeping its (130, 110) and `Rz90` | A `Rz45`, `(97.0710678, 117.0710678, 3)`; B `Rz90`, `(130, 110, 3)` |

The position fields in Object show `0, 0, 0` after each of these edits, as upstream (`:139-141`).

## Reset rules in the web panel

The panel is always open, modelling an open Move gizmo. World is the initial value. One whole
object to another whole object directly keeps the choice. Several whole objects offer World only
and set it. A part selection disables the fields and resets the choice; leaving it starts World, as
the upstream index pair changes from the part to `-1,-1`. An empty selection resets to World, as
the gizmo closes and reopens. The choice is not an undo step.

## Included and deferred

- **Included:** Move and Scale/Size field values and edits in Object coordinates for one whole
  copy, the Object `Relative` label, reset scale as one undo step, no undo step for a no-op field
  edit, editing the selected copy, disabling the fields while a part is selected, and the chain 0
  sync/bed/drop order for Object moves and scales.
- **Deferred:** drag handles and their preview in object axes (chain 2); alignment and distribute
  in object coordinates (chain 3); the panel for a selected part (chain 4); "Reset rotation"
  (upstream `RESET` sync type, not ported); editing several selected copies at once.

## Verification

- `crates/ares-cli/tests/orca_parity/plater_coordinates.rs` checks N1, N2, N3, the scaled-and-turned,
  mirrored, and two-copies-with-different-Z-turns cases against transforms and fields. Where Native
  can slice the saved project, both lanes slice it; the 30° tilt is checked on transforms only as in
  chain 0, because an edge-standing cube has an empty first layer.
- `crates/ares-cli/tests/orca_parity/plater_coordinate_bindings.rs` checks the WASM coordinate
  arguments against the same core edit and saved project.
- `web/e2e/plateCoordinates.spec.ts` drives the selector and fields: N1/N3, Relative label, reset
  scale in one undo step and redo, no-op field edit adds no undo step, the second copy selected in
  the list, the part selection disables the fields, the World reset rules, and both Native lanes on
  the sliced plate.
