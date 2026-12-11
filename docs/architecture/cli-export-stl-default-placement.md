# Top-level `--export-stl` default placement

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:1545`: `need_arrange` initialises to `true`; `orients_requirement` starts
  empty (`:1548`).
- `:1926`, `:1978`: non-BBL-3MF loading (plain STL) forces `need_arrange = true`
  again and calls `ensure_on_bed()` (grounding, already reproduced by both
  engines).
- The transform loop (`:4909` ff.) iterates only the given option keys
  (`m_transforms`, from argv order at `:8219`), so an omitted `--arrange` never
  reaches the arrange arm and the `ConfigOptionInt(0)` config defaults
  (`PrintConfig.cpp:12938`, `:12976`) are not consulted for this decision.
- `:5051-5066` (arrange arm): only an explicit `--arrange 0` sets
  `need_arrange = false`; `1` sets it `true`; any other ("auto") value leaves
  the initial `true`.
- `:4973-5002` (orient arm) and `:5275`: omitted/auto orient leaves
  `orients_requirement` empty and therefore does not orient; omitting
  `--orient` already equals `--orient 0` upstream.
- `:5343-5346`: with `need_arrange` set, the models are arranged before any
  action runs.
- `:6398-6404`, `:8332-8365`: the `export_stl` action then bakes the arranged
  instance transform into the exported vertices via `store_stl` (`:8358`).

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level singular arm
  only): an omitted or "auto" `--arrange` maps to the armed placement; an
  explicit `--arrange 0` keeps today's raw grounded export. The CLI adds no
  arrange logic of its own.
- `ares_core::export_stls_arranged` (new core entry beside `export_stls` in
  `crates/ares-core/src/project/export_stl.rs`): loads the same export meshes
  as the raw route, builds the composed project through the slice route's own
  load-settings machinery (`with_load_settings_source` +
  `load_profile_slice` with `Placement::Arrange`, multi-input through
  `Project::from_cli_stl_models`), and reads the arranged instance
  translations from the core arranger (`arrange_cli_stl`). Bed and preset
  inputs come from the loaded presets exactly as on the slice route. The
  arranged-vs-plain translation delta is applied to each mesh's existing
  placement offset, so the existing binary writer and its float behaviour are
  unchanged. A non-translation-only arranged instance is refused loudly.

## Included behavior

- Single-input and multi-input top-level `--export-stl` with omitted or
  auto `--arrange` exports the default-arranged placement, byte-compared
  against Native in both lanes (official and seeded) with explicit
  machine/process/filament presets.
- Explicit `--arrange 0 --orient 0` output is byte-identical to today
  (existing controls unchanged).
- Artifacts are numbered in arranged-model order (upstream
  `export_models` iterates the arranged objects), which may differ from
  argv order for multiple inputs.
- Zero inputs still succeed with no STL files.
- Preset validation keeps its current exit codes and messages and runs
  before the arranged export writes anything.

## Loud refusals (deferred with their upstream lines)

- `--arrange 1` (forced) on this arm stays refused, as today
  (`OrcaSlicer.cpp:5059-5061`).
- `--convert-unit` combined with the default arrange is refused.
  Upstream applies unit conversion as a transform before arrange
  (`OrcaSlicer.cpp:4961` ff.); the combination is deferred.
- `--allow-rotations` / `--align-to-y-axis` combined with the default
  arrange are refused. Upstream forwards them into the arrange params
  (`OrcaSlicer.cpp:5964-5981`); rotation-bearing arrange on this arm is
  deferred rather than silently producing translation-only bytes.
- Non-translation-only arranged instances (a future rotation-bearing
  arrange result) are refused instead of being baked incorrectly.

## Deferred behavior

- The plural `--export-stls` arm and the `slice` subcommand export route
  keep their current placement behaviour.
- Forced orient (`--orient 1`) on this arm beyond the current refusal.
- Arranged export without loaded presets, and round-trip placement for
  non-STL inputs (the singular arm's extension dispatch is unchanged).
