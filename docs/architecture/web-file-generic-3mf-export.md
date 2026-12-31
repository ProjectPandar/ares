# Generic 3MF window export

Status: slice 2 design. Upstream: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). Paths below are relative to `src/slic3r/GUI` unless noted.

## Source boundary

- File > Export > `Export Generic 3MF...` (`MainFrame.cpp:3156-3159`) is
  enabled by `MainFrame::can_export_model()` (`:2034-2037`): a plater with at
  least one model object. It calls `Plater::export_core_3mf`
  (`Plater.cpp:19788-19794`).
- `export_core_3mf` opens `get_export_file(FT_3MF)` (`:10555-10655`): dialog
  title `Save file as`, wildcard `3MF files (*.3mf)`, overwrite prompt;
  suggested name comes from `get_export_file_path(FT_3MF)` (`:10507-10553`):
  saved project path, else project name, else selection/first object export
  name, else `Untitled`, extension replaced with `3mf`; Windows appends `.3mf`
  and asks before replacing.
- It then calls `export_3mf(path_u8, SaveStrategy::Silence)` (`:19793`).
  `export_3mf` (`:20525-20817`) adds `Zip64` (`:20701`), so the effective
  strategy is `Silence | Zip64`: no `SplitModel`, no `ProductionExt`, no
  `ShareMesh`, no `FullPathSources`, no `WithGcode`, no `SkipModel`, no
  `UseLoadedId`, no `WithSliceInfo`, no `WithStatistics`. Success does not
  update the project file name (`Silence`, `:20775-20780`); no completion
  notification is pushed by `export_core_3mf`.
- Before writing, `export_3mf` calls `publish(p->model, strategy)` (SVG path
  assignment for emboss shapes), takes `full_config_secure()`, stores the
  current plate list via `store_to_3mf_structure` with slice info off and
  `export_plate_idx = -1`, and passes current project embedded presets
  (`get_current_project_embedded_presets()`). Picture generation (four
  thumbnails per plate and first-layer bbox) happens in `export_3mf` but is
  slice 4; `Auxiliaries` are batch 10c.
- `store_bbs_3mf` (`src/libslic3r/Format/bbs_3mf.cpp`) writes with
  `m_split_model=false`, `m_production_ext=false`, `m_share_mesh=false`:
  - `_add_model_file_to_archive` (`:7168-7481`) writes one root
    `3D/3dmodel.model`; the header has only the core and BambuStudio
    namespaces (no `xmlns:p`, no `requiredextensions`); `_add_mesh_to_object_stream`
    emits one mesh `<object>` per volume with no `p:UUID`;
    `_add_object_components_to_stream` then emits one component wrapper
    `<object>` per model object with `<component objectid="..." transform="..."/>`
    (no `p:path`/`p:UUID`); `_add_build_to_model_stream` emits `<build>` and
    `<item>` without `p:UUID`. No `3D/_rels/3dmodel.model.rels` and no
    `3D/Objects/*.model` members are written (`write_object` returns early).
  - Resource IDs: for each model object, its volume mesh objects receive the
    next sequential IDs; its wrapper component object receives the ID after
    its last volume; the next object continues after the wrapper. No shared
    mesh reuse (`m_share_mesh=false`).
  - Other members and order match the unsliced project writer: content types,
    model, optional layer-height profile / CAD recipe / layer config ranges /
    brim ear points / custom layer G-code, project settings, project embedded
    presets, model settings, cut information, slice info header, filament
    sequence JSON, root relationships. `Metadata/model_settings.config` keeps
    the original object/part/plate records, with object IDs and part IDs
    remapped to the wrapper/mesh resource IDs.
  - `export_config` is true; settings are `full_config_secure()` (print-host
    connection fields removed). Project presets are serialized from the loaded
    project's embedded presets. No thumbnails/plate JSON (slice 4) and no
    Auxiliaries (batch 10c).
- The v2.5.5 window source differs from v2.5.0 only in the sliced-file
  plate filament/bbox handling (`a1b83078`, slice 3); `export_core_3mf` and the
  Generic `store_bbs_3mf` path are unchanged.

## Ares destination boundary

- Extend the existing unsliced writer with a mode parameter:
  `project/export/scene.rs::ProjectExportMode::{Project, Generic}` passed
  through `project/export.rs::write_package` as `split_model` (and through the
  XML model writer). Generic mode uses no mesh sharing, omits
  `3D/_rels/3dmodel.model.rels` and `3D/Objects/*`, and writes the unsplit
  root model with mesh objects followed by component wrappers and a
  production-free build. Other members stay those of the existing project
  writer; no second package writer is added.
