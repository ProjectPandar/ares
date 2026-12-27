# CLI print options on every input and action route

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `OrcaSlicer.cpp:6297` onward (`read_cli`) recognizes every print-option
  flag independently of the positional model files. `m_extra_config` keeps
  all typed print options while `m_config` keeps the keys typed by the user;
  there is no STL-only, single-input, arrange, or action-shape admission rule.
- `OrcaSlicer.cpp:1724-2002` loads the positional inputs (OBJ, AMF, DRC, STL,
  plain or saved 3MF, and mixed combinations) and the preset files before
  action dispatch.
- `OrcaSlicer.cpp:4157-4223` records changed CLI keys in
  `different_settings_to_system`, then applies `m_extra_config` after the
  loaded presets and after region composition. `:4254-4256` fills omitted
  keys from the static `FullPrintConfig` defaults afterwards.
- `OrcaSlicer.cpp:6326-6441` dispatches `--export-settings`, `--info`,
  `--export-stl`/`--export-stls`, `--export-3mf`, and `--slice` from that same
  merged configuration, including `--slice 0 --arrange 1` and positional
  `--assemble --slice 0`. Multiple saved 3MF inputs follow their existing
  native input-order/exit behavior (including exit 252 where applicable).
- Known upstream limits outside this slice: AMF with `--assemble` crashes in
  the original; STEP cannot be read from the command line.

## Ares boundary

- `crates/ares-cli/src/args/print_options.rs` (`resolve`, `command`)
- `crates/ares-cli/src/args/print_options/routes.rs`
- Every action route consuming `DirectSliceArgs::print_overrides` or
  `take_cli_config_overrides`:
  `direct_stl.rs`, `direct_project.rs`, `export_3mf.rs` and
  `export_3mf/{stl,models,plain,assemble,saved}.rs`, `export_stl.rs` and
  `export_stl/routes.rs`, `settings_export.rs`, `cli_info.rs`,
  `inspect_load.rs`, `dispatch.rs`, and `assembly/{slice,actions,export_3mf}.rs`.

## Included behaviour

- Remove the input/action admission gate from `print_options::resolve`:
  typed print options are accepted for every input shape and action route,
  with or without loaded presets. The old
  `print options require one STL ...` conflict no longer exists.
- The owned integer-vector collection (`--filament-map`,
  `--filament-nozzle-map`, `--filament-volume-map`) and
  `--nozzle-volume-type` flattening apply on every route, not only the old
  `direct_print` subset.
- Print-option values reach every route's existing override consumer and
  are applied after loaded presets: slicing (STL, OBJ, AMF, DRC, plain 3MF,
  saved 3MF, mixed inputs, arranged inputs, and `--assemble --slice 0`),
  `--slice 0 --export-3mf`, unsliced `--export-3mf`, `--export-settings`,
  `--export-stl`/`--export-stls`, `--info`, `--inspect-mesh`,
  `--inspect-paint`, and saved-project settings/3MF routes.
- Preserve existing non-print-option routing, transform/arrange behavior,
  and known refusals.
- STEP inputs no longer hit the old exit-2 print-option admission error:
  `--export-3mf`, `--export-settings`, `--export-stl`, and `--info` reach
  the original's exit-250 unknown-format refusal, while Ares' CAD slicing,
  arrange, and assemble routes pass the options through to the slicer.

## Deferred

- AMF `--assemble` (upstream crash) and STEP positional input (upstream
  cannot read it) remain outside the matrix.
- No change to option parsing semantics, value validation, preset loading
  order, or `different_settings_to_system` column ownership.

## Failure modes

- Keeping the STL-only gate rejects print options on OBJ, AMF, DRC, mixed
  inputs, saved 3MF combinations, and non-slice actions with exit 2 before
  the original's input/preset stages run.
- Only widening admission without removing the `direct_print` guard for
  integer vectors or `nozzle_volume_type` drops or misparses those overrides
  on non-STL routes.
- Passing overrides to slicing but not to settings/model/3MF exports leaves
  exported configuration or files at preset/default values.
- Applying overrides before loaded presets lets preset values overwrite the
  command line instead of the original's post-preset merge.
