# Saved 3MF objects sharing one backup identifier

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Model.cpp:747-760`: `set_object_backup_id` stores an
  identifier per `ModelObject` in the model's pointer-keyed map and raises
  `next_object_backup_id` only for fallback allocations; two objects may carry
  the same restored identifier.
- `bbs_3mf.cpp:4400-4406`: an importer restores the backup identifier from the
  root model object UUID when it ends in `OBJECT_UUID_SUFFIX`.
- `bbs_3mf.cpp:2216-2222`: with a selected CLI plate the importer retains only
  the build items that belong to that plate before plate membership is reloaded
  (`PartPlate.cpp:8562-8690`); objects on other saved plates do not enter the
  sliced model.
- `bbs_3mf.cpp:7354-7361,7396-7450`: the writer uses the backup identifier as
  the split-mesh filename suffix. When several objects share it, every object
  writes the same `3D/Objects/<name>_<backup_id>.model` member name, and the
  archive contains one member per object even though the names repeat.
- `bbs_3mf.cpp:7534`: build-item and object UUIDs derive from the object
  identifiers; duplicate identifiers still produce distinct deterministic UUID
  suffixes in the written model.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/members.rs::write_members` detects
  entries whose ZIP member names repeat, writes each through a same-length
  unique placeholder, and `restore_duplicate_names` rewrites local and central
  headers back to the repeated name after the archive is complete.
  `zip_records::write_native_fields` runs while the placeholders are unique so
  its ZIP central/local header pass visits every duplicate record.
- `crates/ares-core/src/project/export/mesh_resources.rs::ObjectEntry` keeps
  each object's restored `backup_id`; the shared mesh planner records the first
  owner's path and lets later objects share the same resource path without
  giving them a fresh identifier.
- `crates/ares-core/src/project/export/saved/objects.rs` and
  `project/export/sliced/selection.rs` keep restored backup identifiers on the
  exported objects (including after a selected-plate or arranged slice), while
  copies created by `--repetitions` remain identifier-less for writer-order
  allocation.
- `crates/ares-core/src/project_slice/cli_plates/archive.rs` applies the
  selected saved plate scope before `initialize_slice_plates` reloads geometry,
  matching the importer's plate filter so objects on other plates are absent
  from the sliced project.

## Included and Deferred Behavior
- **Included:** saved projects whose objects share one backup identifier and
  whose names collide on the split-mesh path; unsliced `--export-3mf`,
  `--slice 1 --export-3mf`, and `--arrange 1 --slice 0` keep every selected
  object, its repeated split member, and the Native object ordering rules
  (model object blocks are compared modulo Native's pointer-order permutation).
- **Deferred:** painted texture facets remain refused until texture
  displacement loading is implemented; repeated-copy fit is covered separately
  by the arranged repetitions boundary.

## Verification
Parity tests export `tests/parity/backup-id-edges/cut3-same.3mf` through the
unsliced, selected-plate slice, and arranged export routes and compare complete
archives with Native in both lanes.
