# Clipboard Live-Slice Mesh Preparation Reset

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Model.cpp:649-670` (`Model::add_object(const ModelObject &other)`): appends a deep-copied clipboard object whose live volumes already carry their normalized object-space transforms and centered meshes while preserving `ModelVolume::Source::mesh_offset`.
- `OrcaSlicer/src/slic3r/GUI/Selection.cpp:2127-2159, 3293-3362` (`Selection::copy_to_clipboard`, `Selection::paste_objects_from_clipboard`): copies selected instances into the clipboard and places each pasted object on the current plate at its new world offset.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2337-2358` (`normalize_volume_offsets`): runs once on initial 3MF import to fold a single volume's translation into `ModelInstance::transform` and clear the volume's translation.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain.rs` (`ProjectVolume::reset_live_mesh_preparation`)
- `crates/ares-core/src/project/domain/clipboard_object.rs` (`Project::append_clipboard_object`)

## Included Behavior

1. When `Project::append_clipboard_object` appends a clipboard snapshot under fresh object and volume ids, each cloned volume's `mesh_preparation` is reset to match its already-normalized live frame (`init_shift = (0, 0, 0)`, `component = volume.transform`, `key = volume.id as i32`) while preserving `source_shift` (`ModelVolume::Source::mesh_offset`) for project export.
2. When `PlaterSession` slices the live edited session (`selected_import_objects` -> `materialize_meshes` -> `normalize_volume_offsets`), pasted, cut-and-pasted, and cloned objects from 3MFs with non-zero `<component>` offsets or `init_shift` are no longer shifted a second time and do not collide with the source object's mesh-sharing key.
3. Live `PlaterSession` slicing matches both `save_project` reload slicing and Native OrcaSlicer 2.5.0 slicing of the saved project.

## Deferred / Unchanged Behavior

- Existing `save_project` serialization and `ModelVolume::Source::mesh_offset` provenance remain unchanged.
- `cut` and `split` already construct fresh `ProjectVolume` / `mesh_preparation` state and are unchanged.
