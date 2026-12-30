# Project printer default plate type without multi-bed support

## Upstream behavior

OrcaSlicer 2.5.5 `Sidebar::update_presets` (`src/slic3r/GUI/Plater.cpp:3876-3912`)
initializes the plate type whenever the printer preset updates, including a project
load and a printer switch:

- A Bambu Lab printer or one with `support_multi_bed_types` uses the plate combo:
  during a project load (`is_loading_project()`, `:3889`) it keeps the project's
  stored type; otherwise it uses the printer's stored `curr_bed_type` when valid,
  else `Preset::get_default_bed_type` (`src/libslic3r/Preset.cpp:1140-1154`).
- Every other printer takes `get_default_bed_type` and calls
  `Sidebar::set_bed_type_accord_combox` (`Plater.cpp:4240-4248`), which selects the
  choice and notifies `Plater::priv::on_select_bed_type` (`Plater.cpp:12918-12962`).
  That writes the project config `curr_bed_type` (and app config), and invalidates
  slices of plates whose own type is `btDefault`; a plate with a concrete
  `curr_bed_type` in its own config is not rewritten (`default-bed-type-resolution-250.md`).
- The same `update_presets` printer branch runs on a printer switch, so the rule
  applies both to opening a project and to switching to such a printer.

## Browser behavior

`web/app/src/state/printer.ts` `printerBedType` already returns the printer's default
when the plate combo is hidden (`!showsBedTypes(panel)`) for a printer selection, and
preserves the stored/accorded type for a visible combo. A project opened without a
preset selection has no `PresetSelection`; `updatePrinterPanel` built the panel but
never applied the no-combo default, so the project's stored type (for example
`Cool Plate` in a Snapmaker J1 project) stayed in the slice and produced `M140 S0`.
The panel now sets the project `curr_bed_type` override to the printer default for
that no-selection, hidden-combo case; concrete plate types stay in their own config.

Reference: the 2.5.5 window (`run.sh w36-751-j1`, display `:81`) slices the J1
`tests/parity/closest-lines/single.3mf` project with `M140 S60` / `M190 R60`;
the stored project type is `Cool Plate` with `cool_plate_temp = 0`.
