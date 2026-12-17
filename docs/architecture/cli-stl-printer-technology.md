# CLI printer technology with STL input

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `CLI::run` in
`src/OrcaSlicer.cpp`, treats `--printer-technology` as the starting value of the
input-loading technology state (`:1355`), not as a print setting that needs a
particular route.

* An STL input has no config, so the input-file comparison `:1983-1990` keeps
  the CLI value.
* `--load-settings` files never change it: the comparison at `:2356-2365` sees
  a moved-from config
  ([cli-filament-printer-technology.md](cli-filament-printer-technology.md)).
* Each `--load-filaments` file is compared with it (`:2436-2443`). A known
  mismatch logs `invalid printer_technology <byte>, from filament file <file>`
  and exits -7.
* After the preset loops and the process compatibility check (`:3001`),
  `:4246` writes the state into `m_print_config`. `:4254-4262` then exits -7 for
  any value but FFF, printing the bare `invalid printer_technology ` line on
  stderr. This happens before any action: slicing, validation, `--info` and
  every export.

So with STL input the option is accepted on every route. `FFF` changes nothing
an FFF preset set does not already say. `SLA` exits 249 at the late check,
unless an earlier exit (missing file, process compatibility) comes first.

Measured in both lanes (official and seeded), with
`tests/parity/stl-exact-repeated-corners/clean.stl` and the compat17 machine,
process and generic PLA presets. Each row was identical in both lanes.

| argv besides the presets | Native | Ares at base |
|---|---|---|
| `--printer-technology FFF --slice 1`, `--slice 0`, `--export-3mf`, `--export-settings`, `--export-stl`, `--info` | same exit and outputs as without the option | exit 2 (`print options require one STL…`) |
| `FFF --slice 1`, no presets | 205 (-51), as without the option | exit 2 |
| `FFF --slice 0 --arrange 0` | 154 (-102), as without | 154 |
| `SLA --slice 1`, `SLA --slice 0`, filament only | 249, bare stderr line | exit 2 |
| `SLA --slice 0 --arrange 0` | 249 | 249 |
| `SLA`, incompatible process / missing filament | 239 (-17) / 253 (-3) | exit 2 |
| `FFF`, SLA-tagged filament | 249, log `\0` on the filament | exit 2 |
| `SLA --info`, `--export-3mf`, `--export-settings`, `--export-stl`, no presets | 249, bare stderr line | exit 2 |

## Ares boundary

`args/print_options.rs::resolve` collects every print option into
`ConfigOverrides`. It admits them only for one STL with loaded presets,
`--slice 0`, `--arrange 0` and `--outputdir`, or for a saved 3MF print route.
Otherwise it exits 2. `--printer-technology` is one of those options.

With the option admitted, the STL routes behave as follows (measured with an
experimental admission, both lanes):

* The loaded-preset STL slice route (`direct_stl.rs` into
  `slice_with_load_settings`) applies the overrides. Its effective
  configuration check (`project/effective_config.rs`, the `:4254-4262` port)
  gives Native's exit, stdout and stderr for every row: FFF outputs are
  byte-identical, SLA exits 249, and the earlier -17 and -3 exits come first.
  But that check runs inside the arranged STL plate loop, and
  `failure/slicing.rs::with_stl_reports` then writes plate 1 and its layer
  height, wall loops and sparse infill density into the -7 `result.json`.
  Native's check runs before any plate, so its report keeps plate 0 and zeros.
* The no-preset slice, `--info`, `--export-3mf`, `--export-settings` and
  `--export-stl` routes match Native for `FFF`. They do not run that check, so
  they would ignore `SLA` and produce output where Native exits 249.
* The STL filament check (`read_filament_files`) starts from unknown, so a
  filament tagged with the other technology is not reported.

## Change

* `args/print_options.rs`: an override set whose only key is
  `printer_technology`, with STL inputs only and no subcommand, is admitted:
  * on every route when the value is `FFF`;
  * on the loaded-preset slice routes (a `--slice` selection with
    `--load-settings` or `--load-filaments`, without `--info` or an export)
    when the value is `SLA`.

  Every other shape keeps today's rejection.
* `direct_stl.rs` starts `read_filament_files` from the CLI value
  (`ares_core::cli_printer_technology`, which `CliPresetProject` already uses
  for 3MF input) instead of unknown.
* `failure/slicing.rs::with_stl_reports` treats -7 like the global -5 and
  leaves the plate fields of its report alone.

## No-preset routes

Without `--load-settings` and `--load-filaments`, no `CLI::run` stage between
model loading and `:4254-4262` can exit: no file is read, the filament loop is
empty and `:3001` has no process to compare. The check therefore runs as soon
as a route has loaded its models. Measured in both lanes: `SLA` with `--slice
1`, `--slice 0`, `--slice 0 --arrange 0`, `--info`, `--export-3mf` or
`--export-stl` exits 249. stderr is the bare line, `result.json` has plate 0
and zeros, and nothing else is written.