- Generic mode serializes the GUI-frame transforms: at window load
  `ModelObject::rotate(0, Z)` runs `ModelVolume::rotate(0)` ->
  `set_rotation(get_rotation() + 0)` (`Model.cpp:1971-1978, 3098-3113`;
  `Geometry.cpp:405-496`), rebuilding every volume matrix from its extracted
  Euler angles and scale; Ares applies
  `plater::transformation::{rotation, with_rotation}` to the volume transforms
  before `center_around_origin` and `ensure_on_bed`. Volume transforms and the
  volume metadata matrix use `ProjectObject::window_volume_transform`, instance
  transforms use the stored `ProjectObject` matrices (no deferred window
  state; 3MF load does not rotate or centre, only `ensure_on_bed(is_project_file)`
  applies); `component_transform_3mf`'s special negative-zero rule is not used
  and components print through the normal `transform_3mf` (`max_digits10` 9). The Euler-angle extraction and
  quaternion rebuild use `scalar_math`'s correctly rounded `sin`/`cos`/`atan2`
  so wasm produces the same last-digit bits as the native glibc Eigen build. The `ensure_on_bed(true)` Z shift
  (`Model.cpp:1909-1934`) computes the row-Z dot product per volume with the
  instance Z translation added once and compares with the float
  `SINKING_Z_THRESHOLD`/`SINKING_MIN_Z_THRESHOLD` constants
  (`plater::selection`). Project mode keeps the existing CLI-aligned transform
  behavior.
- Saved 3MF loading seeds empty model-part source provenance with the archive
  filename and object/volume ordinals (`bbs_3mf.cpp:2362-2376`), so the
  unsplit model settings carry the same `source_file` records as the window.
  Generic plate metadata carries the `PartPlate::init` default
  `filament_map_mode="Auto For Flush"` and canonical `bed_type` enum names
  (present unparseable values fall back to `Cool Plate`); secure settings erase
  print-host keys and an empty plugin manifest like
  `full_config_secure`/`save_to_json`.
- Generic (`UseLoadedId` false) writes runtime `ModelInstance` identify IDs:
  Model + wipe tower IDs (2), then for each object in order three IDs
  (object, config, layer-height profile) followed by one ID per instance;
  volumes allocate later and do not shift them (`bbs_3mf.cpp:4385-4445,5354`).
  Project mode keeps the saved identify IDs used by the CLI route. The
  unsliced GUI `store_to_3mf_structure(with_slice_info=false)` starts plate
  slice facts/sequences empty, so Generic writes the same empty
  `filament_sequence.json` arrays as the existing project writer.
- `PlaterSession::export_generic_3mf` / `export_generic_3mf_with_profiles`
  compose the same project settings and presets as `save_project` /
  `save_project_with_profiles`, then write live `self.project()` in Generic
  mode.
- WASM exposes `exportGeneric3mf` and `exportGeneric3mfWithProfiles` returning
  the archive bytes; JS transport adds only the request kinds and session
  methods.
- Web `state/exports.ts::exportGeneric3mf` chooses the same preset route as
  Save Project (`projectBytes`), downloads `<stem>.3mf` (`model/3mf`), and
  surfaces an error through the existing export notice. FileMenu replaces the
  disabled Generic row with `Export Generic 3MF...`, enabled by
  `can_export_model` (plater and at least one scene object). Ctrl+G stays on
  G-code until slice 3.

## Included / deferred

Included: File > `Export Generic 3MF...`, all unsplit-model/member content
supported by the existing project writer (including layer heights, layer
ranges, brim ears, cut info, custom G-code, embedded presets), GUI-frame
transforms, native names, and no-sharing resource IDs.

Deferred: rendered plate thumbnails and first-layer plate JSON (slice 4);
`Auxiliaries` (batch 10c); native save dialogs/overwrite prompts and Windows
invalid-name behavior; DRC export and sliced-file export.

## Verification

Native oracle: `tools/chain-probe/export-3mf.{cpp,nix,patch}` (v2.5.5
`3c88cf761e`) loads the fixture through original `Model::read_from_archive`,
applies the archive branch's load sequence (`ensure_on_bed(is_project_file)`,
`sort_volumes`; no rotate or centring), cuts `seedExtruderNozzleStats` /
`setExtruderNozzleCount` and the plate placement loop from
`MultiNozzleSync.cpp` / `PartPlate.cpp` (`reload_all_objects`,
`PartPlate.cpp:7594-7638, 8641-8795`) via `export-stl-cut.py`, and calls
original `Slicer::store_bbs_3mf` with `SaveStrategy::Silence | Zip64` and
picture-free `StoreParams`; the recipe uses the shared `common.nix` Expat
2.10.0. Build both official and seeded variants
(`ORCA_EXPORT_3MF_SEEDED=0/1`). E2E compares every archive member name, order
and bytes between the browser download and both probe variants, including one
part, several parts, nonordinary volumes, split part, mirrored instance/volume,
rotated/scaled copies, unprintable copy, same-name objects, names with dots
and characters a file system refuses, volume rotations around two axes
(90/180/30 degrees), mirrored-and-turned and sheared volumes, objects 5 mm
above the bed with Auto Drop on/off, 2 mm sunk one-part and several-part
objects, two plates with an object beside all plates, painted supports/seam/
colour/fuzzy fixtures, layer ranges, height profiles, brim ears, layer G-code,
a cut project with connectors, embedded project presets, a project without
`source_file` metadata, affine-combined instance, modifier outside its part,
several instances and a negative volume. The `Metadata/model_settings.config` comparison sorts
`<object>` records by resource ID because upstream writes them in
`std::map<ModelObject const *>` pointer order. The v2.5.5 probe writes its
producer version `2.5.5` while Ares keeps `ORCA_SLICER_COMPATIBILITY_VERSION`
`2.5.0` (configuration compatibility); the comparison normalizes only the
`OrcaSlicer` model metadata and `slice_info.config` header version fields. CI
oracle wiring adds `export-3mf` and `export-3mf-seeded`.
