# WASM `PresetCatalog::fromJson` UTF-8 BOM Normalization

## Upstream Boundary

- Upstream source: `OrcaSlicer/src/libslic3r/PresetBundle.cpp` (BOM-tolerant JSON preset loading) mirrored in `crates/ares-core/src/profiles/catalog/store.rs:82-84` (`PresetStore::from_json` strips leading UTF-8 BOM `\u{feff}`).
- Destination boundary: `crates/ares-wasm/src/profiles/catalog/methods.rs` (`CatalogJson::from_raw` / `CatalogJson::ensure_structured`).

## Root Cause

`PresetCatalog::from_json_str` validates input through `ares_core::PresetCatalogHandle::from_json`, which strips a leading UTF-8 BOM (`\u{feff}`), and then stores the original unstripped string in `CatalogJson::from_raw`. On the first subsequent `addVendor` or `addImport`, `CatalogJson::ensure_structured` re-parses `self.buf` with `serde_json::from_str::<RawCatalogEnvelope>(&self.buf).expect("validated catalog JSON")`, which panics (`expected value at line 1 column 1`) because `serde_json` does not ignore a UTF-8 BOM.

## Included Behavior

- Strip a leading UTF-8 BOM (`\u{feff}`) in `CatalogJson::from_raw` so `PresetCatalog::fromJson` accepts the exact same BOM-prefixed JSON as `ares_core::PresetCatalogHandle::from_json` and `add_vendor_json`, and subsequent `addVendor` / `addImport` / `loadPresetBundle` calls succeed without panicking.

## Deferred / Out of Scope

- Multiple repeated BOM prefixes or non-UTF-8 BOMs (UTF-16 LE/BE) remain rejected by `PresetCatalogHandle::from_json`.