* `args/print_options.rs` also admits `SLA` with STL input and no preset files
  when the route is a `--slice` selection, `--info`, `--export-3mf` or
  `--export-stl`, and neither `--inspect-mesh`, `--inspect-paint` nor
  `--export-settings` is given.
* `failure/technology.rs::technology_without_presets` is the `:4254-4262` exit
  for a run without preset files. It fails for any CLI value but FFF, with the
  `SliceError::InvalidPrinterTechnology` report.
* Each Ares entry point of those routes calls it after its models load:
  * `direct_stl::run` (the slice routes and `--info` with `--slice`) after
    `load_models`, before repair, grounding and the info text;
  * `cli_info::run` after the input loop, before printing;
  * `export_3mf::run_direct` after `stl::import_models`, before grounding and
    the export;
  * `export_stl::run_direct` after the input files are read, before the core
    export.

## Loaded-preset slice routes: the state, not the presets

On the loaded-preset STL slice routes, `:4246` writes the technology *state*
into `m_print_config`, replacing whatever the machine or process preset says.
The state is:

* the CLI value (`:1355`);
* else the first filament file that names one (`:2436-2438`);
* else FFF (`:4035-4036`).

Measured in both lanes:

| presets (no CLI value) | Native | Ares at base |
|---|---|---|
| SLA-tagged filament, `--slice 1`, `--slice 0` | 249 | 0 |
| SLA-tagged filament, `--slice 0 --arrange 0` | 249 | 154 |
| SLA-tagged filament only (no `--load-settings`), `--slice 1` | 249 | 205 |
| SLA-tagged filament, incompatible process | 239 (-17 first) | 239 |
| SLA-tagged machine, or SLA-tagged process, `--slice 1` | 0 | 249 |
| SLA-tagged machine, `--slice 0 --arrange 0` | 154 | 249 |

Ares composes the effective `printer_technology` from the preset files and
reads it in `project/effective_config.rs`, so it follows the presets instead
of the state.

* `ConfigOverrides::with_printer_technology` (core) carries the state, and
  `ConfigOverrides::apply` writes it after recording the changed CLI values.
  That is the `:4246` write, which follows the `:4157-4223` recording, so
  `different_settings_to_system` does not list it. It lands on the layer that
  already wins over the presets.
* `preset_sources/export.rs::read_stl_filament_files` runs the filament loop
  from the CLI value and keeps the adopted state. When the CLI gives none, it
  writes the state into the overrides if the state is SLA or a settings file
  names a technology other than FFF. Otherwise the presets already hold FFF,
  so the override set stays unchanged and the run stays byte-identical.
* `direct_stl.rs` calls it on the loaded-preset route. `read_filament_files`
  takes the state as `&mut Option<u8>`, so its 3MF callers are unchanged in
  behavior.

## Loaded preset stages

With `--load-settings` or `--load-filaments` and an STL input, `CLI::run` runs
the preset stages before the action:

* the `--load-filaments` loop rejects a file whose config type is not
  `filament` (`OrcaSlicer.cpp:2418-2434`), logging
  `run: unknown config type <type> of file <file> in load-filaments` and
  exiting -5 (exit 251);
* the process compatibility check (`OrcaSlicer.cpp:2922-3003`) logs
  `run 3001: process not compatible with printer.` and exits -17 (exit 239)
  when the loaded process excludes the machine;
* flush preparation (`OrcaSlicer.cpp:3925-3934`) rejects a sparse filament
  palette whose `filament_is_support` count differs from `filament_colour`'s
  size, logging `filament_is_support's count <n> not equal to
  filament_colour's size <m>` and exiting -5 (exit 251).

The `--info`, `--export-stl`, `--export-3mf` and `--export-settings` routes run
these stages before their action:

* `cli_info::run` reads and validates the preset files, composes the presets
  for each STL input and runs the stages before printing any object text;
* `export_stl::run_direct` runs the stages through the arranged export and also
  on the raw `--arrange 0` path after the raw export result is computed, before
  the output directory is created; stage errors are not mapped to the STL
  input error;
* `export_3mf::run_direct` runs the stages inside the unsliced STL preset
  composition; the palette mismatch maps to -5 (exit 251) with its log line
  rather than the 3MF export error;
* `direct_stl::run`'s `--export-settings` branch runs the stages inside the STL
  settings export; stage errors write `result.json` instead of Rust's generic
  exit 1 error.

The slice route writes the same palette log line before its -5 exit. Stage
failures write no model artifact and no `--info` text.

### Empty input lists

Upstream's input loop (`OrcaSlicer.cpp:1724`) iterates only over
`m_input_files`, so an empty list leaves `m_models` empty without an error.
Preset loading and the preset stages (`OrcaSlicer.cpp:2418-2434`,
`:2922-3003`, `:3925-3934`, `:4246-4262`) do not depend on the model count
and still run. The `--export-stl` and `--export-stls` actions (`:6398-6412`)
then call `export_models`, whose loop over `m_models` (`:8332`) runs zero
times, returns true, and `CLI::run` records success (`:8126-8136`) with exit
0.

