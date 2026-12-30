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
  `load_model_objects` (`:10339-10510`). The multi-file merge/auto-drop answer
  is asked before that call; a batch containing a 3MF uses `one_by_one`
  (`:9008-9015`) so `merge_files`/`auto_drop` have no meaning and each file
  loads separately with auto-drop on.
- `load_model_objects` adds fresh objects (`object->sort_volumes(true)` order:
  part, negative, modifier, support), adds default instances at the ORIGIN,
  measures `Object too large` on those final objects (after unit answers and
  merging) against the current build volume minus 2 mm, applies the one answer
  per question, grounds or keeps auto-drop off, stores the assemble frame
  BEFORE placement (`(0, 0, z)` for new objects), and only after all objects
  are appended runs `get_nearest_empty_cell` for the new instances. Since
  `get_empty_cells` keeps a cell outside ANY hull, the instance at the origin
  makes the original pick the plate centre for the second STL as well.
- `Model::add_object` copies object/volume configuration, paint, layer ranges,
  profiles and cut identity; object, volume and identify ids are fresh. The
  current project settings, presets, plates and current plate stay.

## Ares destination

- `project/geometry_file.rs` adds geometry readers around the existing model
  boundary: `read_model_file_geometry`, `read_step_geometry` and
  `read_three_mf_geometry`. They reuse `read_model_file`, the STEP
  tessellator/volume builder and `import_three_mf(LoadModel)` and return the
  same `LoadedModelFile` value; they carry no bed size and no size answers.
- `plater/geometry.rs` has two steps on the session:
  `prepare_geometry_file(s)` applies the unit/multipart answers and the
  merge/auto-drop choice, centers geometry, adds default instances at the
  ORIGIN, builds the final merged objects and returns `PreparedGeometry` with
  `questions()` (`ModelTooLarge`: `ratio`, `scale_mesh` for the >10000 branch,
  measured on those final objects with the session's bed minus 2 mm).
  `add_geometry_files(prepared, answers)` requires exactly one boolean answer
  per question (a wrong count is `InvalidInput`), appends through
  `Project::append_finished_model_objects` (volume sorting, kept metadata,
  fresh ids), applies the size answers, sets auto-drop, stores the assemble
  frame before placement and places new instances on the current plate using
  the origin-in-the-search empty-cell rule.
- WASM exposes the geometry readers as `ModelFileHandle` values
  (`readModelFileGeometry`, `readStepGeometry`, `readThreeMfGeometry`),
  `PlaterSession.prepareGeometryFiles` returning a `PreparedGeometry` handle
  (`questions()` JSON) and `PlaterSession.addGeometryFiles(prepared,
  answers_json)` through a `GeometryFileBatch`; the browser only asks the
  returned questions.

## Included and deferred

Included: 3MF geometry-only add, STEP add, multiple model files with the
existing merge/keep-Z rules, unit/multipart/too-large answers, fresh ids,
current-plate placement, auto-drop and assemble metadata, saved 3MF and
slicing. Deferred to later TODO 721 slices: the browser dispatcher and
project/geometry choice dialog, project Save/Save As/dirty/recent commands,
ZIP archive selection, and model-id/cloud import.
