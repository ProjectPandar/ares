# Published 3MF loading: metadata, key rules and PresetBundle overlay

Source: OrcaSlicer 2.5.5 pin `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.
This slice covers the typed published-metadata reader and the
`PublishSettings.cpp` rules.

## Command-line boundary

`OrcaSlicer.cpp` has no published-project branch. The command line ignores the
five metadata fields and keeps their exact bytes on `--export-3mf`; the window
strips them only after loading (`Plater.cpp:9519-9530`). The parity fixture
`tests/parity/published-load/published-cube.3mf` is compared through
`--export-settings` and `--slice 0` in
`crates/ares-cli/tests/orca_parity/published_cli.rs`; `--export-settings`
matches, and `--slice 0` exits 205 with the same
`Relative extruder addressing...` validation result in both lanes. Overlay
must never run on the command line.

## S1: typed metadata reader

`bbs_3mf.cpp:725-728, 1287-1290, 9668-9735` reads the five project metadata
items only when the last `orca_published` value is exactly `"1"`:

- `orca_published`
- `orca_published_keys` (JSON array)
- `orca_published_material_keys` (JSON array of material entries)
- `orca_published_extruder_layout` (JSON object with extruder ids, variants and
  the optional id key)
- `orca_published_config` (INI text parsed into options)

`crates/ares-core/src/project/load/published.rs` owns
`PublishedConfig`, `PublishedMaterialEntry`, `PublishedExtruderLayout`,
`parse_published_metadata` and `parse_published_metadata_pairs`. Each field is
parsed in isolation: a malformed individual item leaves the other four
available, matching the per-field error handling in `bbs_3mf.cpp` and the
`Plater.cpp` published block. Missing keys default to `-1` for entry slots and
empty collections. The layout keeps `extruder_ids` and `variants` for both the printer and
process layouts from the JSON payload. The INI payload uses the shared `boost::property_tree::read_ini` syntax
reader in `project/load/embedded_presets.rs` and loads through
`ProjectSettingsRaw` plus `settings::normalize_embedded` like the project
settings: duplicate keys and malformed sections invalidate the text, section
bodies are not root entries, the first unreadable value keeps earlier values
and inserts that option's default before stopping, unknown choice values
substitute the option default, and legacy option names go through
`handle_legacy` before lookup. Substitutions are reported in
`ThreeMfImportInfo::config_substitutions`. The reader is exposed as
`ThreeMfImport::published`, populated in
`crates/ares-core/src/project/load/archive.rs`.

## S2: `PublishSettings.cpp:22-628` rules

`crates/ares-core/src/profiles/published/` ports the helpers as one module
below `profiles/`; key lists and variants have a single Rust source and are
never duplicated in TypeScript.

| Source (`src/libslic3r/PublishSettings.cpp`) | Ares module |
| --- | --- |
| Structural denylist `:267-289` | `keys.rs::publish_structural_keys`, `is_structural_key` |
| Mixed-filament keys `:291-306` | `keys.rs::publish_mixed_keys`, `is_mixed_key` |
| Printer retraction/Z-hop allowlist `:308-345` | `keys.rs::publishable_printer_retraction_options`, `publishable_printer_z_hop_options`, `publishable_printer_keys` |
| `key#N` split and base names | `keys.rs::publish_base_key`, `publish_key_index` |
| Filament type normalization and base material name | `keys.rs::normalize_filament_type`, `publish_material_base_name` |
| `make_publish_universal` | `keys.rs::make_publish_universal_raw` |
| Dirty-settings key precheck | `keys.rs::collect_dirty_settings_keys` |
| Filament variant columns and resolved column | `variant.rs::publish_filament_columns_from_index`, `PublishResolvedColumn`, `mod.rs::publish_resolved_column` |
| Variant matching and material entry normalization `:371-595` | `variant.rs::match_variant_raw`, `normalize_material_entries_raw`, `mod.rs::publish_match_variant`, `publish_normalize_material_entries` |
| Payload filter and masking `:22-628` | `filter.rs::filter_published_config_raw`, public `filter_published_config` JSON wrapper |
| Published extruder layout slot resolution | `layout.rs::resolve_slot_raw`, `resolve_slot_with_raw`, `mod.rs::resolve_published_extruder_slot`, `resolve_published_extruder_slot_with` |

`filter_published_config_raw` keeps only published keys for the current target,
masks per-slot values, applies the column mapping for material vectors and
fills option defaults through the existing project-refresh definition table;
the public `filter_published_config` wrapper converts the validated
`ConfigOverrides` to JSON. `PublishedConfig::config` keeps the decoded
`ProjectSettingsRaw` map, so an empty list or `nil` override is not lost to a
fallback constructor, and the published open path threads the installed
filament names (`PlaterSession::from_import_with_presets`) into the overlay
visibility rule.
Layout resolution maps a published extruder identity or variant to a receiver
slot before the overlay consumes the filtered config. Variant columns and
extruder-layout mapping use the crate's `canonical_variant` and
`get_index_for_extruder` helpers, including the `NozzleVolumeType` numeric
mapping (`2` Hybrid as Standard, `3` TPU High Flow, `5` E3D High Flow, `6`
Extra High Flow) and the hybrid printer rule that selects the filament's own
volume type.

## Comparison recipe

`tools/chain-probe/published-load.cpp` includes the published block cut by
statement markers from `Plater.cpp` and calls `PresetBundle` directly; the
pieces are cut by function/statement name, not line number.
`tools/chain-probe/published-load.nix` builds the `published-load-actions`
probe, writes `share/published-load/source-pin`, and removes the source store
path from the output references. Tests use
`native_environment::binary("ARES_ORCA_PUBLISHED_LOAD_BIN")`; test names are
`crates/ares-cli/tests/orca_parity/published_load.rs`. The probe handles parse,
key/filter/variant/layout and overlay requests; overlay `load_presets` receives
an `AppConfig` with the installed printer variant and installed filament names
instead of forcing visibility loops.
