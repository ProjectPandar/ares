# Multi-extruder config vector columns

## Upstream boundary

Pinned OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `OrcaSlicer.cpp:3167-3200` refreshes retained printer and process presets. The
  resolved system printer is normalized by `Preset.cpp:524-571` and
  `PresetBundle.cpp:7582-7755` before its missing keys are copied into the
  requested configuration. With `single_extruder_multi_material` false,
  `Preset.cpp:535-541` calls `PrintConfig.cpp:10669-10686`
  `set_num_extruders(nozzle_diameter.size())`. That rebuilds
  `extruder_variant_list`, `printer_extruder_id`, and
  `printer_extruder_variant`, and resizes `default_nozzle_volume_type` and the
  extruder option vectors, as specified in
  `preset-extruder-count-normalization.md` and `system-printer-normalize-spec.md`.
- `PrintApply.cpp:1423-1429` selects printer and process columns.
  `PrintConfig.cpp:11623-11660` first synthesizes length-one process columns
  from the completed `extruder_variant_list`; `11702-11730` selects each
  physical extruder's column. A TiQ2 retained project therefore has
  `default_nozzle_volume_type = Standard,Standard`,
  `extruder_variant_list` with two entries, and `print_extruder_id = 1,2`.
  Printer-variant selection repeats the stored `printer_extruder_id = 1,1`.
- `OrcaSlicer.cpp:3510-3770` loads retained filament configurations per slot.
  Vector fields outside `filament_options_with_variant` use per-slot `set_at`
  semantics (`Config.hpp:451-473`), so default filament-preset values of
  `filament_change_length_nc`, `filament_prime_volume`,
  `filament_prime_volume_nc`, and `initial_layer_fan_speed` become one value
  per filament. Variant fields use variant restoration and
  `normalize_filament_values_to_variants` (`PrintConfig.cpp:11431-11457`).
- `PrintConfig.cpp:11430-11443` and `OrcaSlicer.cpp:3815-3834` rebuild the
  eight `filament_dev_options` vectors from the loaded per-slot filament
  configurations.
- `PresetBundle.cpp:508-518` nils nullable filament extruder override fields in
  the default filament preset. `GCode.cpp:8338-8351` omits nil values, so a
  retained system filament composition omits `filament_retract_length_nc`
  unless a configuration authors it.
- `GCode.cpp:8244-8354` serializes the completed applied configuration, so all
  of these columns and their ordering are consequences of preset composition
  followed by `Print::apply`, not of a footer-specific projection.

## Ares boundary

The catalog-backed routes already implement the cited construction:

- `profiles/preset_normalization.rs::normalize_machine`,
  `options/extruder_count.rs::set_num_extruders`, and
  `options/extruder_variant.rs::extend_extruder_variant` normalize completed
  machine presets.
- `profiles/project_refresh/preset/resolved.rs::resolved_preset_config` applies
  that normalization to resolved system presets, and
  `profiles/catalog/compose.rs` applies it to completed catalog machine presets.
- `profiles/project_refresh/filament.rs` and `filament/slot.rs` apply retained
  filament configurations per slot, including `set_filament_dev_options`,
  variant restoration, and per-slot `set_at` growth.
- `options/project_variants.rs` materializes active printer, process, and
  filament columns, and
  `options/project_variants/index.rs::ensure_process_variant_columns` rebuilds
  process columns from the complete extruder variant list.
- `options/config_export/full_config.rs` serializes the resulting applied
  values without key-specific output rewrites.

The direct byte-only `project::load` entry without catalog bytes is the
documented no-resolution compatibility scaffold, not a substitute for a
Native run that resolves retained presets. `project-derived-preset-refresh.md`
requires catalog bytes for project-derived preset refresh, and
`project-cli-filament-vector-witnesses.md` records that this entry cannot
reproduce per-slot preset composition such as nil override defaults or
per-filament vectors. It must not gain implicit preset lookup, global default
expansion, or merged-project preset normalization.

## Public verification

`runner::machine_end_current_filament` previously sent its API comparison
through the no-catalog core entry and compared only selected template lines, so
the TiQ2 config block's column shapes were masked. Use the catalog-backed
application API and CLI adapters, and require complete ordered-output equality
for the TiQ2 retained two-extruder fixture alongside the existing H2C and
Ender-3 controls in both runner modes. Assert the Native premise columns for
the TiQ2 witness before comparing.

The catalog-backed Ares routes already produce the same columns as Native;
this slice adds the missing full-output regression coverage and does not change
production behavior. Included: complete-output machine-end comparisons on the
catalog-backed route. Deferred: changing the direct no-catalog scaffold,
adding fallback preset resolution, or altering registry/full-config
membership.
