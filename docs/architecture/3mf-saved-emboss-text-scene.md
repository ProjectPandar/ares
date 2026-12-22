# 3MF scene/plater Save emboss/text shapes (chain 3)

## Boundary and upstream behavior

Native's model-settings writer emits volume shape and text metadata
independently of the caller that saves the project
(`Format/bbs_3mf.cpp:8300-8430,10107-10161`): the same
`_add_model_config_file_to_archive` stream is used by GUI/plater Save and
saved-project export. Shape and text elements are written after volume
config metadata and before `mesh_stat`, and each retained `3D/*.svg`
member is inserted while that stream is built, i.e. after project
settings and before `Metadata/model_settings.config`
(`:8300-8430,10107-10132`).

Ares's scene writer already receives loaded volume payloads through
`export::geometry::model_part` and the shared `write_package` emitter
already writes shape/text XML plus retained SVG members from the exported
objects. The remaining scene/plater refusal is the parametric-shape guard
in `crates/ares-core/src/project/export/scene.rs`, which also leaves
`PartSettings::has_parametric_shape` without callers.

## Included

- Remove the `scene::retain_part_settings` refusal for text/embossed
  shapes and drop the now-unused `PartSettings::has_parametric_shape`
  helper.
- Emit retained shape/text payloads and `3D/*.svg` members through the
  scene writer used by `export_project_3mf`, `PlaterSession::save_project`,
  `PlaterSession::save_project_with_profiles`, and the wasm
  `saveProject` adapter (`crates/ares-wasm/src/plater/save.rs` delegates
  to core `PlaterSession::save_project`).
- Verify Native loads, exports and slices the Ares-scene-saved archive
  and that reload + resave preserves the shape/text/SVG payload and
  member ordering, covering shape+text+SVG and text-only legacy shapes.

## Deferred

- Local filesystem SVG fallback when retained `file_data` is absent
  (chain 1 deferral).
- Duplicate shared SVG archive members (chain 1 deferral).
