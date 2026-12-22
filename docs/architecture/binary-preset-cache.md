# Binary vendor preset cache (`.opc`)

Port read-side support for OrcaSlicer's cached vendor preset archives so
installed profile trees and cache-only `--datadir/system` directories resolve
the same stock presets as JSON vendor trees. GUI cache management, cache
writing, publishing, and cache-specific log wording stay out of scope.

## Upstream contract

- `src/libslic3r/PresetCacheFormat.hpp:42-209`, `PresetCacheFormat.cpp:38-666`:
  the archive has a 20-byte little-endian header (`ORCZ` magic, format version,
  body size, CRC32 over the body). The body starts with cache version 2, vendor
  name and version stamps, then a `CacheDictionary` of option names, type
  tags, and enum names, followed by `VendorMap` metadata and cached process,
  filament, and machine entries (`CachedPreset`: name, sub-path, typed config,
  inherits, includes, description, instantiation, setting ID, filament ID,
  renamed-from list); a cache-level parse-error count follows the three
  collections.
- `PresetCacheFormat.cpp:75-280`: values are typed by the dictionary; enum
  indices address the dictionary's enum-name table, while index 0 stores a raw
  integer. Nullable numeric/boolean vectors encode `nil` as NaN, `INT_MAX`,
  or `255`, matching `Config.hpp:899,1083,1424,1976`.
- `PresetBundle.cpp:427-431,669-758,3313-3474,8157-8185`: a vendor is present
  when `<id>.json` or `<id>.opc` exists, the filament library loads first, and
  a corrupt or incompatible cache falls back to the JSON tree when present.
- `Preset.hpp:133-238`, `Preset.cpp:1827-2160`: cached metadata and typed
  values become the same preset documents consumed by inheritance resolution.

## Ares destination

- `crates/ares-core/src/profiles/catalog/document/cache.rs` and its
  `entries`/`values` submodules: platform-neutral decoder for the header,
  CRC, stamps, dictionary, vendor profile models, and preset entries;
  reconstructs `ProfileDocument` fields and vendor model entries.
- `crates/ares-core/src/profiles/catalog/{catalog.rs,document.rs,source_records.rs}`
  and `source_records/cache.rs`: expose cache vendor loading to catalogs and
  loaded preset sources.
- `crates/ares-cli/src/project_presets.rs`, `preset_sources.rs`, and their
  `vendor.rs` submodules: discover `.json` or `.opc` vendor roots, keep the
  `OrcaFilamentLibrary` ordering, and fall back to JSON when a cache is invalid.
- Native-backed parity test: `cli_binary_preset_cache.rs` stages cache-only
  `data/system/{BBL,OrcaFilamentLibrary}.opc` and a local bundle preset
  inheriting a stock BBL process preset, plus the corrupt-cache JSON fallback
  case, and compares Native and Ares output.

Deferred: `.opc` writing/refresh, GUI cache controls, publish-settings cloud
bookkeeping, and `.ini` config bundles.
