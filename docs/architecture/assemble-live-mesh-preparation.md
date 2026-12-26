# Assemble Live-Slice Mesh Preparation Reset

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/GUI_ObjectList.cpp:3132-3363` (`ObjectList::merge(true)`): merges selected objects or instances into a new `Assembly` `ModelObject` whose volumes carry baked member world transforms shifted around the assembly center while preserving `ModelVolume::Source::mesh_offset`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2202-2221, 4931-5052` (`selected_import_objects`, `materialize_meshes`): materializes volume transforms from `mesh_preparation` when scoping a plate for slicing.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/assemble/merge.rs` (`assign_volume_ids`)

## Included Behavior

1. When `assign_volume_ids` allocates fresh ids for an assembled object's volumes after `assemble_member` and `shift_volumes` bake each member's transform around the assembly center, it calls `volume.reset_live_mesh_preparation()` (`init_shift = (0, 0, 0)`, `component = volume.transform`, `key = volume.id as i32`, preserving `source_shift`).
2. Live `PlaterSession` slicing (`selected_import_objects` -> `materialize_meshes`) retains every assembled volume's offset, rotation, and scale instead of overwriting `volume.transform` back to its pre-assembly source transform.
3. Live `PlaterSession` slicing after `assemble` matches both `save_project` reload slicing and Native OrcaSlicer 2.5.0 slicing of the saved project.

## Deferred / Unchanged Behavior

- Saved 3MF export of assembled objects (`save_project`) and `ModelVolume::Source::mesh_offset` provenance remain unchanged.
