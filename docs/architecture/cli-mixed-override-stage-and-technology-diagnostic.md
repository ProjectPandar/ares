# CLI mixed override validation stage and technology source diagnostic

This note specifies two CLI override residuals: mixed-filament overrides
validated at the setup stage, and the printer technology source diagnostic.

## Mixed-filament overrides at CLI setup

Upstream `OrcaSlicer.cpp:1882-1910` reads command-line config values into
`m_config`, then splits the input-file keys from the printer configuration.
`m_config.validate(true)` runs at `OrcaSlicer.cpp:8230`. A failure prints
`Params in command line error: ` followed by the newline-separated error list
at `OrcaSlicer.cpp:8244-8250` and exits with `CLI_INVALID_PARAMS` (-2, shell
status 254) through `setup params error` at `OrcaSlicer.cpp:1329-1333`.
`Slicer::validate` calls `validate_mixed_filament_params`
(`PrintConfig.cpp:12674`, definition `FilamentMixer.cpp:800-906`) after the
array-size checks in `DynamicPrintConfig::validate`
(`PrintConfig.cpp:10677-10697`). The loaded-project path instead prints
`Param values in 3mf/config error: ` at `OrcaSlicer.cpp:4277-4284` and exits
with `CLI_INVALID_3MF` (238).

The mixed validation rules are:

- Setting any mixed sub-parameter (`filament_mixed_components`,
  `filament_mixed_sublayer_ratios`, `filament_mixed_gradient`,
  `filament_mixed_gradient_range`, `filament_mixed_gradient_curve`, or
  `filament_mixed_gradient_per_part`) without `filament_is_mixed` reports
  `filament_is_mixed: must be set when mixed filament parameters are
  specified` (`FilamentMixer.cpp:759-772,810-817`).
- Vector keys shorter than the logical filament slot count are extended with
  defaults (`PrintConfig.cpp:3538-3597` definitions; `OrcaSlicer.cpp:4243-4244`
  resize). Per-slot ratios must parse as two positive integers summing to 100
  (`FilamentMixer.cpp:694-727`), and gradient ranges must parse as `start:end`
  with `1 <= start < end <= 100` (`FilamentMixer.cpp:730-745`).
- An enabled mixed slot must carry at least two component ids
  (`FilamentMixer.cpp:842-860`), and mixed gradient slots require the gradient
  flag, range and curve (`FilamentMixer.cpp:862-906`).

Ares currently evaluates these rules only for loaded project config in
`crates/ares-core/src/options/validation/loaded/mixed_components.rs:9-135`,
through `loaded_config_errors` (`options/validation/loaded.rs:339-363`) and the
`InvalidValuesInProject` mapping that prints the 238 framing
(`crates/ares-cli/src/failure/mapping.rs:143-155`). CLI overrides bypass that
stage until after the archive loads, so four CLI override keys instead report
the 238 framing text.

The change adds a CLI-config mixed validation pass over the complete print-config
defaults plus `ConfigOverrides` values. It reuses the component, ratio, range
and curve parsers and mirrors the upstream rule ordering, collecting one
message per failing key. `ConfigOverrides::validate_cli_config`
(`options/overrides.rs:113-158`) includes this pass after its existing CLI
checks; first-wins ordering determines the object key. The CLI failure
printer (`crates/ares-cli/src/failure.rs:350-355`) already emits
`Params in command line error: \n<errors>setup params error` and exit 254, so
affected overrides and their combined/vector variants adopt the upstream
message framing before the input archive is opened. Loaded project configs
keep the 238 path unchanged.

## Printer technology source diagnostic

`OrcaSlicer.cpp:479-484` resolves `printer_technology` from a config,
returning `ptUnknown` when missing. The enum is `unsigned char` with
`ptFFF = 0`, `ptSLA = 1`, `ptUnknown = 2`, `ptAny = 3`
(`Config.hpp:227-237`), and stream insertion emits the raw byte. The CLI
value is read from `m_config` at `OrcaSlicer.cpp:1355`. Inside the input-file
loading loop, `OrcaSlicer.cpp:1982-1990` reads the source file value as
`other_printer_technology = get_printer_technology(config)`; when the CLI
value is `ptUnknown` it adopts the source value, and when the two values
differ while the source value is known it prints
`invalid printer_technology <cli byte>, from source file <file>` and returns
`CLI_INVALID_PRINTER_TECH` (249). The path is the resolved CLI input path
(`utils.cpp:1577-1588`).

