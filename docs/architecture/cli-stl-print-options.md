# CLI print options with STL input

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `CLI::run` in
`src/OrcaSlicer.cpp`, collects print options from argv into a separate config
and applies them to the loaded print configuration before deciding which
actions need it:

* `read_cli` recognizes the print-option flags (`:6297` onward). Their values
  are stored in `m_extra_config`, while `m_config` keeps the keys typed by the
  user.
* The input and preset stages run first (`:1355`, `:1983-1997`, `:2277-2480`,
  `:3001`). An STL has no embedded configuration, so the preset files and the
  CLI state supply its base values.
* Flush-matrix preparation (`:3857-4023`) and region composition
  (`:4128-4226`) run before the command-line values are merged.
* `:4157-4223` records changed CLI keys in
  `different_settings_to_system`, then applies `m_extra_config` to
  `m_print_config`. `:4246` writes the technology state.
* `:4254-4256` overlays the static `FullPrintConfig` defaults on any key the
  loaded presets and the command line did not provide.

The action dispatch follows that preparation. `--export-settings` (`:6326`),
`--info` (`:6335`), `--export-stl` (`:6398`), `--export-stls` (`:6405-6409`),
`--export-3mf` (`:6423`) and `--slice` (`:6441`) all observe the same merged
print configuration. In particular, an STL slice with print options uses the
overridden values on every plate, including when no preset file was given.
A failed slice still writes the report values taken from that configuration
(`:6927-6932`, `:557-559`). `--export-settings -` writes the settings document
to stdout after a header (`:1453-1459`).

## Measured routes

Both execution environments (official and seeded) produced the same exit codes
and output comparisons for every shape below, using
`tests/parity/stl-exact-repeated-corners/clean.stl` or `repeat-tail.stl` with
the compat17 machine, process and generic PLA presets.

At the base revision, Ares rejects any print option on all of these routes
with exit 2 and:

```text
print options require one STL with loaded presets, --slice 0, --arrange 0 and --outputdir, without export or cloning, or a saved 3MF print route
```

The admission conflict hides both accepted and failing Native behaviors:

| STL input and presets | Slice/action shape | Native | Ares at base |
|---|---|---|---|
| one STL, machine/process/filament, `--slice 1 --arrange 0` | layer height, wall loops, infill, statistics | 0, G-code and report match | exit 2 |
| one STL, machine/process/filament, `--slice 1 --arrange 0`, changed layer height | same | 0, differs as expected | exit 2 |
| multiple STLs, presets, `--slice 0/1`, arrange default or 0 | layer height, walls, infill | 0 or 154 (-102) | exit 2 |
| one/multiple STL, `--slice -1` | layer height, walls, infill | 0, 155 (invalid plate) or 254 (setup) | exit 2 |
| one STL, settings only (no filament file), `--slice 1` | layer height, walls, infill | 0, full G-code | exit 2 |
| same, `--slice 0 --arrange 0` | layer height | 154 (-102) | exit 2 |
| one STL, filament only (no settings file), `--slice 1` | layer height | 205 (-51) | exit 2 |
| one STL, no preset files, `--slice 1` | layer height, walls, infill | 205 (-51), report carries the CLI values | exit 2 |
| same, `--slice 0 --arrange 0` | layer height | 154 (-102), report carries the CLI values | exit 2 |
| presets, `--slice 1`, `--export-statistics` | layer height | 0, statistics present | exit 2 |
| presets, `--slice 0`, `--clone-objects=1` | layer height | 0 | exit 2 |
| presets, `--slice 1`, `--info` | layer height | 0 or 154 | exit 2 |
| presets, `--slice 1`, invalid value | setup failure | 254, stderr diagnostic | exit 2 |

With admission widened alone, three further differences remain:

1. **No-preset slice report.** With `--layer-height 0.3`, both engines exit
   205 (-51), and the same error text is written. Native's `result.json`
   reports `layer_height: 0.30000001192092896`; Ares reports
   `0.20000000298023224`, the static default, because the no-preset
   `OptionStl` load ignores the CLI overrides.
2. **Settings-only slice configuration.** With a machine and process file,
   no filament file, and `--layer-height 0.3 --slice 1`, both engines exit 0
   and the G-code differs in one footer value: Native writes the 16-entry
   default `flush_volumes_matrix`
   (`0,280,280,280,280,0,280,280,280,280,0,280,280,280,280,0`), while Ares
   writes `flush_volumes_matrix = 0`. The no-print-option control on the same
   route writes the full matrix. `flush_multiplier`,
   `filament_colour`, `filament_settings_id` and
   `different_settings_to_system` are otherwise identical.
3. **Settings-only no-slice report.** The same configuration with
   `--slice 0 --arrange 0` exits 154 in both engines and differs only in the
   reported matrix-derived state; the CLI layer-height value itself is used.

Metadata and model-export routes use the same merged configuration before
action dispatch:

* `--info` prints model information (`OrcaSlicer.cpp:6335-6340`), and
  `--inspect-mesh` / `--inspect-paint` emit model metadata and exit at
  `:6354` / `:6380`.
