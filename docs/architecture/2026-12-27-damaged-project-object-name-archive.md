# Damaged Project Object Names Inside the 3MF Archive

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7354,7468`: the saved-project exporter writes `3D/Objects/<object name>_<backup id>.model` and its relationship target from the raw object name; `/` remains an archive path separator rather than a refusal.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7062-7100`: the model relationship file records those raw target paths.

## Rust Destination

- `crates/ares-core/src/project/export/saved/transform.rs` / `saved/instances.rs`: remove the `safe_name` refusal for `/` and NUL in saved model export and keep Native's raw object names when writing archive members.
- STL filename handling stays on the existing TODO 589 written-path policy (separator names write nothing and exit normally).

## Included Behavior

- `Metadata/model_settings.config` object names `a/b`, `/abs`, and `a/` export a 3MF with Native's nested `3D/Objects/...` member names and relationships.

## Deferred Behavior

- OS-specific path sanitization for direct STL filenames remains unchanged.