`sliced_info.upward_machines` is assigned only at `OrcaSlicer.cpp:3005`
(after the BBL `machine_full` fetch and the process-compatibility check), and
`record_exit_reson` (`OrcaSlicer.cpp:535-551`) writes
`upward_compatible_machine` only when that vector is non-empty. Exits before
`:3005`, including the `:1982-1990` input-file technology mismatch, therefore
write an empty upward vector and omit the key from `result.json`. The late
technology check at `OrcaSlicer.cpp:4254-4265` occurs after `:3005`; it keeps
printing the bare `invalid printer_technology ` line and its report keeps the
list when present.

Ares reports `SliceError::InvalidPrinterTechnology` when materializing the
effective project (`project/effective_config.rs:25-32`) and maps it to the
28-byte string `invalid printer_technology \n` with exit 249
(`crates/ares-cli/src/failure/mapping.rs:77-90`). The core slice state
commits the CLI upward report at `project_slice/state.rs:114-118`
(`OrcaSlicer.cpp:3005`), so the late check currently produces the 249 failure
after the upward vector is populated. The CLI options `SLA` and `FFF` are
canonical enum values; only an override-versus-source mismatch must carry a
byte and path.

`CliPresetProject` gains a method that compares the embedded project
settings' known `printer_technology` token with the CLI override token; when
both are known and differ it returns the CLI override enum byte
(`profiles/entry/cli_presets.rs`). A CLI failure helper formats
`invalid printer_technology {byte as char}, from source file {path}\n` using
the existing positional input resolution and returns the unsupported
technology admission error (exit 249) with an empty upward vector. The three
CLI saved-project slice load sites (`slice_plates::run`, `direct_project::run`,
and the `Commands::Slice` 3MF extension route in `main.rs`) call it after
post-process checks and before configuration resolution and core slice state
reaches the upward-report commit. The byte is `\x01` for an SLA override
against an FFF source. Because the check exits before the upward-report
commit, a pre-existing output directory receives a 249 `result.json` whose
bytes equal Native's and omit `upward_compatible_machine`. When no embedded
technology is known, or the late effective configuration is SLA without a
source mismatch, the existing bare diagnostic and late report behavior are
unchanged.

## Scope and deferred behavior

Included: CLI setup mixed validation for override values on all CLI routes
that call `ConfigOverrides::validate_cli_config`, with exit 254 and the
upstream newline framing; the source-file technology diagnostic on saved-3MF
slice routes for CLI enum overrides, including the exact raw byte and resolved
absolute input path; and the matching 249 `result.json` behavior, which omits
`upward_compatible_machine` because the mismatch exits before the upward
report commit.

Not part of this change: lowercase or unknown `--printer-technology` enum
tokens handled by argument parsing rather than setup validation; config-file
and filament-file technology diagnostics (`OrcaSlicer.cpp:2356-2362,2436-2441`);
and mixed gradient curve footer slot preservation.

## Verification

Failing-first CLI parity tests use tracked stock X1C and MK4 projects with an
absent output directory. Mixed override cases compare exit 254, stdout bytes,
stderr bytes against the exact `Params in command line error` body, and an
empty workspace inventory. Technology mismatch cases compare exit 249, stdout,
and exact stderr bytes, asserting the `\x01` byte at offset 27 and the
resolved input path, for both X1C and MK4 inputs. A pre-existing `out/`
directory case compares the complete `result.json` bytes with Native after
normalizing only the wall-clock `prepare_time` and `export_time` fields
(`native_wall_clock::result_comparison_bytes`), on X1C (which omits
`upward_compatible_machine`) and on an MK4 control; the X1C case fails before
the fix. Existing loaded-config mixed component cases and technology admission
tests remain unchanged.
