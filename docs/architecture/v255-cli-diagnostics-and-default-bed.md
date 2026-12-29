# CLI diagnostics and default bed type at OrcaSlicer 2.5.5

## Upstream behavior

- `src/OrcaSlicer.cpp:3026,3039,6897` and
  `src/libslic3r/Format/bbs_3mf.cpp:6460,6904` changed source line numbers for
  the CLI log records `run 3026 : current 3mf file not support the new printer`,
  `run 3039: process not compatible with printer.`,
  `6897, can not find filament_volume_map/filament_nozzle_map/filament_map under
  Nozzle Manual mode`, and `_save_model_to_file:6460/6904`. The CLI emits the
  2.5.5 numbers.
- `src/OrcaSlicer.cpp:2864,2888` warns with
  `run:<line>, can not find system preset file: <path> ` when the original
  BBL machine or process file is absent. `src/OrcaSlicer.cpp:4069-4083` selects
  `no filament colors found in projects` when the project palette does not
  trigger a flush-matrix rebuild, and `MultiNozzleUtils.cpp:900-916` logs
  `load_nozzle_infos_with_compatibility: building nozzle list from filament map
  and volume types` for an old plate without `<nozzle>` tags and without one
  nozzle group per filament.
- `src/OrcaSlicer.cpp:3374-3395` defaults `curr_bed_type` from the printer only
  when `new_printer_name` is non-empty, `current_printer_name` is empty and the
  CLI has no `curr_bed_type`. The printer is looked up by name in the data
  folder's preset bundle (`PresetBundle::printers.find_preset2`); otherwise the
  resolved machine file is used. `Preset::get_default_bed_type`
  (`Preset.cpp:1120-1153`) reads `default_bed_type` first (enum name or number),
  then `get_current_printer_type` (`Preset.cpp:1030-1043`) searches only the
  bundle vendors' `model_id`s. Without a loadable bundle the warning
  `CLI: no preset bundle for curr_bed_type default: <error>` is logged and
  `curr_bed_type` is left untouched. Without a data folder (library, browser,
  `ares slice`) the built-in catalog supplies the printer model id.
- `src/OrcaSlicer.cpp:3476-3493` sizes `new_nozzle_volume_type` by the CLI
  override or the project's list (then `default_nozzle_volume_type`), so each
  Hybrid head logs `get_extruder_variant_string, unsupported
  NozzleVolumeType=2` in the new-extruder loop after the vendor lookup, in
  addition to the earlier current-extruder lookup.
- `src/OrcaSlicer.cpp:1533` prints `Neither DISPLAY nor a Wayland socket found,
  GUI mode not available.`.

## Ares boundary

- `crates/ares-core/src/profiles/catalog/source_records.rs` keeps the data
  folder bundle (`data_bundle`) separate from the vendor tree of the
  `--load-settings` file; `printer_preset` and `model_id_for_printer_model`
  query only that bundle. `crates/ares-cli/src/preset_sources/resolve.rs`
  loads only the data folder's model ids for `from: system` files and the full
  user bundle for `from: User` files.
- `crates/ares-core/src/profiles/load_settings/preset_names.rs` resolves the
  bed type from that bundle or the resolved machine file, and yields the High
  Temp fallback when no bundle is present.
- `crates/ares-core/src/options/overrides.rs` defines `Default` as
  `ConfigOverrides::empty()` so library callers and `from_json` agree.
- `crates/ares-cli/src/diagnostics.rs`, `diagnostics/vendor.rs`,
  `export_3mf/archive.rs` and `diagnostics/reports.rs` carry the 2.5.5 records
  and warning conditions; `crates/ares-cli/src/slice_plates.rs` and
  `compatible_machine.rs` emit the missing preset, palette and nozzle-list
  records before plate validation.
- `crates/ares-core/src/project/upward_machine.rs` counts the new-extruder
  Hybrid lookups; `crates/ares-cli/src/diagnostics/vendor.rs` logs them after
  the vendor lookup.
