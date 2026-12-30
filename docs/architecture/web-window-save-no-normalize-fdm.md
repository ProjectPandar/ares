# The window save does not run `normalize_fdm`

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Upstream source boundary

- The window's Save Project and export paths build the saved config with
  `PresetBundle::full_config_secure()` (`GUI/Plater.cpp:20547`, called from
  `Plater::export_3mf`), which is `full_fff_config(false)` plus the removed private host fields
  (`PresetBundle.cpp:5769-5781`). `full_fff_config` (`PresetBundle.cpp:5833-...`) merges the
  defaults, edited presets and `project_config`; it does not call `DynamicPrintConfig::normalize_fdm`.
  `GUI/Plater.cpp:16360-16386` saves through that `export_3mf`, and
  `Format/bbs_3mf.cpp:8208-8214` writes the resulting config unchanged with `save_to_json`.
- The command line instead normalizes its merged config once before its actions:
  `OrcaSlicer.cpp:4276` calls `m_print_config.normalize_fdm()` (`PrintConfig.cpp:10385-10460`). That
  is the legacy extruder spread, spiral-mode overrides, resolution floor and prime-tower block; the
  export routes (`OrcaSlicer.cpp:4226-4276`, `:6326-6334`) therefore see the normalized values.
- A spiral project saved by the window keeps its stored `wall_loops`, `alternate_extra_wall`,
  `top_shell_layers`, `sparse_infill_density`, `retract_when_changing_layer`,
  `filament_retract_when_changing_layer` and `resolution`; the same project processed by the command
  line has those fields normalized.

## Ares destination

- `project/export/project_settings.rs::write_secure` is the window Save Project writer
  (`PlaterSession::save_project` and `save_project_with_profiles` through `write_plater_project`).
  Its normalization must resize the export nozzle volume types and normalize filament values to
  variants, but must not call `options::project_fdm_normalization::normalize_fdm`.
- The command-line exporters keep `normalize_export_settings` with `normalize_fdm` for
  `saved_settings`, `unsliced_stl_settings`, embedded settings and assemble/sliced exports.

Included: the window's Save Project / export 3MF configuration writer. Deferred: changing typed
`normalize_fdm_1`/`normalize_fdm_2` or the slicer's own `Print::apply` normalization.
