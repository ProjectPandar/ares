# Loading the preset bundle (`loadPresetBundle`)

Date: 2027-01-02. Branch `w25/todo852-preset-load-0102` from
`origin/w8/batch10f-assemble-0101` (`eefeceb5ff`).

## Method

Vendor envelopes are the 74 `web/packages/ares-profiles/dist/vendors/*.json`
modules. Three states: **default** (`OrcaFilamentLibrary`, 1.43 MB JSON),
**Bambu** (`OrcaFilamentLibrary` + `BBL`, 4.92 MB) and **all vendors**
(`OrcaFilamentLibrary` + 72 others, 22.14 MB). Native timings are release
`cargo build -p ares-wasm` example medians of 3 runs on CPUs 32-35: the
`addVendor` loop (worker transfer of each envelope + JSON parse + index
building) and `loadPresetBundle` (whole-catalog parse + collections). Browser
timings are production web builds measured with Playwright (`?probes=0`, CPUs
32-35): `vendor-json-load` (module fetch), `catalog-add-vendor` (worker
transfer + parse + index), `load-preset-bundle` (worker request to reply) and
wizard confirm. Baseline browser: default and Bambu; all-vendor wizard path
not measured in browser.

## Baseline

Native, ms median of 3 (`addVendor` = transfer bytes to parsed catalog;
`loadPresetBundle` = full catalog parse + collections; parse = catalog parse):

| state | JSON bytes | addVendor | loadPresetBundle | parse | collections |
|---|---:|---:|---:|---:|---:|
| default | 1.43 MB | 43 | 1083 | 41 | 1042 |
| Bambu | 4.92 MB | 142 | 4136 | 115 | 4021 |
| all vendors | 22.14 MB | 680 | 13095 | 447 | 12648 |

Instrumented stage probe of `loadPresetBundle` (relative share; timer overhead
inflates absolute values): collection loading is 80-90% of the call. Inside
`Collection::load`, for Bambu: inherited-chain resolution
(`extend_default_config_length` 40-50%, `replace_nil_from_defaults` 5-8%,
`handle_legacy` 4%, `resolved_document`/includes 7-9%, `normalize_filament`
3-5%); index building/parse is 3-5%; the worker reply is <1%. With all
vendors the same shares hold: variant extension is the largest single item,
then per-preset field copies and legacy/normalization.

Browser baseline, ms: default `vendorLoad` 133, `addVendor` 215,
`catalogBuild` 429, `loadPresetBundle` 4 (collections were already loaded by
the startup installed-filaments call); Bambu `addVendor` 239, `loadPresetBundle`
**5423**, wizard confirm 9512.

## Repairs

1. **Parsed catalog reuse:** `PresetCatalogHandle` and `LoadedCatalog` hold
   `Arc<Catalog>`; `PresetCatalogHandle::load_preset_bundle_from_catalog` fills
   the loaded bundle from the handle's parsed catalog instead of reparsing the
   JSON text in the wasm path (cached repeat stays ~1 ms).
2. **Inheritance chain cache:** `CatalogCache` stores per-position pre-normalize
   `ChainState` and `include_diff` only for parent positions; `load_config`
   starts from the nearest cached ancestor, moves document fields/entries
   instead of cloning, and uses the static defaults map for membership.
   `Catalog::catalog_changed` clears the cache; `CatalogCache::clone` returns an
   empty cache so copies never share computed answers. `selectable_order` stays
   lazy.
3. **Variant extension direct:** `extend_default_config_length` computes
   target sizes and resizes the variant keys directly using a static
   key→group map, without deserializing `SliceOptions`; `replace_nil_from_defaults`
   checks the raw `nil` arrays directly; `normalize_filament` skips matching
   lengths before option lookups; `normalize_authored_preset_vector` skips
   non-text/non-list values before option lookups.
4. **Redundant wire normalization removed in system `load_config`:** layer
   values already passed `normalize_authored_preset_vectors` and defaults are
   parsed; the complete collection answers are byte-identical (below).
5. **Legacy handling:** value-aware skip when no entry changes and in-place
   remove/insert only for changed entries instead of rebuilding the whole map.
6. **Project-preset catalogs:** `Catalog::with_added_imports` reuses the parsed
   installed catalog when a catalog text has the same vendor section and appends
   only its additional imports (opening a project's own presets no longer
   reparses the installed catalog).

## After

Native, ms median of 3:

| state | addVendor | loadPresetBundle | speed-up |
|---|---:|---:|---:|
| default | 68 | 193 | 5.6x |
| Bambu | 201 | 713 | 5.8x |
| all vendors | 997 | 3069 | 4.3x |

Browser after, ms: default `vendorLoad` 100, `addVendor` 186, `catalogBuild`
373, `loadPresetBundle` 4; Bambu `vendorLoad` 2, `addVendor` 361,
`catalogBuild` 390, **`loadPresetBundle` 976** (from 5423), wizard confirm 6635
(from 9512).

Proof: complete loaded collections (`process`, `filament`, `machine` records)
serialized byte-identically before and after for all three states:
default 7,437,336 bytes / hash `4b50dd65faecb8c0`; Bambu 25,258,160 bytes /
`1091f2f416ad4dd9`; all vendors 106,198,707 bytes / `c7376a7fb8aabf2e`.
`addVendor` was remeasured with old and new binaries alternating: Bambu old median 249 ms vs new 235 ms; all vendors old 1120 ms vs new 1130 ms (within ~1% noise); the source of `addVendor` is unchanged and `Arc::make_mut` copies nothing because each handle owns its catalog. No cache is persisted across starts (no IndexedDB/localStorage preset cache);
all repairs are in-memory loading work.
