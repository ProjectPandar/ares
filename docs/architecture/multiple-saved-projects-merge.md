# Multiple saved projects in one CLI export

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1720-1768,1981`: every positional input is loaded into its own `Model` and appended to `m_models`; the first 3MF uses `LoadModel|LoadConfig|AddDefaultInstances|LoadAuxiliary`, later files use `LoadModel|AddDefaultInstances` (no project config, but model documents still parsed). A later BBL-family 3MF is rejected with `FileListInvalidOrder`.
- `bbs_3mf.cpp:2087` (and `:1691`): `Metadata/model_settings.config` is parsed for every 3MF regardless of `LoadConfig`, so each saved project's object/part names, options, matrices, source fields, modifier volumes and painted facets load.
- `OrcaSlicer.cpp:4043-4055`: the models merge with `Model::add_object`, assigning fresh model/object identifiers while preserving each loaded volume's data. `bbs_3mf.cpp:2415-2423`: the last 3MF input overwrites `_plate_data_src` (plate records and metadata), while the merged model keeps every object instance.

## Rust Destination Boundary
- `geometry/many.rs` no longer defers a later 3MF with `Metadata/model_settings.config`; it wraps each saved project as `CliModel::Saved` and carries its objects and its own `model_settings.objects` records.
- `domain/multipart/cli_saved.rs::merge_saved_project` appends every saved project's objects and remaps each project's object/part setting ids to the merged object/volume ids before appending them to the first project's settings. `CliModel::plain_plates` exposes the trailing saved plate records to `last_plain_plates`, so the last saved 3MF supplies plate metadata while instances keep their loaded identify ids.
- All merged objects continue through the existing saved-model writer (`export/saved/objects.rs`), preserving object options (e.g. `brim_flow_ratio`), part options (e.g. `sparse_infill_density`), names (including modifier parts), source provenance and painted facets; no second writer or metadata path is added.

## Included and Deferred Behavior
- **Included:** a BBL saved project followed by a non-BBL saved project carrying its own object name/options, part name/options, modifier part and `paint_color` facets; output matches Native object records, part records, plate metadata, identify ids, split meshes and painted attributes.
- **Deferred:** a later BBL-family saved project keeps Native's `FileListInvalidOrder` refusal; multiple saved projects with multi-plate trailing archives follow the existing last-3MF plate handling.

## Verification
Parity test exports `saved-nonordinary-volumes/modifier.3mf` together with `saved-extra-members/second_options.3mf` and compares the complete archive against Native in both lanes.
