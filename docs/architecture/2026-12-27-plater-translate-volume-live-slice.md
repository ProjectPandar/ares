# Plater `translate_volume` Live-Slice Frame Parity

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Selection.cpp:1774-1789` (`Selection::translate` with `local = false`): translates a volume in world space by mapping the world displacement through the inverse linear part of the owning instance transform and adding the result to the volume offset.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2337-2358` (single-volume offset redistribution on 3MF load, ported in `crates/ares-core/src/project/domain/volume_offsets.rs:5-38`): moves a single-volume `<component>` translation `v` into `object.instances` (`loaded = imported * T(v)`) while `object.import_instances` preserves `T(-v)` and `volume.mesh_preparation.component` holds the pre-normalized component transform.
- `OrcaSlicer/src/libslic3r/Model.cpp:2965-3027` (`ModelVolume::split` live-frame reset, mirrored in `crates/ares-core/src/project/domain/split.rs:154`): when an in-place volume edit rebinds a volume's geometry/transform in the live normalized frame, the object's `import_instances` follow the live `instances`.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/plater_edits.rs` (`Project::translate_volume`, called by `PlaterSession::align_parts`, `PlaterSession::distribute_parts`, and `PlaterSession::drop_parts`).

## Root Cause

`Project::translate_volume` previously called `volume.set_mesh_preparation(Point3d::new(0.0, 0.0, 0.0), volume.transform, volume.id() as i32)` after applying `local` to the already-normalized `volume.transform`, which:

1. Clobbered `volume.mesh_preparation.component` with the normalized transform (without `+v`) and zeroed `init_shift` and `source_shift`, **without** updating `object.import_instances` to match `object.instances`.
2. During live `PlaterSession` slicing (`crates/ares-core/src/project/domain/import_scope.rs:36-40`), `selected_import_objects` restores `object.import_instances` (`T(-v)`) and runs `materialize_meshes` + `normalize_volume_offsets`. Because `mesh_preparation.component` no longer carries `+v`, the single-volume object is shifted by `-v` (for example sinking 3.00 mm below the bed on `painted-gradient.3mf`, losing 15 of 30 layers, and sinking 7.50 mm on `3mf-import-production-components/control.3mf`, losing 39 of 75 layers), whereas `save_project` and Native OrcaSlicer v2.5.0 slice the full model at its live normalized position.

## Included Behavior

- Rebind the translated volume's live `mesh_preparation` via `volume.reset_live_mesh_preparation()` (preserving `source_shift`, matching `clipboard_object.rs` and `assemble/merge.rs`).
- Synchronize `object.import_instances = object.instances.clone()` so live session slicing uses the same normalized instance frame as `save_project` and Native OrcaSlicer v2.5.0.

## Deferred Behavior

- None; multi-volume objects already skip `normalize_volume_offsets` (`volume_offsets.rs:8`), so their `import_instances` already equal `instances`.
