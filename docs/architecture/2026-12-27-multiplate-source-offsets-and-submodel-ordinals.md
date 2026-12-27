# Multi-Plate `source_offset` Seeding and Selected-Plate Submodel Backup Ordinals

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:5346-5374` (`_add_volume`): tracks loaded meshes in `m_shared_meshes` across all objects and plates in the loaded `Model`. The first loaded volume for each mesh sharing key calls `object.add_volume(std::move(triangle_mesh))` (`Model.cpp:2793-2808`), seeding `source.mesh_offset` (`source_offset_x/y/z`) from the mesh centering shift; subsequent volumes sharing that mesh call `object.add_volume_with_shared_mesh(*shared_volume)` and keep `(0, 0, 0)`. Under single-plate CLI selection (`--slice N`), unselected plates are not loaded, so the first loaded volume on plate `N` becomes the fresh owner (`bbs_3mf.cpp:5348-5352`).
- `OrcaSlicer/src/libslic3r/Model.cpp:747-760` (`Model::set_object_backup_id`, `Model::get_object_backup_id`) & `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4405,7354-7363`: during import, every object carrying a restored `p:UUID` backup ID raises `next_object_backup_id = max(next_object_backup_id, uuid + 1)`. During export, `get_object_backup_id(*obj)` lazily assigns `next_object_backup_id++` only to the objects actually exported (for `--slice N`, only plate `N`'s objects). Thus, when no object carries a restored backup ID, `--slice 2 --export-3mf` assigns backup ID `1` (`3D/Objects/<name>_1.model`), while a project where plate 1 carried restored backup ID `1` raises `next_object_backup_id` to `2` and assigns `2` (`3D/Objects/<name>_2.model`) to an unnumbered plate-2 object.

## Rust Destination

- `crates/ares-core/src/project/export/source_offsets.rs` (`seeds`): remove the single-plate/single-object guard (`let ([_], [object]) = ...`) and key seeds by `(object_id, volume_id)` (`BTreeSet<(u32, u32)>`). Seed the first non-`3D/3dmodel.model` volume per `mesh_sharing_key()` across all instanced objects in `project.objects()`, leaving shared/reused volumes unseeded (`0, 0, 0`).
- `crates/ares-core/src/project/export/saved.rs` (`from_saved_selection`):
  - Check `offset_seeds.contains(&(object.id(), volume.id()))` when building each `saved_part` so identical part IDs on distinct objects do not collide.
  - Keep computing the initial `next` backup ID across `full_project.objects()` (`set_object_backup_id` high-water mark), but assign `fallback_backup_ids` only for `project.objects()` (the selected/exported objects, matching lazy `get_object_backup_id` in `bbs_3mf.cpp:7354`).

## Included Behavior

- Multi-plate and multi-object saved 3MF exports (both unsliced and `--slice 0`/`--slice N`) seed `source_offset_x/y/z` on fresh split meshes and keep `(0, 0, 0)` on shared meshes.
- `--slice N --export-3mf` on multi-plate saved 3MFs without restored `p:UUID` backup IDs emits `3D/Objects/<name>_1.model`, while preserving `3D/Objects/<name>_2.model` when an earlier plate carried restored backup ID `1`.

## Deferred Behavior

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6218` defines `typedef std::map<ModelObject const *, ObjectData> ObjectToObjectDataMap;`, causing upstream unsliced multi-object `Metadata/model_settings.config` exports to emit `<object>` elements in raw heap-pointer order (non-deterministic across runs and ASLR configurations; official vs seeded lanes flip `<object id="2">` and `<object id="3">`). Ares intentionally preserves deterministic project object order and does not emulate heap-pointer ordering.
