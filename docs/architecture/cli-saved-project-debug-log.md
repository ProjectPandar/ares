# Saved 3MF project debug log parity

## Upstream behavior

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) writes one
ordered load group for a saved 3MF project at `--debug >= 2`, before place,
arrange and slicing diagnostics:

- Retained preset vendor lookups (`:2806,3184`) and the uptodate variant
  diagnostics (`:3062`).
- Missing system preset files under `<resources>/profiles/BBL/`:
  - `--uptodate` without a replacement machine/process/filament path uses the
    2.5.5 `:2669` machine, `:2710` process, and one `:2781` per saved filament
    (the package started at 2.5.0 `:2631/:2672/:2743`).
  - The normal and explicit-replacement path uses `:2826` machine and `:2850`
    process. All paths stay under `BBL/`, including Creality projects.
- Palette and flush-matrix warnings (`:3850-4032`): `only N filament colour,
  finally set disable_wipe_tower_after_mapping to true` (`:3891`),
  `filament colors count is 0 in projects` (`:4026`) or `no filament colors
  found in projects` (`:4031`). `--filament-colour`, palette growth, nozzle
  count change, volume-type change and an absent matrix select the rebuild
  branch.
- `skip_modified_gcodes: remove custom gcodes <extra> in plate <plate>`
  (`:4128`) for each custom event removed by `--skip-modified-gcodes`.
- Invalid `filament_self_index` regeneration (`:3535`), shorter
  `wipe_tower_x`/`wipe_tower_y` entry reuse (`:4578`), spiral
  by-object duplicate skipping (`:5319`), and `--load-slicedata` with a
  shrunk bed (`:6322`).
- Missing/out-of-range `filament_options_with_variant` columns
  (`PrintConfig.cpp:11839/11846`): the first block is emitted by `Print::apply`
  while materializing filament variants; the second by the map write-back in
  `tool_ordering/recommend/group_pass.rs` (only when a grouping result is
  written back). Static `FullPrintConfig` members (`full_config_default`)
  always exist and use the CLI-resized default width; present-but-empty
  vectors receive one registered default per filament before gathering.
- Nozzle-group diagnostics: `Failed to build nozzle group result from filament
  nozzle map!` from the manual grouping pass (`ToolOrdering.cpp:1776-1793`)
  and one `get_config_index, Line 5134/5168: could not found
  group_nozzle_info ...` per filament per slice, collected in the writer state
  and returned with its diagnostics.
- The one-loaded-filament mapping warnings (`:4316-4342`): smooth timelapse
  `4320: disable_wipe_tower_after_mapping: set back to false due to smooth
  timelapse!` or the `4325: ... disable prime tower for only one filament!`
  branch.
- The BBL printable-size reduction warning (`:4414-4424`), then one
  compatibility nozzle-fallback record per saved plate
  (`PartPlate.cpp:8537-8633`, `MultiNozzleUtils.cpp:913-914`), then the
  wiped-tower relocation warning (`:6501`) when slice tower fitting moves a
  saved position that no longer fits.

The same order applies to slice, repeat, arrange, info, settings export,
STL export, and 3MF export routes. A later positional input clears the BBL
flag (`:1740`) so followed inputs skip the BBL preset-miss records and the
retained refresh; the mapping wrapping check reads the merged raw/CLI values
and honours the pre-2.2 BBL wrapping reset (`:1792,4288`). Variant-column
warnings are emitted where applying a plate resolves filament variants, not
on load-only or refusal routes that never reach apply. `--debug 0` suppresses warnings;
`--debug 1` keeps errors; `--logfile` redirects the same records.

## Rust boundary

Archive access, project state and warning predicates remain in `ares-core`:

- `crates/ares-core/src/options/flush_matrix/palette.rs` has one palette
  base/plan shared by `prepare`, `prepare_palette`, and the saved-project
  diagnostics query, so palette growth and the matrix rebuild condition cannot
  drift. It emits typed `SavedProjectDiagnostic` palette events.
