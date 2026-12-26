# `typed_legacy` IMEX Renames and Obsolete Key Set Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:9995-10003` (`PrintConfigDef::handle_legacy`): renames `is_ixex` -> `is_imex`, `ixex_carriage_width_x` -> `imex_nozzle_clearance_x`, `ixex_carriage_width_y` -> `imex_nozzle_clearance_y`, and any remaining `ixex_*` key matching a `print_config_def` option to `imex_*`.
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:10006-10035` (`PrintConfigDef::handle_legacy` `ignore` set): drops obsolete keys including `silent_mode`, `anisotropic_surfaces`, and the 12 retired belt-printer keys (`belt_slice_rotation_global`, `preslice_remap_x`, `preslice_remap_y`, `preslice_remap_z`, `preslice_remap_global`, `belt_support_z_offset_mode`, `first_layer_plane`, `first_layer_plane_offset`, `belt_preslice_global`, `gcode_back_transform`, `belt_support_floor_mode`, `first_layer_plane_thickness`).

## Rust Destination Boundary

- `crates/ares-core/src/options/typed_legacy/actions/rules.rs`: add explicit rename rules for `is_ixex`, `ixex_carriage_width_x`, `ixex_carriage_width_y`, and every valid `ixex_*` -> `imex_*` option so `model_settings.config`, `layer_config_ranges.xml`, and typed project deserialization migrate them identically to `handle_legacy`.
- `crates/ares-core/src/options/typed_legacy/obsolete.rs`: add `anisotropic_surfaces` and the 12 retired belt-printer keys to `OBSOLETE_INPUTS`.
- `crates/ares-core/src/options/legacy/token.rs`: reuse `is_obsolete_input` from `typed_legacy` and delete the stale duplicate `is_obsolete_legacy_key` list (which missed `silent_mode`, `anisotropic_surfaces`, and all 12 retired belt keys).

## Included and Deferred Behavior

- **Included**: `is_ixex` / `ixex_*` migration in `Metadata/model_settings.config` (object and part overrides) and unified obsolete-key dropping across `SliceOptions`, `ProjectSettings`, and `typed_legacy`.
- **Deferred**: retaining non-region options (including `is_imex` / `imex_*`) inside `Metadata/layer_config_ranges.xml` round-trip belongs to the separate `LayerConfigRange` `DynamicPrintConfig` slice.
