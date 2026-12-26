# Backslash in Saved 3MF Object Names on `--export-3mf`

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7359-7363` (`_BBS_3MF_Exporter::_add_model_file_to_archive`): formats each split object member path directly as `boost::format("3D/Objects/%s_%d.model") % obj->name % backup_id`, writes `Target="/3D/Objects/<name>_<id>.model"` into `3D/_rels/3dmodel.model.rels`, writes `p:path="/3D/Objects/<name>_<id>.model"` on the component in `3D/3dmodel.model`, and emits `<metadata key="name" value="<name>"/>` into `Metadata/model_settings.config` without filtering `\` from object or volume names.

## Rust Destination

- `crates/ares-core/src/project/export/saved/transform.rs` (`safe_name`): allow `\` in saved object and volume names while continuing to reject `/` and `\0`.
- `crates/ares-core/src/project/export/scene.rs` (`write`): match `safe_name` by rejecting only `/` and `\0` on object names when building `3D/Objects/<name>_<id>.model` entries.

## Included Behavior

- Unsliced `--export-3mf` and sliced `--slice 0 --export-3mf` on saved 3MF projects whose object or volume names contain `\` (e.g. `foo\bar`) succeed with exit code `0` and emit byte-identical 3MF archives and `result.json` matching OrcaSlicer.

## Deferred Behavior

- Forward slash (`/`) in saved 3MF object names remains rejected in `safe_name` and `scene::write` to avoid introducing nested ZIP directory path segments or path-traversal surfaces; NUL (`\0`) remains rejected.
- Input CLI filename path-separator checks in `saved_presets.rs`, `sliced.rs`, `sliced/member.rs`, and `stl.rs` remain unchanged because callers pass basenames.