`validate_stl_preset_stages` therefore composes and validates an empty model
project instead of rejecting empty `inputs`, so the same compatibility,
palette and technology stages still run. `export_models` returns an empty
artifact list for empty inputs without constructing an orientation project,
and `export_stl::export` only creates the STL output directory when there are
artifacts to write. The run still writes `result.json` and exits 0.

### Slice subcommand diagnostics

The `slice` subcommand exposes no diagnostic options, and its plate path
already passes no `DiagnosticLog`. Its `--export-stl` and `--export-stls`
route also uses a silent log, so a preset rejection (including the wrong-type
`--load-filaments` exit 251 at `OrcaSlicer.cpp:2418-2434`) writes
`result.json` without creating a default `00000.log` in the working
directory. The top-level direct route keeps its configured diagnostics.

On the loaded-preset STL routes the late printer-technology check
(`OrcaSlicer.cpp:4246,4254-4262`) follows the filament loop, compatibility
stage and palette preparation. The technology state is the CLI value, else
the first filament file that names one, else FFF (`:1355,2436-2438,
4035-4036`), so an SLA-tagged filament or a CLI `SLA` exits -7 with the bare
`invalid printer_technology ` stderr line and untouched route artifacts. An
incompatible process still exits -17 first, and an SLA-tagged machine with no
CLI value is written over by the FFF state as on the slice route.

* `preset_sources/export.rs` exposes STL loaders that call
  `read_stl_preset_files` and reuse the same technology adoption.
* `cli_info.rs`, `export_3mf.rs` and `export_stl.rs` pass the adopted
  overrides into project composition and validation; the STL
  `--export-settings` request carries them.
* `project_slice/preset_stages.rs` adds the late `-7` check after
  compatibility and palette preparation. Stage failures map it through
  `failure/preset_stages.rs` without a log line, so every route writes the
  global report shape.
* `export_3mf/stl.rs` forwards the CLI overrides into the sliced plate
  request, closing the `--slice ... --export-3mf` route.
* `project/export_stl.rs` and `project/export_stl/arranged.rs` forward
  overrides through arranged and raw export validation.

`args/print_options.rs` admits `--printer-technology SLA` on STL inputs with
loaded presets for `--info`, `--export-3mf`, `--export-settings`,
`--export-stl` and the sliced export combinations.

## Verification

`crates/ares-cli/tests/orca_parity/cli_stl_printer_technology.rs`, registered
under `cli_exit_channels.rs`. Each case runs both engines in both lanes with
`clean.stl` and the compat17 presets. It asserts Native's exit, then compares
Ares's exit, stdout, stderr, inventory and `result.json`. It also compares the
G-code (without the `; generated by` line) when one is written, and the log
bytes when a filament record is expected. The cases are:

* `FFF`: `--slice 1`, `--slice 0`, `--info`, `--export-stl`, and `--slice 1`
  without presets (-51);
* `SLA`: `--slice 1`, `--slice 0`, and a missing filament file (-3 first);
* `SLA` without presets: `--slice 1`, `--slice 0`, `--slice 0 --arrange 0`,
  `--info`, `--export-3mf` and `--export-stl`;
* no CLI value with an SLA-tagged filament: `--slice 1`, `--slice 0`,
  `--slice 0 --arrange 0`, filament only, and an incompatible process (-17);
* no CLI value with an SLA-tagged machine (`--slice 1`, G-code compared, and
  `--slice 0 --arrange 0`) or an SLA-tagged process;
* `FFF` with an SLA-tagged filament (log `\0`);
* `SLA` with an FFF-tagged filament (log `\x01`).

`crates/ares-cli/tests/orca_parity/cli_stl_preset_stages.rs`, also registered
under `cli_exit_channels.rs`, runs both engines with `clean.stl` and the
compat17 presets and compares exit, stdout, stderr, inventory, `result.json`
and the error log. The cases are:

* an incompatible process on `--info`, `--export-stl`, `--export-3mf`,
  `--export-settings` and `--export-stl --arrange 0` (exit 239);
* two filaments on the same machine on `--info`, `--export-stl`,
  `--export-3mf`, `--export-settings`, `--export-stl --arrange 0` and
  `--slice 1` (exit 251);
* a machine preset file passed to `--load-filaments` on `--info` (exit 251).

`crates/ares-cli/tests/orca_parity/cli_stl_preset_technology.rs`, also
registered under `cli_exit_channels.rs`, runs the same comparison with
`clean.stl` on the SLA rows. It covers CLI `SLA` on `--info`,
`--export-3mf`, `--slice 1 --export-3mf`, `--export-settings` and
`--export-stl`; the same exits with an SLA-tagged filament and no CLI value on
those routes; an incompatible process with CLI `SLA` staying at -17; and the
filament technology mismatch on `--info`.

## Deferred

* On `--export-stl` the STL is parsed inside the core export, so with `SLA` a
  file that fails to parse exits 249 where Native's load error comes first.
* `--printer-technology` together with other print options outside the admitted
  routes, and with a 3MF input outside the saved-project routes.
