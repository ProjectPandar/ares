# Clearing the saved filament switch flags on CLI project load

Upstream `OrcaSlicer/src/OrcaSlicer.cpp:1344-1350` defaults `has_filament_switcher` and
`enable_filament_dynamic_map` to false at headless project load unless the key is already present
in `m_extra_config` (the command-line config), then applies `m_extra_config` to the project
config (`OrcaSlicer.cpp:1352`). The comment there states the reason: both flags are live-device
state with no meaning in headless slicing, so an old 3MF that stored them enabled still slices
without the switch behaviour.

A project saved while a ready Filament Track Switch is connected stores both keys as `1`
(device sync `Plater.cpp:2509-2514`; save `Plater.cpp:20471,20638` →
`bbs_3mf.cpp:8199-8204`). On this base the direct CLI route
(`ares --slice <plate> <project>.3mf`, `crates/ares-cli/src/direct_project.rs`) keeps the saved
values: slicing a saved `has_filament_switcher = 1` or `enable_filament_dynamic_map = 1` H2C
project reaches the automatic grouping guard
(`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context.rs:90-91`)
and is refused, and where slicing proceeds the saved `1` is printed into the config block.

Destination boundary: the override set built for the direct saved-project route in
`crates/ares-cli/src/preset_sources.rs` (`take_cli_config_overrides`), handed to
`slice_plates::run` and to `CliProjectSliceRequest` for a selected plate. The destination is the
CLI adapter, not core project loading: core loading must keep honouring the saved value, because
the accepted Type1 switcher parity cases slice saved switcher projects through the core API.

## Explicit values

"Explicitly given" means the key is already present in the override set handed to core.

- On the direct route no accepted spelling names either key today. The generated print-option
  spellings `--has-filament-switcher` and `--enable-filament-dynamic-map`
  (`crates/ares-cli/src/args/print_options.rs:19-80`, from
  `option_cli_spellings` in `crates/ares-core/src/options/registry.rs:178`) are only admitted for
  a single loaded STL (`supports_single_loaded_stl_slice`); a saved 3MF is refused at
  `print_options.rs:198-205`, and a top-level `--has-filament-switcher` is an unknown argument.
- A saved-route print-option admission exists on another branch (`e6baf15538`, not on this base).
  This slice does not depend on it. Guarding on key presence keeps the two composable: once that
  admission lands, a value given through it is present in the override set and wins.
- The `slice` subcommand route (`SliceArgs::overrides`, `crates/ares-cli/src/args.rs:300-303`,
  applied in `run_slice`, `crates/ares-cli/src/main.rs:125-131`) already accepts
  `--overrides '{"has_filament_switcher":"1"}'`; measured on this base, a saved switcher project
  sliced that way still prints `; has_filament_switcher = 1`. That route and the core API route
  are outside this slice and unchanged, which keeps the `type1_petg_switcher` parity cases
  (Native explicit `--has-filament-switcher=1` + core slice of the saved projects) unchanged.
- No new top-level CLI flag is added in this slice.

## Included behaviour

For the direct saved-project slice routes (`--slice 0` and `--slice <n>`, `n >= 1`), insert
`has_filament_switcher = 0` and `enable_filament_dynamic_map = 0` into the route's override set
when the key is not already present, before the overrides reach core. Upstream applies the same
default before any slicing, with no plate condition (`OrcaSlicer.cpp:1344-1350`); measured on
this base, `--slice 0` on the saved copies below is refused the same way (`two-heads`, exit 1)
and prints the saved `1` where it slices (`right-tpu`), while Native slices both copies with
the flags printed `0`. On this base the keys are never present there, so the clear is
unconditional on these routes; the presence guard only keeps the future admission composable.
This covers the replacement-preset path on the same routes (`--load-settings` /
`--load-filaments` for a selected plate, and the `--slice 0` preparation in `slice_plates::run`),
which share the same override set.

## Deferred

- The GUI clear on project open (`Plater.cpp:8952-8958`) — the browser route is a separate slice.
- The `slice` subcommand and core API routes. The direct route without `--slice` (export and
  inspection actions) is also unchanged: nothing is sliced there.
- Live device sync, which is the only upstream source that legitimately sets the flags true.
- The two config comment lines below are present in both outputs under the parity environment;
  outside it, a plain `ares --slice` build omits them while Native prints them (exact list):
  `; compatible_process_expression_group = ;` and
  `; pellet_flow_coefficient = 0.4157,0.4157`.
- Pre-existing two-heads G-code differences unrelated to these flags (wipe-tower travel heights,
  `M73` progress line ordering, `Z` lift ordering, one-coordinate rounding). The tests below
  never compare across them directly; they compare difference sets.

## Tests

New parity module `cli_switcher_flags` registered from `gcode_regression_cases` (the frozen root
file is untouched). Cases run in both lanes against runtime-edited copies of
`tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf` and `h2c-0.8-right-tpu.3mf` with one key set
to `1`, sliced with the direct binary route (`--slice 1`, and `--slice 0` in the slice-zero
cases) for Ares and `NativeCase::slice_live` for Native. For each fixture, each key, and each
route variant:

1. Ares on the edited copy slices successfully (today the two-heads cases exit with
   "unsupported automatic filament grouping context") and prints
   `; has_filament_switcher = 0` and `; enable_filament_dynamic_map = 0`.
2. Ares on the edited copy is byte-identical to Ares on the unedited copy.
3. Native on the edited copy equals Native on the unedited copy once the
   `; generated by OrcaSlicer` line is dropped.
4. The dropped-generator line difference between Native and Ares is the same ordered list for
   the edited copy as for the unedited copy, in both directions (Ares-only lines and Native-only
   lines). For the right-tpu fixture both lists are empty under the parity environment.

The `type1_petg_switcher` cases are re-run unchanged in both lanes as the control.
