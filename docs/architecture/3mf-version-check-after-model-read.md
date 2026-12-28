# 3MF version refusal follows the model XML read

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads the 3MF model
first and checks the application version only after `Model::read_from_file`
returns successfully (`OrcaSlicer.cpp:1758-1780`). Inside model loading,
`load_bbs_3mf` parses the root model XML, its transforms, sub-models and
objects; any model-read failure returns false and `Model::read_from_file`
throws `Loading of a model file failed.` (`Model.cpp:542-558`), which the CLI
reports as `CLI_DATA_FILE_ERROR` -6 (exit 250). Only after the entire model read
succeeds does the BBL branch compare `file_version` against the current CLI
version and emit `CLI_FILE_VERSION_NOT_SUPPORTED` -24 (exit 232) at
`OrcaSlicer.cpp:1775-1780`. The metadata is therefore not allowed to reject the
package before an invalid model has had its chance to fail first.

Ares currently prefetches `_rels/.rels` and the root model and calls
`preset_version::check_root_model_bytes` immediately
(`project/load/profile_project.rs:18-46`). `ModelIdentity` only deserializes
metadata, so a newer-version package with a malformed model object, transform,
missing sub-model, or component-cycle failure returns `FileVersionNotSupported`
(exit 232) where Native fails model loading (exit 250).

The Rust destination is `project/load/profile_project.rs`,
`project/preset_version.rs`, and `project/load.rs`. Prefetching may keep
returning the relationship and root-model buffers for reuse, but it must not
check the version. The version check runs on the parsed root model metadata
after the full model parse/validation succeeds, before the loaded project is
returned; failures from the model read retain their 250 mapping and only a
successful read can produce `FileVersionNotSupported`/232. `--allow-newer-file`
continues to bypass the refusal.

Included: newer-version models with an invalid model XML/object type return the
model-load failure 250 first; newer-version models that load successfully still
return 232 with the existing CLI report. Existing current-version and
allow-newer behavior is unchanged.

Deferred: component-cycle text mapping (the cycle still fails model loading,
and is mapped with the other model failures), literal relationship targets,
repeated build-item plate membership, and the other 638 slices.

Tests use a plain 3MF with newer `Application` metadata, once with a valid model
and once with a model object type that Native refuses during model load, and
compare `--info`, `--export-stl`, `--export-3mf`, and `--slice` against live
OrcaSlicer in both lanes.
