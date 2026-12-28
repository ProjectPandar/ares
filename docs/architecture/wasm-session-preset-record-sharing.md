# Web session preset record sharing

Status: Accepted slice specification.

## Decision and upstream boundary

The original `PresetBundle` keeps one loaded `PresetCollection` per profile
kind (process, printer, filament) and each `load_config_model` selection holds
only the edited/selected preset state, not a copy of every vendor preset
(`PresetBundle.cpp:5535-5547`, `PresetCollection::load_presets`,
`Preset.cpp:1930-1944`). Ares `PresetCollectionState` instead stored
`records: Vec<PresetRecord>` (every resolved preset of the whole catalog), and
`Collection::select` cloned that vector for every selected state. A normal
session copied three collections plus one copy per selected filament
(about 1.2 GiB of extra wasm linear memory); a 64-filament belt project copied
the full filament collection 64 times during `load_external_filaments`, adding
about 3.5 GiB above the empty worker and hitting the 4 GiB wasm cap before the
slice started.

## Ares destination

- `PresetCollectionState.records` and `Collection.records` become
  `Arc<Vec<PresetRecord>>`; `Collection::load` wraps once, `Collection::clone`
  shares it, and `select`/`finish` copy-on-write only when a project-local
  record is inserted or a record's `config`/`dirty`/`visible` flag changes
  (checked before `Arc::make_mut`, so unchanged selections share the catalog's
  records).
- `load_external_filaments` selects each slot with
  `Collection::select_without_records`, then assigns one shared records `Arc`
  to every state after the loop (all states read the same collection view; the
  final state is retained in `PresetSelection`). This replaces 64 whole
  collection copies with one.
- The serialized `PresetCollectionState.records` JSON shape is unchanged
  through a `serialize_with` slice adapter.

## Included and deferred

Included: project open, profile slice/save and external filament selection
memory for the 64-slot belt projects and normal projects; no API or JSON shape
change. Deferred: the `Catalog` vendor JSON itself and `Catalog::clone`
handling (already shared through the static `LoadedCatalog`); live UI memory
profiling beyond the browser harness limits.
