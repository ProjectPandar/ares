# Present-Key Gating for Filament Retract Overrides

## Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

In all three upstream paths that apply `print_config_def.extruder_retract_keys()` (`OrcaSlicer/src/libslic3r/PrintConfig.cpp:9029-9048`):

1. `print_config_diffs` (`OrcaSlicer/src/libslic3r/PrintApply.cpp:295-336`):
   ```cpp
   const ConfigOption *opt_new_filament =
       std::binary_search(extruder_retract_keys.begin(), extruder_retract_keys.end(), opt_key)
           ? new_full_config.option(filament_prefix + opt_key)
           : nullptr;
   if (opt_new_filament != nullptr) {
       ...
       compute_filament_override_value(opt_key, opt_old, opt_new, opt_new_filament,
                                       new_full_config, print_diff, filament_overrides,
                                       filament_map_indices);
   } else if (*opt_new != *opt_old) {
       print_diff.emplace_back(opt_key);
   }
   ```
2. `Print::update_filament_maps_to_config` (`OrcaSlicer/src/libslic3r/Print.cpp:4733-4745`):
   checks `const ConfigOption *opt_new_filament = m_full_print_config.option(filament_prefix + opt_key); if (opt_new_filament)` before calling `compute_filament_override_value`.
3. `Print::update_filament_config_values_for_multiple_extruders` (`OrcaSlicer/src/libslic3r/Print.cpp:4860-4872`):
   performs the identical `if (opt_new_filament)` guard before calling `compute_filament_override_value`.

When a `filament_<opt_key>` option is absent from `DynamicPrintConfig` (`option(...) == nullptr`), `compute_filament_override_value` and `ConfigOptionVector::apply_override` (`OrcaSlicer/src/libslic3r/Config.hpp:767-815`) do **not** run for `opt_key`. Instead, the machine-side option `opt_new` is copied directly into `m_config` without resizing or remapping nil slots through `filament_map`. In particular, on a single-extruder multi-material project (`filament_map = [1, 1]`) where the machine vector carries per-slot values such as `retract_after_wipe = ["20%", "30%"]` and `filament_retract_after_wipe` is absent from `Metadata/project_settings.config`, slot 1 retains `30%`; when `filament_retract_after_wipe` is explicitly present (even as `["nil"]` or `["nil", "nil"]`), `apply_override` runs and maps nil entries through `filament_map`, collapsing slot 1 to slot 0 (`20%`).

Under `spiral_mode = 1`, `DynamicPrintConfig::normalize_fdm_1` (`OrcaSlicer/src/libslic3r/PrintConfig.cpp:10454-10462`) creates `filament_retract_when_changing_layer` via `opt(..., true)` and fills both `retract_when_changing_layer` and `filament_retract_when_changing_layer` with `false`.

## Ares boundary

- Destination:
  - `crates/ares-core/src/options/project_config_views.rs` (`resolve_project_config_views`, `resolve_project_config_views_with_slots`)
  - `crates/ares-core/src/options/project_config_views/retract.rs` (`apply`, `apply_with_slots`, `apply_mapped`)
  - Callers already holding `&ProjectSettingsRaw`: `crates/ares-core/src/project/effective_config/phases.rs`, `crates/ares-core/src/options/project_variants.rs`, `crates/ares-core/src/options/project_variants/filament_dynamic.rs`, and `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/recommend{,.rs,/manual_nozzle.rs}`.
- Prior behavior: `project_config_views::retract::apply_mapped` ran `apply_nullable` unconditionally across every `extruder_retract_keys` entry using the typed `ProjectSettings` default (`vec![Nullable::Nil]`), even when `"filament_" + opt_key` was absent from `ProjectSettingsRaw`. That silently collapsed multi-slot machine vectors (e.g. `retract_after_wipe = ["20%", "30%"]`) through `filament_map = [1, 1]` to `["20%", "20%"]`.
- Included behavior: Pass `&ProjectSettingsRaw` into `resolve_project_config_views` / `resolve_project_config_views_with_slots` and gate each `extruder_retract_keys` override in `retract.rs` on `raw.contains_key("filament_<key>")` (plus `full.process.print.spiral_mode.0` for `filament_retract_when_changing_layer`, matching `PrintConfig.cpp:10460`).
- Deferred / unchanged behavior: `apply_nullable` nil-mapping semantics when the key is present, `enable_long_retraction_when_cut` gating, `effective_retraction` for firmware G10/G11, and `filament_map` derivation remain unchanged.
