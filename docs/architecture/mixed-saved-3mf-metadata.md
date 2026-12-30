# Mixed saved 3MF writer metadata

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8306-8425`: `_add_model_config_file_to_archive` writes every object's config keys, each volume's subtype/matrix, source fields (`source_file`, `source_object_id`, `source_volume_id`, `source_offset_*`) only when `volume->source.input_file` is non-empty, and that volume's config keys.
- `bbs_3mf.cpp:8478-8500`: the same function writes each plate's metadata (`plater_id`, `plater_name`, `locked`, `bed_type`, sequence/map keys, instances).
- `bbs_3mf.cpp:2360-2374`, `Model.cpp:654`: a saved project followed by another CLI file merges the added object into the same model, retaining the saved object/volume/plate records and giving the added object the positional input filename as its source file identity. A trailing plain 3MF clears the plate instance list while keeping the plate metadata record.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/saved/objects.rs` (`saved_model`) and `saved/instances.rs`: the single-input saved writer's object builder (`saved_part` + synthesized model settings) is shared with the saved-first mixed route, so saved and added objects pass through the same metadata and source-field writer code; mixed routes allow the arranged build transforms that the plain loader previously wrote.
- `crates/ares-core/src/project/export/geometry/load/build.rs` / `geometry/many.rs` / `load.rs::finish_plain_load`: when a saved project leads the input list, use that saved builder and the saved plate builder instead of `build_plain_load`'s plain object metadata / `SavedPlate::plain`; plain-only and fresh STL inputs keep their existing metadata path.
- `crates/ares-core/src/project/export/saved_presets.rs`: mixed saved routes carry the same stored-members value into `write_package`.

## Included and Deferred Behavior
- **Included:** Saved instances keep only loaded plate identify ids from the first object record; later instances receive the merged model allocation when an extra input is appended.
- **Included:** Saved + STL, saved + OBJ and plain 3MF + STL with and without `--slice 0` and `--arrange 1`; object, volume and plate config keys, per-volume source fields, cleared trailing plate instances, and arranged saved build transforms (including nested external components) match Native.
- **Deferred:** Native build-item `p:path` admission and empty-mesh STL export.

## Verification
Public-API parity test exports all sixteen cells and compares every archive member against Native in both lanes.
