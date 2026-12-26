# Plater Plate Membership Sync and Lock Save Persistence

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Selection.cpp:539-551` (`Selection::center`) and `OrcaSlicer/src/slic3r/GUI/GLCanvas3D.cpp:5745-5774` (`GLCanvas3D::do_move`): centering a selection translates every selected instance to the target plate center, notifies `PartPlateList::notify_instance_update` for every moved instance (updating plate membership and running the spiral-vase plate check when crossing onto a new plate), and then runs Auto-Drop grounding.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8445` (`_add_model_settings_to_archive`): writes each plate's live `<metadata key="locked" value="true|false"/>` from `plate_data->locked`.
- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:10987-11045` (`Plater::priv::split_object`) and `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:7253-7385` (`PartPlateList::notify_instance_update`): each split result's instance `0` is placed on the plate matching its post-split position without duplicating it onto the source object's pre-split plate.

## Destination Boundary

- `crates/ares-core/src/plater/center.rs`: notify `notify_instance_update` for each centered instance before `drop_after_alignment()`.
- `crates/ares-core/src/plater/session.rs` (`PlaterPlate`), `crates/ares-core/src/plater/session/plates.rs`, `crates/ares-core/src/project/plate_config.rs`, `crates/ares-core/src/project/export/scene.rs`: carry `PlaterPlate::locked` into `edited_metadata` so `save_project` and `save_project_with_profiles` persist `lock_plate` edits.
- `crates/ares-core/src/plater/split.rs`: skip re-inserting instance `0` into pre-split plate sets after `notify_instance_update((first + result, 0), true)` places it on its post-split plate.

## Included vs Deferred

- Included: `center_object` / `center_objects` plate update, `lock_plate` 3MF save persistence, and single-plate membership for split result instance `0`.
- Deferred: none. Zero-instance `ProjectObject` guards in `instances.rs` / `split.rs` are omitted because every `ProjectObject` constructed in a `PlaterSession` carries at least one instance (`project/load/assemble.rs`, `delete_object.rs:84`).
