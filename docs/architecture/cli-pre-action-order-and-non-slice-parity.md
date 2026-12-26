# CLI Pre-Action Order, Non-Slice Bed-Reduction Log, and Mesh `--export-settings`

This slice ports three upstream CLI behaviors from `OrcaSlicer/src/OrcaSlicer.cpp`
(`CLI::run`) that execute before or inside the action loop so Ares matches
Native across all non-slice and combined-action CLI paths.

## Upstream Source Boundary

1. **Preset validation before `--info` in `--info --slice` runs**
   (`OrcaSlicer/src/OrcaSlicer.cpp:2280-3004,3529-3848,6335-6340`):
   - `CLI::run` loads and validates all `--load-settings` and `--load-filaments`
     presets (`ProcessNotCompatible`, `NewMachineNotSupported`,
     `MixedFilamentInvalid`, etc.) before entering the action loop.
   - Only after preset admission succeeds does the action loop execute `--info`
     (`ModelObject::print_info`, `:6335-6340`).
   - When preset validation fails (`239`, `240`, `251`), stdout contains no
     `--info` output even when `--info` appeared before `--slice 0` on the
     command line.

2. **Bed-reduction `00000.log` diagnostic on non-slice actions**
   (`OrcaSlicer/src/OrcaSlicer.cpp:4414-4425`):
   - When a saved BBL-family 3MF is recentered onto a smaller printable volume
     (`old_printable_width > current_printable_width`, depth, or height),
     `CLI::run` emits:
     `old printable size {ox, oy, oz} is larger than new printable size {nx, ny, nz}, the object size should be limited`
     via `BOOST_LOG_TRIVIAL(error)` before the action loop begins.
   - Because this check precedes the action loop, every action (`--info`,
     `--inspect-mesh`, `--export-stl`, `--export-settings`) produces the same
     `00000.log` entry as `--slice` and `--export-3mf`, at most once per
     invocation and only after `validate_loaded_config` (`:4276-4284`) succeeds.

3. **`--export-settings` across non-STL mesh inputs (`.obj`, `.stl` + `.obj`, `.amf`, `.drc`)**
   (`OrcaSlicer/src/OrcaSlicer.cpp:1724-2002,2280-3004,6326-6334`):
   - `CLI::run` admits any supported positional mesh model, runs preset loading
     and compatibility validation (`:2280-3004`), and serializes `m_print_config`
     at `:6326-6334` regardless of whether the loaded models are `.stl`, `.obj`,
     `.amf`, `.drc`, or mixed multi-input meshes.

## Rust Destination Boundary

- `crates/ares-cli/src/direct_stl.rs`:
  - Defer emitting `--info` (and `help_between_info_and_slice`) until after
    preset loading, compatibility validation, and slicing succeed.
  - Route non-empty `models` (`Obj`, `Amf`, `Drc`, or mixed `Stl` + `Obj`) into
    `ares_core::export_cli_models_settings` for `--export-settings`.
- `crates/ares-cli/src/direct_stl/export_settings.rs`,
  `crates/ares-cli/src/direct_stl/inputs.rs`,
  `crates/ares-core/src/profiles/entry/load_settings.rs`,
  `crates/ares-core/src/lib.rs`:
  - Admit supported mesh/archive inputs for `--export-settings`, enable
    `model_loading` when `--export-settings` is requested, and expose
    `export_cli_models_settings(&[CliModel], &str, LoadSettingsRequest<'_>)`
    using the existing `ProjectInput::Model` composition path.
- `crates/ares-core/src/project/domain.rs`,
  `crates/ares-core/src/profiles/entry/cli_presets/export.rs`,
  `crates/ares-cli/src/diagnostics.rs`,
  `crates/ares-cli/src/diagnostics/refresh.rs`,
  `crates/ares-cli/src/inspect_load.rs`,
  `crates/ares-cli/src/cli_info.rs`,
  `crates/ares-cli/src/export_stl/saved.rs`,
  `crates/ares-cli/src/settings_export.rs`:
  - Expose `Project::take_pending_bed_reduction`, propagate pending bed
    reduction from `export_settings_with_load_settings` and
    `export_settings_with_refresh` after `validate_loaded_config` passes, and
    log once per CLI invocation through `DiagnosticLog::bed_reduction`.

## Included vs Deferred Behavior

- **Included**:
  - `--info --slice 0` preset-failure stdout parity on STL, OBJ, and
    saved-3MF + STL multi-input runs.
  - Bed-reduction `00000.log` diagnostic on `--info`, `--inspect-mesh`,
    `--export-stl`, `--export-settings`, and combined non-slice actions.
  - `--export-settings` on `.obj`, mixed `.stl` + `.obj`, `.amf`, and `.drc`
    inputs (both passing and failing preset compatibility/filament validation).
- **Deferred / owned elsewhere**:
  - Saved-3MF single-input `--info --slice 0` stdout parity (already landed in
    W41 TODO 447).
  - `--repetitions` unconditional parsing/admission (already landed in W41 TODO
    454S1).
  - Retained system defaults on `BB1` multi-input runs (owned by W41 TODO
    454S2).
  - Plain 3MF `--uptodate` filament vector expansion (owned by W37 TODO 450 P5)
    and filament overlay residuals (owned by W44 `t431-t432` / W41 `todo445`).