* `--export-stl` writes the positional model at `:6398`, `--export-stls`
  writes each loaded object under a directory at `:6405-6409`, and unsliced
  `--export-3mf` writes the project archive at `:6423`.

The measured single-STL shapes recover the same exit, stdout, stderr,
output inventory and file contents after admission, except that unsliced
`--export-3mf` inherits the pre-existing missing `00000.log` inventory entry
(also present without print options). Its archive members and report match.
The print-option rows are `--info` with and without presets,
`--inspect-mesh` with and without presets, `--inspect-paint` without
presets, `--export-stl` with and without presets, `--export-stls` with
presets, and unsliced `--export-3mf` with and without presets.

Direct STL `--export-settings` also consumes the merged configuration before
action dispatch. `OrcaSlicer.cpp:4158-4221` applies the command-line values
and records changed or previously absent keys in
`different_settings_to_system`: process keys in the first column, filament
keys in the middle columns and machine keys in the last column. A key absent
from the loaded configuration is recorded even when the typed value equals
the built-in default; a typed value equal to a value supplied by a loaded
preset is not recorded. `:4254-4256` fills omitted keys from `FullPrintConfig`
afterwards, before `:6326-6334` writes the file or stdout document.

The measured no-preset `--export-settings` shapes recover the same exit,
stdout, stderr, output inventory, report and complete settings bytes after
admission: file and stdout exports with layer height, wall loops and sparse
infill density; two STL inputs; a machine-owned `--nozzle-diameter` override
recorded in the last column; a typed layer height equal to the built-in
default recorded because no preset carries the key; and a file export
ordered before a failing slice. Whole-document byte comparisons use shapes
that avoid the pre-existing loaded-preset scalar-vs-array serialization
difference; no keys are filtered, masked or rewritten.

Other shapes are outside this route family:

* combining print options with sliced `--export-3mf`;
* loaded-preset `--export-settings` shapes that contain the pre-existing
  scalar-vs-array serialization difference;
* combinations of metadata and model-export actions;
* the pre-existing missing `00000.log` inventory entry on some successful
  direct STL actions (`--export-statistics` included); comparisons do not
  hide that file and the affected cases are not part of this route family;
* non-slice preset-stage differences already present without print options.

## Ares boundary

`args/print_options.rs::resolve` owns the argv scanner and `ConfigOverrides`.
It admits skip routes only through `saved_project_route`, the STL slice
predicate, the metadata and model-export predicate, or the STL
`--export-settings` predicate, so routes outside those families still fail
in clap before loading models.

For metadata and model-export routes, the only admission change is the route
predicate. They do not need a new override consumer: `--info` and the inspect
actions read model metadata, `--export-stl` and `--export-stls` export
geometry without consulting the print configuration, and unsliced
`--export-3mf` already consumes `take_cli_config_overrides`. The owned
integer-vector collection in `resolve` must cover these routes too, so an
explicit `--filament-map`, `--filament-nozzle-map` or `--filament-volume-map`
is parsed through the same override path as on slice routes. The existing
`saved_project_route`, slice admission, and technology-only admission stay
unchanged.

For STL `--export-settings`, the admission predicate accepts one or more STL
inputs with any preset subset, with or without `--slice`/`--outputdir`, while
excluding metadata actions and other export actions. `LoadSettingsRequest`
carries `&ConfigOverrides`; `direct_stl.rs` fills it from
`args.print_overrides`, and `export_stl_settings` forwards it to
`LoadSettingsSliceRequest.overrides`. The existing STL composition path then
applies the overrides after loaded presets and records CLI-changed keys
through `options::overrides::dirty_columns::record_changed`; absent keys are
recorded, equal loaded values are not, and process/filament/machine columns
follow the same ownership split. Flush preparation receives the same
overrides. Other `LoadSettingsRequest` consumers pass empty overrides where
they do not consume print configuration, preserving existing geometry,
saved-project and 3MF export behavior.

After admission, the loaded-preset STL slice route already carries
`args.print_overrides` through `LoadSettingsSliceRequest`, but the no-preset
route calls `slice_cli_stl_with_defaults_processed()` or
`slice_imported_stl_with_defaults_processed()` and never receives the
overrides. In core, `ProjectInput::OptionStl` enters
`option_stl::load_input()`, which calls
`default_settings_with_overrides()` with an empty override set and captures
`PreparationContext` without applying the CLI values to the raw settings.
That leaves the report's `layer_height`, `wall_loops` and
`sparse_infill_density` at defaults.

The loaded-preset settings-only slice needs one more correction.
`project/domain/profile_input/stl_settings.rs::compose` has two paths. The
empty-override path uses the composed profile and resets absent filament
fields from the static defaults. The nonempty-override path builds the raw
settings from project options without a filament preset, then restores the
absent `filament_settings_id` from the registry default, whose vector has one
empty entry. Palette normalization reads that as one filament with no colour
override and rebuilds the flush matrix from the selected filament count,
collapsing the default 16-entry matrix to the single value `0`. The
no-print-option control keeps the empty filament selection and therefore the
default matrix.

## Change

