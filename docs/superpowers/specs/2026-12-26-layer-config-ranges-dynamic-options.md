# `LayerConfigRange` Non-Region `DynamicPrintConfig` Option Retention

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:3091-3102` (`_BBS_3MF_Importer::_extract_layer_config_ranges_from_archive`):
  - Parses each `<range>` into a full `DynamicPrintConfig` via `config.set_deserialize(opt_key, value, config_substitutions)` and stores it on `ModelObject::layer_config_ranges`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7994-8048` (`_BBS_3MF_Exporter::_add_layer_config_ranges_file_to_archive`):
  - Writes every key present in each range's `ModelConfig` in alphabetical `config.keys()` order using `config.opt_serialize(opt_key)`.

## Rust Destination Boundary

- `crates/ares-core/src/project/layer_config_ranges.rs`:
  - Retain non-region `DynamicPrintConfig` entries returned by `deserialize_region_model_field` on `LayerConfigRange` (alongside `layer_height` and `region_overrides`).
  - Merge retained entries into `LayerConfigRange::options()` in alphabetical key order so `write()` emits every valid range option during `--export-3mf` round-trip.

## Included and Deferred Behavior

- **Included**:
  - Retaining and round-tripping valid non-region `DynamicPrintConfig` options (including legacy-migrated and forward-compatibility-substituted keys/values) stored in `Metadata/layer_config_ranges.xml`.
- **Deferred**:
  - Invalid option / XML parse failure CLI error routing for `model_settings.config` and `layer_config_ranges.xml` (handled in the next slice).
- **Compatibility Shells**:
  - `LayerConfigRange` keeps `layer_height` + `region_overrides` typed fields for slicing consumers while storing remaining valid `DynamicPrintConfig` entries in an ordered map until `DynamicPrintConfig` replaces the split representation.
