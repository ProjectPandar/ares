# Hand-written preset files on `--load-settings` and `--load-filaments`

This slice covers preset files supplied on the command line whose JSON is
incomplete or carries empty metadata: a missing or empty `name`, a machine
file without `printer_model`, a process `compatible_printers` list containing
the empty string, and an empty `type`.

## Upstream boundary

- `OrcaSlicer.cpp:2205-2275` (`load_config_file`): JSON keys are read with
  `key_values[...]` / `config.option(..., true)`, so a missing `name` is the
  empty string and a missing string option is created with its default. A bad
  `type` (including an explicit empty string) prints
  `operator(): unknown config type ... in load-settings` without a line end
  and returns `CLI_CONFIG_FILE_ERROR`.
- `OrcaSlicer.cpp:2280-2374`: the machine/process loop stores the config even
  when its name is empty. The duplicate-file check runs only when the
  previously stored name is non-empty (`if (!new_printer_name.empty())`), so
  an unnamed file does not occupy the name.
- `OrcaSlicer.cpp:2307`: the machine loop evaluates
  `config.option("printer_model", true)`, which inserts an empty
  `printer_model` when the file omits it.
- `OrcaSlicer.cpp:3213` and `:3345`: machine and process overlays
  run only when the respective loaded name is non-empty. `update_full_config`
  copies every key of `load_machine_config` on a machine switch, including
  the empty `printer_model` created above, so the embedded project's model is
  replaced. `--load-filaments` (`:3500-3622`) instead keeps an empty
  `filament_settings_id` slot and still applies the file's option values.
- `OrcaSlicer.cpp:6991-7005`: the Bambu-vendor flag prefers a non-empty
  `printer_model`, then the newly loaded printer name, then the project's
  current system printer name.
- `Preset.cpp:940-982` and `:987-996`: the CLI raw-config wrapper builds a
  throwaway `Preset` printer with `is_system == false` and `inherits()` read
  from its config (`""` when absent). The `compatible_printers` list check
  therefore also accepts an entry equal to the active printer's `inherits`
  text, which is why `[""]` accepts an embedded system machine.

## Ares decisions

- Missing `name` in `profiles::load_settings::metadata` is parsed as the empty
  string for every CLI preset kind, matching the missing-key read above.
  A non-string `name` still takes the silent preset-file failure.
- A machine or process file with an empty name is validated and admitted for
  parsing but is not pushed as a selectable preset, not selected, and not
  overlaid; its embedded counterpart stays in place. Duplicate detection uses
  the presence of a previously loaded non-empty name, mirroring the upstream
  check. An empty-named filament keeps its file slot key and writes an empty
  `filament_settings_id` entry while its options apply normally.
- Direct-import composition uses an internal `ProfileSelection` constructor so
  empty filament document names reach the composed project; the public
  `ProfileSelection::new*` validation still requires non-empty names.
- When a loaded machine file has a non-empty name, composition inserts an
  empty `printer_model` field if the file lacks it. The overlay then clears
  the embedded project's `printer_model`, and `project_is_bbl` falls back to
  the selected printer name. An empty-named machine is not applied and does
  not clear the model.
- Process compatibility checks treat the active printer's `inherits` text
  (empty by default) as a match condition in addition to its system name,
  for both loaded and retained process paths. A non-empty compatibility list
  still rejects names outside it; an empty list still falls back to
  `compatible_printers_condition`.
- Unknown-type diagnostics without `inherits` use the no-newline preset-file
  failure for machine, process and filament files, including entries from
  `--load-filaments` (the upstream message is emitted by `load_config_file`
  and therefore names `load-settings`).

## Deferred

- Crash rows from `[""]` in boolean or enum option lists and filament option
  rows owned by TODO 651 are not changed here.
