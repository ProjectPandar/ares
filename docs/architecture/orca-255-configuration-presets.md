# OrcaSlicer v2.5.5 configuration and preset port

This slice moves the shared option definitions and preset loading/selection rules from OrcaSlicer
v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) to v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). The upstream source is the only authority; Ares keeps
no dual-target path.

## Option definitions (PrintConfig.cpp, PrintConfig.hpp, MaterialType.cpp)

- `filament_dev_value_count` is a project-only `coStrings` option (`PrintConfig.cpp:3674-3678`,
  v2.5.5) with no command-line spelling. It records the per-key value boundaries of the
  variable-length `filament_dev_options` project vectors.
- `extruder_printable_height` has maximum 214700 (`PrintConfig.cpp:1185`, v2.5.5).
- `filament_retraction_distances_when_cut` and `retraction_distances_when_cut` have range 0..100
  (`PrintConfig.cpp:6201-6202`, v2.5.5).
- `imex_tool_layout` is labelled Tool 1 Position and names T1 (`PrintConfig.cpp:7100-7101`,
  v2.5.5); `belt_printer_infinite_y` describes the finite belt-edge check
  (`PrintConfig.cpp:7748-7750`, v2.5.5).
- `small_support_perimeter_speed` and `small_support_perimeter_threshold` are
  `PrintObjectConfig` options (`PrintConfig.hpp:1354-1355`, v2.5.5), not `PrintRegionConfig`
  options, and are listed in `print_options_with_variant`
  (`PrintConfig.cpp:10147-10148`, v2.5.5). `Layer::is_perimeter_compatible` therefore no longer
  compares the speed (`Layer.cpp:172`, v2.5.5).
- `ensure_filament_variant_columns` names one `filament_extruder_variant` column per filament
  when `filament_self_index` is exactly `1..N` (`PrintConfig.cpp:11467-11480`, v2.5.5), before
  `normalize_filament_values_to_variants` runs in the CLI merge path.
- `effective_physical_extruder_map` keeps an authored map only when its length matches the nozzle
  count and otherwise returns the identity map (`PrintConfig.cpp:157-169`, v2.5.5).
- `has_multi_nozzle_extruder` treats the nullable `INT_MAX` nil sentinel as one nozzle
  (`PrintConfig.cpp:854-861`, v2.5.5). The slice-info vector writer and the per-layer Bambu
  print marker use it.
- `get_shared_poly` takes the bed: areas with fewer than three points are skipped, no limited area
  returns the counter-clockwise bed, and disjoint areas return empty instead of indexing an empty
  intersection (`PrintConfig.cpp:13861-13879`, v2.5.5). Placement falls back to the whole bed
  (`PrintConfig.cpp:13886-13900`, v2.5.5), and the prime-tower clearance failure reports that the
  extruder printable areas share no common area (`Print.cpp:1741-1746`, v2.5.5).
- `get_real_skirt_dist` resolves percentage line widths against the largest nozzle diameter
  (`PrintConfig.cpp:14463-14479`, v2.5.5).
- MaterialType adds `TPS` (nozzle range 230..290, adhesion 0.5, thermal length 1000,
  max temperature 290; `MaterialType.cpp:95`, v2.5.5).

The generated option metadata, CLI spellings and compressed definition export are regenerated from
the pinned v2.5.5 source by `scripts/gen-configdef.mjs`; the handwritten definition table gains the
new project string key.

## Preset loading and selection

Preset inheritance, project embedded compatibility lists, dev-option boundaries, user-preset
adoption, invalid-file preservation, linked-folder backup, nozzle-variant selection and
unsaved-change transfer follow `Preset.cpp`, `PresetBundle.cpp` and `ParameterUtils.cpp` at v2.5.5.
Those rules are recorded here as they land; the option and helper layer above is independent of
them and is shared by the CLI, WASM and plater callers.
