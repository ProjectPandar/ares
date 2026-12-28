# Browser preset catalog loading and queries

The WASM preset catalog now mirrors `PresetBundle`'s loaded state instead of
rebuilding it on every import or query.

## Preset resolution

`project_selection/collection/resolve.rs` builds collection defaults once per
kind, converts every preset file once (include documents, `handle_legacy`,
machine thumbnail composites), and resolves each child as a copy of its
resolved parent plus its own converted keys, matching
`PresetBundle.cpp:7789-7840` (`install.config_maps`, `base_bundle->m_config_maps`).
Preset normalization (`extend_default_config_length`, `Preset::normalize`) and
wire-vector shape rules run on that completed preset. Option registry lookups
use the option definition tables instead of rebuilding lookup structures.

## Query caches

`profiles/catalog/query.rs` keeps per-catalog caches shared by compatibility
filtering, compatible-print selection, filament selection, installed
filaments, model lookup and listing: selectable positions, parsed profile
metadata, `Candidate` compatibility records, missing-parent diagnostics and
library exclusions. Queries read the loaded records and caches instead of
re-walking and re-parsing inheritance chains per preset. Expression configs
stay per-call because they are only evaluated for the active printer and
process.

## Imports and the loaded bundle

`load_preset_bundle_from_handle` builds the project `LoadedCatalog` from the
UI handle's already parsed catalog, and on later imports appends only the new
user presets to the catalog and affected collections
(`PresetCollection::load_external_preset`), invalidating only the query cache.
Imported records sort after the built-in default record at index 0, matching
`Collection::load`. When an import leaves a user preset waiting for a parent
(or resolves one that was waiting), that kind falls back to a full collection
load so older children join in the full-load order. The WASM `addImport` path
parses the imported file once and reuses that parsed bundle for the catalog
handle and transport JSON. `CatalogJson` still supplies the same transport
string for routes that address catalogs by JSON.

## Browser scheduling

- `presets.ts::updateCompatible` captures the printer-selection epoch and
  checks the current selection before starting and between worker calls, so
  an import compatibility pass for the old printer stops as soon as a newer
  printer is chosen instead of running twice.
- `wizard.ts::finishWizard` reuses the printer list returned by
  `updateSystemPrinters` instead of querying `printers()` a second time.
- The setup wizard keeps its vendor catalog and hands it to `syncCatalog` when
  the installed vendor set matches, avoiding a second vendor parse/build after
  Confirm. `guideFilaments` uses the same raw vendor JSON as `syncCatalog`. The
  kept catalog is freed when the wizard closes or cancels, or when the vendor
  set does not match the post-wizard sync.

## Verification

Query outputs for every original vendor (printers, models, installed
filaments, guide filaments, filter, compatible print, select, normalize,
machine/process/filament preset values and model info) were snapshotted before
and after; the snapshot files are byte-identical. Core tests
`browser_preset_bundle` and `browser_import_tests` cover incremental import
output parity against a distinct fresh transport, including complete
process/filament/printer collections, order, visibility, configs, renamed
lookups, imports around the default record, child-before-parent, sequential
files and an `.orca_printer` archive. Existing web tests, including
`filamentGroups.spec.ts:36`, remain unchanged.
