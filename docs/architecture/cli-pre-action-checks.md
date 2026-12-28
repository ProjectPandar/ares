# CLI Pre-Action Preparation

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1355-6296`: input admission, custom G-code and preset loading, downward targets, CLI transforms, plate selection, and arrangement complete once before any action runs.
- `OrcaSlicer.cpp:6297-6340`: the action loop executes `--help`, `--info`, `--export-settings`, `--export-stl`, `--export-stls`, `--slice`, and `--export-3mf` in command-line order, using the prepared state.
- Pre-loop refusal order: input files `:1720-2050` (printer technology `:1983-1988`), custom G-code `:2050`, `--load-settings` `:2280-2365`, `--load-filaments` `:2425-2443`, downward check `:4723`, transforms `:4909-5265`, plate number `:5291`, arrangement `:5549,:6030`. Slicing refusals such as `--mtcpp` remain in the action loop.

## Rust Destination Boundary
- `crates/ares-cli/src/dispatch.rs` and `crates/ares-cli/src/dispatch/preflight.rs`: pre-loop failures return before any action output; slice execution keeps in-loop refusals in command-line order while earlier actions still run.
- `crates/ares-cli/src/args/admission.rs` and `crates/ares-cli/src/strict_only.rs`: a project that fails loading reports the load failure before `--help` prints.
- `crates/ares-cli/src/assembly/slice.rs`: the output directory is created only when a plate is actually written.

## Included and Deferred Behavior
- **Included:** pre-loop ordering for the slice 1 conditions across settings, info, and STL actions; native failure order for direct and saved inputs; single-action output parity.
- **Deferred:** plate-scoped slicing of later actions, repetition admission order, manual filament maps, and assembled STL mixed-action export rounding (later slices).
