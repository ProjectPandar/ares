# Add geometry to the open plater (TODO 721 slice A)

This slice ports the add-only half of `Plater::priv::load_files`
(`OrcaSlicer/src/slic3r/GUI/Plater.cpp:8980-10510`) and
`Plater::open_3mf_file`'s `LoadGeometry` branch (`:18977-19043`): a 3MF loaded
with `LoadStrategy::LoadModel` only, a STEP file, or several model files join
the open session instead of replacing it.

## Upstream boundary

- `Model::read_from_archive` with `LoadModel` only (`Model.cpp:522-604`,
  `bbs_3mf.cpp:1979-2207`) parses geometry and `Metadata/model_settings.config`
  (object/volume names, part types, object settings, modifiers and paint),
  while skipping `project_settings.config`, embedded presets, filament
  sequences, plate records and auxiliary assets.
- `Plater::priv::load_files` applies the read-time questions (zero-volume
  removal, meter/inch hint, multipart merge), rotates objects by
  `preferred_orientation`, centers non-3MF/non-AMF geometry around the origin,
  centers 3MF geometry's instances around the current plate centre, then calls
  `load_model_objects` (`:10339-10510`). That appends fresh objects, asks
  `Object too large` from the current build volume minus 2 mm, grounds or keeps
  auto-drop off, initializes the assemble frame and places objects without
  instances at the current plate centre or nearest empty cell.
- `Model::add_object` copies object/volume configuration, paint, layer ranges,
  profiles and cut identity; object, volume and identify ids are fresh. The
  current project settings, presets, plates and current plate stay.

## Ares destination

- `project/geometry_file.rs` adds geometry readers around the existing model
  boundary: `read_model_file_geometry`, `read_step_geometry` and
  `read_three_mf_geometry`. They reuse `read_model_file`, the STEP
  tessellator/volume builder and `import_three_mf(LoadModel)`, return the same
  `LoadedModelFile` value and extend `ModelFileInfo` with typed `too_large`
  answers (`ratio`, `scale_mesh` for the >10000 one-button branch).
- `PlaterSession::add_geometry_files` / `add_geometry_file` in
  `plater/geometry.rs` are the one add path. They prepare each file with
  `prepare_raw`, apply the format-specific centering and `ensure_on_bed`
  rules, append through `Project::append_finished_model_objects` (which keeps
  the loaded metadata and allocates fresh ids), apply the size answers, set
  auto-drop/assemble and place the new instances on the current plate.
- WASM exposes the geometry readers as `ModelFileHandle` values
  (`readModelFileGeometry`, `readStepGeometry`, `readThreeMfGeometry`) and
  `PlaterSession.addGeometryFiles` through a `GeometryFileBatch`; the browser
  only asks the questions described by `ModelFileInfo`.

## Included and deferred

Included: 3MF geometry-only add, STEP add, multiple model files with the
existing merge/keep-Z rules, unit/multipart/too-large answers, fresh ids,
current-plate placement, auto-drop and assemble metadata, saved 3MF and
slicing. Deferred to later TODO 721 slices: the browser dispatcher and
project/geometry choice dialog, project Save/Save As/dirty/recent commands,
ZIP archive selection, and model-id/cloud import.
