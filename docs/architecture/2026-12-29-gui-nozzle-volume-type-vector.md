# GUI plater keeps the project's short nozzle volume type vector

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

- `OrcaSlicer.cpp:3415-3495` (`2dff8748`) sizes the CLI's `nozzle_volume_type` to one entry per
  nozzle and writes that sized list into the project config it exports.
- The plater's `PresetBundle::full_fff_config` (`PresetBundle.cpp:5716-6078`) composes the project
  config without that CLI sizing: a project that stores one `nozzle_volume_type` entry keeps that
  one entry (`PresetBundle::load_selections` only pads it when a saved app-config type list is
  restored, `PresetBundle.cpp:4429-4449`). Per-nozzle reads use `ConfigOptionEnumsGeneric::get_at`
  (`PrintConfig.hpp`), which repeats the first entry, and the G-code config block prints the stored
  vector as it is (`GCode.cpp` config block writer).
- A plater slice (`Plater::priv::process`, `Plater.cpp`) therefore keeps the stored short vector,
  while a CLI slice normalizes it. `project_slice/state.rs` applies
  `normalize_cli_nozzle_volume_types` only when `validation.cli` is true.

The 2.5.5 `preset-select` probe confirms the GUI `full_fff_config` of
`tests/parity/planar-cut/center-offcenter.3mf` stores `nozzle_volume_type: "Standard"`; its
`center` and `center-multi` probes slice the reopened project with `Print::apply` directly and print
`; nozzle_volume_type = Standard`, matching the plater slice.
