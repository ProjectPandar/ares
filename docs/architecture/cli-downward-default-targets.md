# Downward default target list from `cli_config.json`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) expands an empty
`downward_settings` from `resources/profiles/BBL/cli_config.json`. The loader
`load_downward_settings_list_from_config` (`src/OrcaSlicer.cpp:1104–1153`) reads
the JSON document, indexes `printer[printer_model].downward_check`, then looks
up the current system printer name. A missing file, missing `printer` entry,
missing model, missing `downward_check` object or missing printer key only logs
and returns an empty list. A present key yields its string entries.

The caller (`OrcaSlicer.cpp:4725–4750`) runs this expansion only when the
explicit list is empty:

- `downward_settings` non-empty from the CLI keeps the explicit paths; the
  default list is never consulted.
- Otherwise the default list is fetched with `current_printer_model` and
  `printer_name = current_printer_system_name`. Each entry becomes
  `resources_dir + "/profiles/BBL/machine_full/" + entry + ".json"` and is
  loaded through the same machine-file path as explicit targets.
- A default target that does not exist reports the full synthesized path on
  stderr and exits `CLI_FILE_NOTFOUND` (`Utils.hpp:45`, `-3`, process exit
  253), with `error_string` "The input files to the slicer are not found."
  (`OrcaSlicer.cpp:197`). A malformed default target keeps the explicit
  target error (`CLI_CONFIG_FILE_ERROR`, `-5`, exit 251).

The saved project identity comes from the raw `Metadata/project_settings.config`
(`OrcaSlicer.cpp:1815–1894`): `current_printer_model` is `printer_model`
(`:1822`); `current_printer_system_name` is `printer_settings_id`, replaced by
the last `inherits_group` entry when that group has at least two entries and
the last one is non-empty (`:1863–1888`). These fields are assigned only while
loading the saved 3MF; `--load-settings` or `--load-filaments` does not clear
them, and the default lookup still uses them (`:4729–4732`).

The upward list is fetched before the downward check (`OrcaSlicer.cpp:2820–2842`)
and `record_exit_reson` (`:535–590`) writes `upward_compatible_machine` when it
is non-empty. A downward failure therefore keeps the upward list in
`result.json`; `downward_compatible_machine` stays absent.

## Rust destination

- `crates/ares-core/src/project/upward_machine.rs` exposes the saved printer
  identity (model, system name) from `ProjectSettingsRaw`, and
  `CliPresetProject` exposes it to `ares-cli`.
- `crates/ares-cli/src/downward.rs::load` expands the default list when
  `--downward-check` is enabled and the explicit list is empty. It reads
  `cli_config.json` under the resolved resources root, selects the entry for
  the saved identity, and loads each `machine_full/<entry>.json` through
  `load_one`. Missing config, model, or printer key yields an empty list.
- Callers pass the saved identity and resources root: the direct saved-project
  route resolves the installed resources root; the all-plates and `slice`
  subcommand routes use `--resources-dir`; direct STL passes an empty identity
  because raw loaded preset files carry no `printer_settings_id`/`inherits_group`
  pair (the lookup key is empty, so the default list is empty). Loaded-file
  routes (`--load-settings`/`--load-filaments`) keep the identity from the saved
  3MF.
- When a default target fails to load on the direct saved-project or all-plates
  routes, including `--load-settings`/`--load-filaments`, the failure carries
  the upward report selected from the original saved printer source, matching
  `record_exit_reson` ordering.

## Included

- Saved BBL 3MF with `--slice 1` (direct saved-project route) and
  `--downward-check`: exit 253, matching stdout/stderr tail, complete report
  equality including the upward list, no downward field.
- Same route without a pre-created output directory: exit 253, no output files.
- Saved BBL 3MF with `--slice 0` (all-plates route) and `--downward-check`:
  same failure report.
- Saved BBL 3MF with `--load-settings <machine>` and `--downward-check` for
  `--slice 1` and `--slice 0`: the identity from the saved 3MF still selects the
  default list, producing the same failure report and upward list.
- `slice --downward-check -o out/plate_1.gcode` subcommand route: same failure
  report as the direct route.
- Non-BBL saved 3MF control: exit 0, identical G-code, no downward field.
- Edited BBL saved 3MF controls: unknown `printer_model`, printer name absent
  from the map, and removed `downward_check` block all exit 0 without a
  downward field.
- Explicit `--downward-settings` target still wins over the default list.
- Direct STL control with `--downward-check`: no default list expansion, exit
  and output unchanged.

## Excluded

Default list expansion is limited to the saved-project identity path above.
Multi-extruder intersection, wrapping-area checks, wipe-tower contribution,
multiple plates, and non-Linux report adapters remain out of scope. Direct STL
and explicit replacement file sets do not synthesize a saved project identity.

## Verification

The parity rows in
`crates/ares-cli/tests/orca_parity/cli_downward_default_targets.rs` invoke both
engines with the same argv and compare exit status, stdout, stderr (allowing
only the engine-owned resources root prefix inside the synthesized
`machine_full` path), output inventory, and `result.json` after zeroing only
wall-clock fields. Controls assert unchanged success output.
