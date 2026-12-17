# CLI filament file printer technology

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `CLI::run` in
`src/OrcaSlicer.cpp`, keeps one `printer_technology` value while it loads the
inputs. `get_printer_technology` (`:479-483`) returns `ptUnknown` when a config
has no `printer_technology`.

1. `:1355` starts the value from the command line (`--printer-technology`), or
   `ptUnknown`.
2. While loading each input file, `:1983-1990` adopts the file's value when the
   current one is unknown and exits on a known mismatch
   ([cli-mixed-override-stage-and-technology-diagnostic.md](cli-mixed-override-stage-and-technology-diagnostic.md)).
   An STL input has no config, so it leaves the value unknown.
3. The `--load-settings` loop compares at `:2356-2365`, but by then `config` has
   been moved into `load_machine_config` (`:2326`) or `load_process_config`
   (`:2352`). The moved-from config holds no options, so that check always sees
   `ptUnknown`. Settings files never change the value and never trigger the
   check. This was measured with a machine file carrying `"printer_technology":
   "FFF"` (row g4 below).
4. The `--load-filaments` loop loads one file at a time with `load_config_file`
   (`:2421-2428`), checks its type (`:2430-2434`), then compares
   (`:2436-2443`):

   ```cpp
   PrinterTechnology other_printer_technology = get_printer_technology(config);
   if (printer_technology == ptUnknown) {
       printer_technology = other_printer_technology;
   }
   if ((printer_technology != other_printer_technology) && (other_printer_technology != ptUnknown)) {
       BOOST_LOG_TRIVIAL(error) << "invalid printer_technology " <<printer_technology<<", from filament file "<< file;
       record_exit_reson(outfile_dir, CLI_INVALID_PRINTER_TECH, 0, cli_errors[CLI_INVALID_PRINTER_TECH], sliced_info);
       flush_and_exit(CLI_INVALID_PRINTER_TECH);
   }
   ```

`PrinterTechnology` is an `unsigned char` enum (`Config.hpp:228-237`, `ptFFF = 0`,
`ptSLA = 1`), so the stream writes the current value as a raw byte. The result:

* exit status 249;
* stdout `run found error, return -7, exit...`;
* empty stderr;
* `result.json` with `return_code` -7 and `error_string`
  `Unsupported printer technology (not FDM).`. It has no
  `upward_compatible_machine`, because the list is only assigned at `:3005`;
* one log record, written to `00000.log` and suppressed at `--debug 0`:
  `invalid printer_technology <byte>, from filament file <file>`. `<byte>` is
  `\0` for an FFF value and `\x01` for SLA; `<file>` is the argument as given.

The check runs before the next filament file is loaded. So an SLA file in slot 1
reports -7 even when slot 2 is missing. A later slot is compared against the
value adopted from an earlier slot.

Measured in both lanes; the probes are under
`ares-evidence/web/filament-technology-195/` (`probes`, `probes2`).
The SLA file is the compat17 generic PLA filament with
`"printer_technology": "SLA"` appended.

| row | input and argv | Native | Ares at base |
|---|---|---|---|
| f1/f2/f3/g9 | x1c or mk4, stock or saved 3MF, `--slice 1`, SLA filament | 249, log `\0` | 0 |
| f10 | x1c, `--printer-technology FFF` | 249, log `\0` | 0 |
| f11 | x1c, `--slice 0` | 249, log `\0` | 0 |
| f5 | x1c, generic PLA then SLA filament | 249, log `\0` | 1 (`selection has 2 filaments…`) |
| f6 | x1c, SLA filament then a missing file | 249, log `\0` | 253 |
| g6 | x1c, relative SLA path | 249, log has the relative path | 0 |
| g7 | x1c, `--debug 0` | 249, no log | 0 |
| g5 | STL, compat17 machine and process, SLA then FFF filament | 249, log `\x01` on the FFF file | 251 |
| f4 | x1c, filament with `"printer_technology": "FFF"` | 0 | 0 |
| f9/g1/g2/g3 | x1c, `--export-3mf`, `--export-settings`, `--info`, `--export-stl` | 249, log `\0` | 0 |
| f7/f8/g4/g8 | STL with an SLA filament and no earlier known value | 249 at the late check `:4254-4262` (bare `invalid printer_technology ` on stderr) | 0 or 205 |

## Ares boundary

The 3MF slice routes already port step 2 for a CLI override
(`failure/technology.rs::reject_technology_mismatch`, called from
`slice_plates/admission.rs` and `direct_project.rs`). They read the setting files
through `preset_sources/export.rs::read_setting_files`, the `load_config_file`
reader ([cli-malformed-setting-file.md](cli-malformed-setting-file.md)). Nothing
compares a filament file's `printer_technology`, so these routes slice
successfully.

## Change

* `CliPresetProject::printer_technology` (`ares-core`,
  `profiles/entry/cli_presets.rs`) returns the value after step 2 as the enum
  byte: the CLI override, otherwise the embedded project's
  `printer_technology`. It shares the token parsing with
  `printer_technology_mismatch`.
* `preset_sources/export.rs::read_filament_files` is the filament loop. It reads
  and parses each file like `read_setting_files`, then runs the `:2436-2443`
  comparison before it reads the next file. It starts from the value the caller
  passes and adopts a file's value while the current one is unknown. On a
  mismatch it writes the log record through
  `DiagnosticLog::filament_printer_technology` and returns the -7 admission
  failure from `failure/technology.rs` with empty stderr and no upward list.
* Callers:
  * `--slice 0` (`slice_plates/options.rs`) passes the admitted project's value;
  * 3MF `--slice <n>` (`direct_project/replacement.rs`) passes the admitted
    project's value;
  * the STL slice route (`direct_stl.rs`) starts from unknown. Ares rejects
    `--printer-technology` with an STL input before this point (TODO 198).
* Settings files stay on `read_setting_files`; step 3 has no effect to port.

## Verification

`crates/ares-cli/tests/orca_parity/cli_filament_technology.rs`, registered under
`cli_exit_channels.rs`. The SLA and FFF filament files are written by the test
from `compat17/filament-generic-pla.json`. Each case runs both engines in both
lanes. It asserts Native's exit 249, -7 stdout, empty stderr, inventory and log
record. It then compares Ares's exit, stdout, stderr, inventory, `result.json`
and log bytes. The cases are:

* x1c stock 3MF, `--slice 1`, relative SLA path;
* mk4 stock 3MF, absolute SLA path;
* `--printer-technology FFF`;
* `--slice 0`;
* slot 2, after the generic PLA;
* SLA file before a missing filament file;
* STL, SLA then FFF filament (`\x01` record on the FFF file);
* `--debug 0` (no log).

## Deferred

* The `ExportPresets` routes: `--export-3mf`, `--export-settings`, `--info` and
  `--export-stl` (rows f9 and g1-g3). Each needs the source value of its own
  input kind (unsliced, sliced or plain 3MF, or several inputs) before the read.
* STL inputs whose value is still unknown at the filament loop (rows f7, f8, g4
  and g8). The value is adopted from the filament and later rejected by the
  late check `:4254-4262`. Ares's late check reads the effective config, which
  does not carry this adopted value.
* The filament type check (`:2430-2434`), which Native runs before this
  comparison. The reader does not check the type.
* The settings comparison `:2356-2365` (step 3).
