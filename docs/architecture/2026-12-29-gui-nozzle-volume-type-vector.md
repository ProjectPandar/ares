# The window sizes the nozzle volume types to the nozzles

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

- `OrcaSlicer.cpp:3415-3495` (`2dff8748`) sizes `nozzle_volume_type` of a command line run to one entry
  per nozzle and writes that list into the project config it exports.
- The window does the same when it opens a project. `Plater.cpp:9757` calls `load_current_presets`;
  `Tab::load_current_preset` (`Tab.cpp:7278-7312`) calls `Tab::update_extruder_variants`
  (`Tab.cpp:8983-8990`), which resizes the list of `project_config` to the number of nozzles. New
  entries are Standard. Slices and saves of the window therefore carry one entry per nozzle.
- Witness: the official 2.5.5 window opened `tests/parity/planar-cut/clone-single.3mf` (Snapmaker U1,
  four nozzles, one stored entry) and saved four entries.
- Ares applies `normalize_cli_nozzle_volume_types` (`project_slice/state.rs`) to plater slices as well,
  and a plater save writes the list with `resize_export_nozzle_volume_types`. Missing entries come from
  `default_nozzle_volume_type` of the printer.
- The reference programs that open a project without the settings tabs (`center`, `center-multi`,
  `align-*`, `distribute`, `drop`, `split`, `printable-auto-drop`, `clone-selection`, `preset-select`)
  print the stored list. The browser specs read their G-code through `probeGcode`
  (`web/e2e/orcaGcode.ts`), which sizes this one line.

Deferred: `TabPrinter::on_preset_loaded` (`Tab.cpp:6509-6521`) replaces the whole list with the one the
app config keeps for the printer, or with the default list of the printer, when the printer family
differs from the one that was open before. Ares keeps the stored entries.
