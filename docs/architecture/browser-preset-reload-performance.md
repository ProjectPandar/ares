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
use a prebuilt key map rather than repeated binary searches.

## Query caches

`profiles/catalog/query.rs` keeps per-catalog caches shared by compatibility
filtering, compatible-print selection, filament selection, installed
filaments, model lookup and listing: selectable positions, parsed profile
metadata, `Candidate` compatibility records, missing-parent diagnostics,
library exclusions and expression configs. Queries read the loaded records and
caches instead of re-walking and re-parsing inheritance chains per preset.

## Imports and the loaded bundle

`load_preset_bundle_from_handle` builds the project `LoadedCatalog` from the
UI handle's already parsed catalog, and on later imports appends only the new
user presets to the catalog and affected collections
(`PresetCollection::load_external_preset`), invalidating only the query cache.
The WASM `addImport` path parses the imported file once and reuses that parsed
bundle for the catalog handle and transport JSON. `CatalogJson` still supplies
the same transport string for routes that address catalogs by JSON.

## Browser scheduling

- `presets.ts::updateCompatible` captures the printer-selection epoch and
  checks the current selection before starting and between worker calls, so
  an import compatibility pass for the old printer stops as soon as a newer
  printer is chosen instead of running twice.
- `wizard.ts::finishWizard` reuses the printer list returned by
  `updateSystemPrinters` instead of querying `printers()` a second time.
- The setup wizard keeps its vendor catalog and hands it to `syncCatalog` when
  the installed vendor set matches, avoiding a second vendor parse/build after
  Confirm. `guideFilaments` uses the same raw vendor JSON as `syncCatalog`.

## Verification

Query outputs for every original vendor (printers, models, installed
filaments, guide filaments, filter, compatible print, select, normalize,
machine/process/filament preset values and model info) were snapshotted before
and after; the snapshot files are byte-identical. Core integration test
`browser_preset_bundle` covers incremental import output parity. Existing web
tests, including `filamentGroups.spec.ts:36`, remain unchanged.
