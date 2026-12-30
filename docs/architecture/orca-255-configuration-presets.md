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
  (`PrintConfig.cpp:854-868`, v2.5.5). The slice-info vector writer uses it.
- `get_shared_poly` takes the bed: areas with fewer than three points are skipped, no limited area
  returns the counter-clockwise bed, and disjoint areas return empty instead of indexing an empty
  intersection (`PrintConfig.cpp:13861-13879`, v2.5.5). Placement falls back to the whole bed
  (`PrintConfig.cpp:13888-13909`, v2.5.5), and the prime-tower clearance failure reports that the
  extruder printable areas share no common area (`Print.cpp:1741-1746`, v2.5.5).
- `get_real_skirt_dist` resolves percentage line widths against the largest nozzle diameter
  (`PrintConfig.cpp:14452-14485`, v2.5.5).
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

## Preset loading and selection (v2.5.5)

- **Sibling user preset inheritance (`c8573bb5`)**: `LoadedPresetSources::add_user_directory` /
  `add_user_collection` sorts directory entries by name and resolves in passes. A preset whose
  `inherits` names a preset loaded earlier in the same pass is deferred, the pass is published,
  and the deferred preset is retried; a chain of any depth resolves, while a preset whose parent
  genuinely does not exist is skipped. `source_records/directory.rs` holds the host-facing loader.
- **Invalid user files (`9219196c`)**: Ares' loader never deletes a user preset file on a parse
  failure; unreadable or invalid files are skipped while valid neighbours load. The upstream
  `remove_preset_files` deletion has no counterpart.
- **Linked preset-folder backup (`2cbbc6ed`)**: the desktop startup user-folder backup has no Ares
  counterpart (CLI/WASM load presets directly); no linked-folder copy routine is ported.
- **Compatible lists on project preset load (`529d3b7f`, `d4d6d751`)**: a project stores no
  filament `compatible_printers`/`compatible_prints`, so applying a project filament keeps the
  existing preset's lists, and a new `Name(file.3mf)` filament copies the lists of the preset the
  project names. A process keeps its local list when the project stores no
  `print_compatible_printers`; a stored list is applied. If the kept list excludes the selected
  project printer, the edited process's list is cleared after the printer loads.
- **Device option value boundaries (`f397dfb7`)**: `filament_dev_value_count` is written whenever
  the configs of two or more filaments are joined (`full_fff_config` and
  `set_filament_dev_options`) with `key:count1,count2,...` entries; empty device vectors contribute
  their default instead of shifting the next filament. A single filament is applied as it is and
  writes no count (`PresetBundle.cpp:5921-5953`). Loading splits joined vectors by saved counts,
  then installed local preset lengths, then an even split, then one value per filament; the count
  key is erased from the loaded config and excluded from the G-code config block. The CLI and
  plater refresh paths preserve project keys already present.
- **Adding a filament (`f83adfea`)**: a new physical slot copies the last physical filament's
  preset and per-filament values, skipping trailing mixed slots (`NewSlot::source`).
- **Nozzle variant pick (`2c8b6cd2`)**: `PresetCatalogHandle::printer_preset_variant` returns a
  user printer's changed nozzle diameter as its variant; `printer_preset_of_variant` prefers the
  selected preset's kind (user vs system), the matching-name preset, the preset based on the
  selected base, then the first by name, falling back to `similar_printer_preset`. WASM and the
  web printer panel/nozzle picker expose the same methods.
- **Per-nozzle process columns (`4adf1e9f`)**: `add_process_columns_for_new_tools` expands a
  multi-column process to the printer's tool variants using tool 1's matching variant column (or
  the first column) and appends the source value to every `print_options_with_variant` option
  whose length matches the old columns. The Tab/UnsavedChangesDialog window changes are recorded in
  the TODO 676 audit's v2.5.5 section.
- **Other-layer print sequence (`6b0d8048`)**: a non-positive count, non-divisible values, or a
  group narrower than `begin`, `end`, and one extruder yields no custom sequence in
  `print_sequence::rows`, plate metadata, and slot-reference remapping.
- **G-code file flush multiplier (`97d9881a`)**: Ares has no G-code file open/config-from-G-code
  path; the flush-multiplier retention rule has no counterpart.
- **Filament sync by type (`27ca4169`)**: Ares has no printer-agent filament sync; its AMS sync
  preset fallback does not select an arbitrary visible preset. The core `first_visible_idx_by_type`
  rule has no separate Ares entry point.