* `args/print_options.rs`: admit print options on STL slice routes with one or
  more STL inputs, a `--slice` selection (including `0`, `1` and `-1`), any
  arrange mode, with or without presets. The route excludes
  `--inspect-mesh`, `--inspect-paint`, `--export-3mf`, `--export-settings`,
  `--export-stl` and `--export-stls`. Other routes and non-STL inputs keep
  today's admission behavior.
* `args/print_options.rs`: admit print options on STL metadata and
  model-export routes without a slice selection: exactly one of `--info`,
  `--inspect-mesh` or `--inspect-paint`, or exactly one of `--export-stl`,
  `--export-stls` or unsliced `--export-3mf`. `--export-settings`, sliced
  `--export-3mf`, combined actions and non-STL inputs keep today's behavior.
  The owned integer-vector collection applies to these admitted routes as
  well; no new configuration consumer is added.
* `args/print_options.rs`: admit print options on direct STL
  `--export-settings` routes with one or more STL inputs, with or without
  `--slice`/`--outputdir`, and with no, partial or complete presets. The
  predicate excludes metadata actions, `--export-3mf`, `--export-stl` and
  `--export-stls`; sliced `--export-3mf` and non-STL inputs keep today's
  admission behavior.
* `profiles/load_settings.rs`, `profiles/entry/load_settings.rs`,
  `direct_stl.rs`, `export_3mf.rs`, `export_stl.rs`,
  `preset_sources/export.rs` and `settings_export.rs`: carry
  `&ConfigOverrides` in `LoadSettingsRequest`; pass `args.print_overrides`
  from the direct STL export-settings caller into `export_stl_settings` and
  its `LoadSettingsSliceRequest`; keep empty overrides for callers that do
  not consume print options. The existing composition, flush preparation and
  `different_settings_to_system` recording paths apply the overrides, so
  exported file and stdout documents contain the changed values and dirty
  columns.
* `direct_stl.rs`: pass `args.print_overrides` into the no-preset slice path
  so the report configuration is built from the overridden settings.
* `project_slice/option_stl.rs` and `project_slice/source.rs`: thread the
  override set through `OptionStl` loading, apply it to raw settings before
  the static full-config defaults are filled, and capture flush-matrix
  preparation from the pre-override raw values. Keep the existing public
  helpers as empty-override wrappers.
* `project/domain/profile_input/stl_settings.rs`: when CLI overrides exist
  but no filament preset was selected, keep `filament_settings_id` empty so
  palette normalization sees the same filament count as the empty-override
  path and preserves the default flush matrix. Values supplied by the user
  still win over the restored defaults.

## Verification

`crates/ares-cli/tests/orca_parity/direct_stl_print_options.rs`,
`direct_stl_print_options_report.rs` and
`direct_stl_print_option_routes.rs`, registered under
`direct_stl_scale.rs`. Each case runs both engines in both execution
environments and checks exit code, stdout, stderr, output inventory and
`result.json`. Successful slices compare the complete G-code without the
generated-by header, and plugin outputs are compared byte for byte. Cases
cover:

* loaded-preset one-STL slices with layer height, wall loops, infill and
  statistics, including an invalid option value and a `--slice -1` shape;
* multiple STL inputs with arrange on and off, and `--clone-objects`;
* settings-only slices (`--slice 1` with G-code comparison and
  `--slice 0 --arrange 0`), plus the no-print-option control;
* filament-only and no-preset slices, including the failing report that must
  carry the CLI layer height and the no-present `--slice 0 --arrange 0`
  report;
* `--info` combined with a slice selection, and an STL route with a saved
  3MF control to confirm the existing saved-project admission is unchanged;
* `crates/ares-cli/tests/orca_parity/cli_export_settings_stl_routes_print_options.rs`,
  registered under `case_support.rs`: direct STL `--export-settings` with
  print options, comparing complete settings bytes on no-preset shapes: file
  and stdout exports with layer height, wall loops and sparse infill density;
  two STL inputs; a machine-owned `--nozzle-diameter` override recorded in
  the machine column; a typed layer height equal to the built-in default
  recorded because no preset carries the key; and a file export ordered
  before a failing slice. Existing no-option export-settings controls remain
  in `cli_export_settings_stl_routes.rs`. Whole-document byte comparisons use
  shapes that avoid the pre-existing scalar-vs-array serialization
  difference; keys are not filtered, masked or rewritten;
* metadata routes without a slice: `--info`, `--inspect-mesh` and
  `--inspect-paint` with compatible presets and without presets, each with a
  no-option control;
* model-export routes without a slice: `--export-stl` with and without
  presets, `--export-stls` with presets, and unsliced `--export-3mf` with and
  without presets, each with a no-option control. The unsliced 3MF cases
  compare exit, stdout, stderr, `out/result.json` and archive members, and
  intentionally leave the pre-existing `00000.log` inventory difference
  outside their assertions.

## Deferred

* Print options on sliced `--export-3mf` keep their existing admission
  behavior.
* Pre-existing loaded-preset scalar-vs-array serialization differences remain
  separate; whole-document comparisons use shapes that avoid them and no keys
  are filtered, masked or rewritten.
* Non-slice preset-stage order differences that are already present without
  print options remain separate.
