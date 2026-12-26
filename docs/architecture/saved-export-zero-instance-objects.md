# Saved 3MF Export: Zero-Instance Saved Objects

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7419-7427`: `_add_model_file_to_archive` writes `<object>` definitions independently of instance count and loops `for (const ModelInstance* instance : obj->instances)` to emit zero or more `<item>` entries in `<build>`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4502,8310-8314`: `_BBS_3MF_Importer` restores `auto_drop` onto the object and `_add_model_config_file_to_archive` writes `<object id="..." auto_drop="...">` from `obj->auto_drop` without requiring a live instance.
- `OrcaSlicer/src/libslic3r/Model.cpp:1583-1588`: `ModelObject::delete_instance` can leave a `ModelObject` with zero instances.

## Ares Destination Boundary

- `crates/ares-core/src/project/export/saved.rs` and `crates/ares-core/src/project/export/saved_presets.rs`:
  - Remove the `expected one saved instance per object` deferred rejection in `from_saved_selection` and the empty-instance check in `export_saved`.
  - When `object.instances()` is empty, retain `auto_drop` from `ObjectSettings::auto_drop` (`"0"` -> `false`, otherwise `true`) matching `bbs_3mf.cpp:4502,8313`.

## Included and Deferred Behavior

- **Included**: Exporting saved `Project` models containing objects with zero instances (e.g., after `delete_instance` or plate scoping), preserving object `auto_drop` and omitting `<build>` items for zero-instance objects.
- **Deferred**: Completely empty projects (`objects.is_empty()`).