- `crates/ares-core/src/project/domain/saved_load.rs` holds one
  `SavedLoadState` (clone/default) and one load-event assembly used by both
  the composed project and `LoadedProfileProject` refusal routes.
- `crates/ares-core/src/options/project_variants.rs` emits the first
  `PrintConfig.cpp:11839/11846` block from the applied filament variant
  resolution and carries the write-back block in `ProjectConfigViews`; the
  grouping pass drains it into its result. There is no load-group variant list
  or export-route filter.
- `Plan`/`Result`/writer diagnostics stay value fields: `PassResult` and
  `ToolOrdering` carry grouping diagnostics, and `EmitState` collects the
  reported nozzle-group filaments and returns events with `StreamedGCode`.
- `crates/ares-core/src/project/domain/profile_input/mapped_prime_tower.rs`
  computes the mapping decision once and returns a `MappingOutcome` used both
  for `enable_prime_tower` bookkeeping and the `:3891/:4320/:4325` events.
- `crates/ares-core/src/project/domain.rs` stores the cloneable
  `SavedLoadState`; the prefix is produced during preset composition
  (`profile_input/three_mf.rs`, `profiles/project_refresh.rs`) and the
  remaining fields by the existing recenter/custom-gcode/plate loaders.
  Bed reduction is carried only as the ordered `BedReduction` event. The
  browser and ordinary CLI paths keep the dynamic `contains_totally`
  containment; for CLI assembled projects `assemble_loaded_archive` captures
  the pre-assemble containment of `(0, 0)` per plate (next to
  `cli_assembled_plate_entries`) and `Towers` uses that state only while
  reproducing `PartPlate::contain_instance_totally` after assembly.
- `crates/ares-core/src/project_slice/` flushes the ordered pending events
  through the existing `SlicerContext::saved_project_diagnostic` callback once,
  after project load and before arrange/slicing work. `ares-core` never opens
  or writes a log file.
- `crates/ares-core/src/project/upward_machine.rs` keeps the original system
  machine/process/filament names and is cloned by the CLI refresh adapter.

The CLI owns messages and the existing `DiagnosticLog` sink:

- `crates/ares-cli/src/diagnostics/saved.rs` renders all typed
  `SavedProjectDiagnostic` variants and the resolved `BBL/{machine,process,
  filament}_full` missing-file records for the uptodate or normal branch.
- `crates/ares-cli/src/diagnostics/vendor.rs` performs vendor lookups and
  emits the uptodate resource records before preset misses and the normal
  resource records after them.
- Every saved-project route shares the same typed event order: slice/arrange
  routes through the core callback, `--info`/inspect through
  `native_refresh/saved.rs`, `--export-stl(s)` through
  `export_stl/saved.rs`, `--export-settings` through `settings_export.rs`, and
  `--export-3mf` through the unsliced/sliced export adapters. Invalid-plate and
  repetition-refusal paths emit the static load group before their refusal.

## Warning audit

`OrcaSlicer.cpp` contains 153 warning/error/fatal records; the full table
(line, text, condition, CLI reachability and Ares coverage) is maintained in
the TODO 585 review request. Reachable saved-project records are emitted
through the paths above. Graphics-environment records (`error_code 65542 ...
EGL`, `Failed to create OpenGL 3.3 compatibility context`,
`Failed to create GLFW window`, `OpenGL context unavailable`) are not ported;
Native crash runs are not emulated. STL/OBJ/STEP/AMF input-only and
preset-only records are listed in the table for separate decisions.

## Included and deferred

Included: all saved-project routes with `--debug 0/1/2`, `--logfile`, normal,
`--uptodate`, explicit preset replacement, `--filament-colour`, smooth
timelapse mapping, `--skip-modified-gcodes`, multi-filament and BBL projects,
multi-plate nozzle fallback counts, and exact line order against Native.

Deferred: `--debug 3..5` trace records; per-plate nozzle/filament XML tag
reconstruction for sliced archives where the fallback is not taken; internal
C++ thread timing/address details; graphics/thumbnail records; non-3MF input
and preset-only records listed in the audit table.
