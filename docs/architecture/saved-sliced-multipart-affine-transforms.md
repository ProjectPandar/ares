# Saved Sliced 3MF Export: Multipart Objects and Non-Translation Source Transforms

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:5360-5368`: each volume's `source.transform` is restored independently from `Metadata/model_settings.config` `matrix` and `3D/3dmodel.model` component `transform`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7420-7426,7555`: `_add_model_file_to_archive` writes build-item transforms and per-volume component transforms identically for unsliced and sliced 3MF exports, without restricting multi-part objects or non-translation `source.transform` matrices.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2337-2358,8362-8375`: `Metadata/model_settings.config` serializes each part's `matrix` as `volume.transform * volume.source.transform` for all volumes in an object on both unsliced and sliced routes.

## Ares Destination Boundary

- `crates/ares-core/src/project/export/saved/transform.rs`, `crates/ares-core/src/project/export/saved/instances.rs`, and `crates/ares-core/src/project/export/saved.rs`:
  - Remove the sliced-route-only single-volume and translation-only `source_transform` rejection from `supports_build_transform` and drop the unused `sliced_route: bool` parameter from `supports_build_transform` and `saved_instance`.
  - Keep `saved_part.rs` (`model_part`) writing `transform = volume.transform()` and `matrix = volume.transform().then(volume.source_transform())`, matching `bbs_3mf.cpp:5360-5368,8362-8375`.

## Included and Deferred Behavior

- **Included**: Sliced saved 3MF export of objects with non-translation build transforms that have multiple parts or non-translation `source_transform` matrices, provided object/volume names, provenance keys, `auto_drop`, empty `module`, and invertible build affine checks pass.
- **Deferred**: Non-translation build transforms with `auto_drop="0"`, non-empty `module`, non-invertible build affine matrices (`bbs_3mf.cpp:4464-4472`), or unsupported provenance metadata keys.
