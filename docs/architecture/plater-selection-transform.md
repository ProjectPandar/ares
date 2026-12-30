# Plater: one selection transform entry for move, rotate and scale

Port of the `Selection` transforms and the canvas follow-up (`GLCanvas3D::do_move` /
`do_rotate` / `do_scale`) for every selection type (OrcaSlicer 2.5.5 `Selection.cpp:1279-1453,
1635-1712`; `GLCanvas3D.cpp:5775-6140`). One core entry, `PlaterSession::transform_selection`,
owns the selection math, the unselected-copy follow-up, the bed limit and the Auto-Drop step.
The single-instance calls are wrappers that build their volume keys and call the same entry:

- `translate_instances_in`, `translate_instances`, `translate_instance` -> `Translate`
- `rotate_instances`, `rotate_instance`, the rotation fields -> `Rotate`
- `scale_instance_in`, `scale_instance`, `set_scale` / `set_size` / `reset_scale_value`,
  mirror and scale-to-fit -> `Scale`

There is no second transform calculation beside these wrappers.

## Entry and keys

`transform_selection(mode, keys, operation)`:

- `mode` is the explicit `Selection::EMode` (`SelectionMode::Instance` or `Volume`); the core
  never guesses it from the keys.
- `keys` are `SelectionKey { object, volume, instance }`, sorted in the original volume order
  object, part, instance. Duplicate keys collapse.
- `operation` is `Translate { displacement, coordinates }`, `Rotate { radians }` (world-axis
  Euler angles, `Geometry::rotation_transform`) or `Scale { factor, coordinates, absolute }`.
  `absolute` is the panel's absolute scale mode (`GizmoObjectManipulation::do_scale`).

The selection type (`Selection::update_type`, `Selection.cpp:2317-2455`) is computed on the
same keys to select the exact branches: `SingleVolume` / `MultipleVolume` / `SingleModifier` /
`MultipleModifier` / `Mixed` / `SingleFullInstance` / `MultipleFullInstance` /
`SingleFullObject` / `MultipleFullObject`. Wipe tower and assembly view stay out.

The WASM binding is `transformSelection(mode, keys, operationJson)`; `keys` are flat
`(object, part, instance)` triples and `operationJson` is one of
`{"kind":"translate","displacement":[x,y,z],"coordinates":"world"}` (coordinates defaults to
`world`), `{"kind":"rotate","radians":[x,y,z]}`, or
`{"kind":"scale","factor":[x,y,z],"coordinates":"world","absolute":false}`.

## Rules

| Operation | Instance mode | Volume mode |
| --- | --- | --- |
| Translate (`Selection.cpp:1283-1349`) | World: `T(displacement) · old`; Object: offset plus `rotation(old) · displacement`. Then `synchronize_unselected_instances(NONE)` and `ensure_not_below_bed` (instance path). | World: `transform_volume_relative` with `m_cache.dragging_center` (selection box centre); Object: model-frame displacement on the volume transform. Then `ensure_not_below_bed`: `SingleVolume` / `MultipleVolume` shift each selected volume offset Z when its instance top is below `SINKING_MIN_Z_THRESHOLD`, other types raise whole instances. |
| Rotate (`Selection.cpp:1351-1453`) | `T(pivot) · R · T(-pivot) · old` with `pivot = get_bounding_sphere().first` over the selected volumes; sync `NONE` when the largest absolute rotation axis is Z and the rotation is not zero, otherwise `GENERAL` (`:1425-1435`). | `transform_volume_relative` world in model frame around the selection bounding-sphere pivot. Unselected copies share the volume transform in the model (the equivalent of `synchronize_unselected_volumes`). |
| Scale (`Selection.cpp:1635-1706`) | World: `T(centre) · S(relative) · T(-centre) · old` with `centre = get_bounding_box().center()`, then `synchronize_unselected_instances(GENERAL)`. Object: each instance scales in its own rotation frame about the common centre (`:1663-1678`). | World: `transform_volume_relative`; a single volume/modifier scales about its own offset (`set_independent`, `:1681-1700`), several volumes about the common centre. Object: model-frame scale about the volume offset or the mapped centre. |

An `absolute` scale converts to a relative factor only for an Instance-mode single full
instance (`Selection.cpp:1640-1654`): `relative = original_unscaled_box × factor / current_box`;
World uses the world box, Object the oriented box (current) and local box (original). Every
other selection uses the factor as relative, matching the original.

## Canvas follow-up

- Translate notifies the selected instances (or every instance of an object whose part moved in
  Volume mode), then runs `do_move`'s Auto-Drop for every instance in the project.
- Rotate and Scale save every instance's `instance_bounding_box().min.z` before the edit,
  notify every instance of the edited objects, then run `do_rotate` / `do_scale`'s Auto-Drop
  (`drop_after_transform`) on every instance: a drop happens when Auto-Drop is on, the manual
  edit moved the instance and either it was not sinking before or its lowest point is now above
  `SINKING_Z_THRESHOLD`. A sinking instance stays sinking.
- Volume transforms live on the shared `ProjectObject::volumes` model, so an edited volume
  transform is automatically the same on every copy, as `synchronize_unselected_volumes` writes
  it for the GUI's per-instance `GLVolume` copies.

## Reference table

The expected numbers come from the original 2.5.5 window on `multi-selection.3mf`, not from the
formulas. The fixture holds six objects: a mirrored 10 mm cube, a sinking cube at Z -3, a cube
with three copies, a cube with two copies, a three-part object with two copies, and a
three-volume object with one normal part plus a modifier. Five selections were driven through
the original Move / Rotate / Scale panels and saved as 3MF:

1. `two-objects`: Mirror + Sunk (MultipleFullObject, contains the mirrored and sinking object)
2. `two-copies`: copies 0 and 1 of Triple (MultipleFullInstance)
3. `whole-two-copies`: both Pair copies (SingleFullObject)
4. `two-parts`: Part1 + Part2 of Parts instance 0 (MultipleVolume; the unselected volume stays,
   and the transformed volume transforms apply to both copies)
5. `part-modifier`: Part1 + the modifier of Modifier (Mixed, Volume mode)

Each selection was saved after move (10, 5, 0), rotate 30° about Z, rotate 20° about X and
uniform scale 150 % (20 entries). `tests/parity/plater-selection/reference.json` holds every
saved build item transform (`instances`) and component transform (`volumes`) per object.
`plater_selection_transform.rs` loads the fixture, calls `transform_selection` for each entry
and compares every instance and volume transform; the WASM binding is compared with the core
saved project for every entry. The saved native 3MFs and panel pictures are in
`~/ares-evidence/worker25/todo749/reference/` and the last-digit differences are in the slice
report.
