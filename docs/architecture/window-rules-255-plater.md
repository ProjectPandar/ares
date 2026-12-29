# Plater window rules from OrcaSlicer v2.5.5

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
This slice ports the v2.5.0..v2.5.5 window rules that the Ares plater session and web app
already expose. The Ares destinations are the existing plater session modules; the web app
only shows their results.

## Arrange height tolerance

- **Upstream:** `ArrangeJob::check_unprintable` (`GUI/Jobs/ArrangeJob.cpp:748-753`) treats an item
  as too tall only when `height > params.printable_height + BuildVolume::SceneEpsilon`, so a
  model exactly as tall as the printer stays arrangeable.
- **Ares:** `crates/ares-core/src/plater/arrange_job.rs` applies the same `SCENE_EPSILON`
  tolerance from `project::plate_bounds` in the GUI arrange path.
- **Included:** the tolerance in the GUI arrange `check_unprintable`. **Deferred:** nothing;
  the CLI arrange branch remains unchanged, as upstream.

## Prime tower on a centred bed

- **Upstream:** `PartPlate::estimate_wipe_tower_polygon` (`GUI/PartPlate.cpp:4111-4131`) takes
  the bed origin from `m_bounding_box.min - m_origin` and clamps the tower inside
  `bed_x..bed_x+plate_width`, `bed_y..bed_y+plate_depth`, including the relocation areas.
- **Ares:** `crates/ares-core/src/plater/plate_list/wipe_tower.rs` uses the plate shape's
  minimum X/Y in the same clamp and relocation bounds.
- **Included:** the clamp and relocation bounds for every bed shape. **Deferred:** none.

## Plate filaments from part feature settings

- **Upstream:** `PartPlate::get_extruders` and `get_extruders_under_cli`
  (`GUI/PartPlate.cpp:3061-3300`) count the six feature filament ids set by a part, modifier
  or layer range, resolve ids past the last slot as the slicer/GUI does, and expand mixed
  filaments. The shared helpers are `printed_filament`, `print_wide_filament`,
  `append_feature_filaments` and `append_volume_and_layer_range_filaments`.
- **Ares:** `crates/ares-core/src/plater/plate_list/extruders.rs` ports those helpers and the
  stale-id resolution into the existing GUI and CLI walks.
- **Included:** feature ids on model parts and modifiers, layer ranges, stale print-wide and
  object/part ids, mixed expansion. **Deferred:** nothing.

## Fill bed instances on a spiral-vase plate

- **Upstream:** `FillBedJob::finalize` (`GUI/Jobs/FillBedJob.cpp:396-405`) calls
  `plate_list.notify_instance_update(m_object_idx, i, true)` for every instance the fill
  adds, so a spiral-vase plate applies its settings silently like the objects Fill bed with
  copies adds.
- **Ares:** `crates/ares-core/src/plater/fill_bed.rs` registers new instances through
  `notify_instance_update(..., true)` instead of the no-vase `register_instance_update`.
- **Included:** the new-instance registration and spiral-vase config without a notice.
  **Deferred:** nothing.

## Custom G-codes after deleting a plate

- **Upstream:** `PartPlateList::delete_plate` (`GUI/PartPlate.cpp:6763-6790`) and
  `remap_custom_gcodes` (`:7137-7200`), called by undo/redo (`GUI/Plater.cpp:15479-15535`),
  re-key `Model::plates_custom_gcodes` by plate id after a plate deletion; entries of a
  removed plate are kept for undo.
- **Ares:** `crates/ares-core/src/plater/session/plates.rs` shifts entries after the deleted
  plate index and drops the deleted plate's entry; the plater snapshot already restores the
  removed plate's entry with its plate. The tower position removal was already ported.
- **Included:** deleting a plate and undo/redo of it. **Deferred:** `move_plate_to_index`
  and its web menu entry; the web app has no move-plate action yet.

## Bed axes length

- **Upstream:** `Bed3D::set_shape` (`GUI/3DBed.cpp:348-352`) sets the axis stem to
  `0.1 * min(plate_size.x(), plate_size.y())` instead of the longest printable volume edge.
- **Ares:** `web/app/src/viewport/bed.ts` uses the short plate edge for `buildAxes`.
- **Included:** the stem length. **Deferred:** none.
