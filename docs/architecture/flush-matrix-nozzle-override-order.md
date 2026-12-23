# CLI flush matrix nozzle-count override ordering

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:1824-1841` records the embedded project's
  `current_extruder_count` from `nozzle_diameter` and the embedded
  `current_nozzle_volume_type` before loaded presets and CLI extras.
- `src/OrcaSlicer.cpp:3336-3341` records `new_extruder_count` from
  `m_print_config.nozzle_diameter` after loaded preset configs merge and
  before `m_print_config.apply(m_extra_config, true)` (`:4168`).
- `src/OrcaSlicer.cpp:3417-3437` builds `new_nozzle_volume_type`: the CLI
  `nozzle_volume_type` extra when present, otherwise `Standard` resized to
  `new_extruder_count`.
- `src/OrcaSlicer.cpp:3851-3867` triggers the flush-matrix rebuild only for
  a grown/overridden colour palette, a missing matrix, a
  `current_extruder_count != new_extruder_count` change, or a
  `new_nozzle_volume_type != current_nozzle_volume_type` change.
- `src/OrcaSlicer.cpp:3944-3951` resizes the matrix and multipliers from
  `new_extruder_count`, and `:3991` computes one matrix block per
  `new_extruder_count` nozzle.
- The merged config is applied to extras only at `:4168`, so
  `--nozzle-diameter` alone changes the typed nozzle list after the matrix
  decision and never resizes the saved matrix. A saved one-nozzle project
  sliced with `--nozzle-diameter 0.4,0.4` keeps a one-entry
  `flush_volumes_matrix` while reporting two `nozzle_diameter` values.

## Rust destination boundary

- `crates/ares-core/src/options/flush_matrix/context.rs`: `PreparationContext`
  captures an optional pre-override loaded nozzle count
  (`bind_loaded_nozzle_count`) beside the existing embedded
  `current_nozzle_count` and `current_volume_types`.
- `crates/ares-core/src/options/flush_matrix/preparation.rs::rebuild_matrix`
  sizes `new_types`, the matrix, multipliers and per-nozzle datasets from the
  pre-override count, and uses it for the count-change and malformed-matrix
  triggers.
- The same pre-override count reaches the other `OrcaSlicer.cpp:6579,6644,
  6724-6766,6843-6858,6977-6984,7123` readers: `ResolvedProjectConfig` carries
  `new_extruder_count`, automatic maps reset to one head from that count,
  manual map admission and volume-map synthesis in `state.rs`/
  `manual_filament.rs`/`plate_config.rs` use it, and the sliced archive's
  plate-map write gate uses it.
- `state/manual_filament.rs` mirrors the `6631-6661,6738-6766` extruder-area
  restriction: head polygons are translated to the plate origin, only
  printable instances with `pvs == Inside` (skipped instances are excluded)
  are considered, a single-filament object is expanded through
  `filament_mixed_components` for the per-head unprintable sets while the
  single-colour test still uses the unexpanded ids, and auto modes reject the
  intersection of all heads that lack a restriction with `-66` before
  slicing.
- Where official Native v2.5.0 segfaults on a one-nozzle preset with
  `--nozzle-diameter 0.4,0.4` (STL load-settings or saved replacement-printer
  slice), Ares continues with the pre-override matrix/nozzle-view and succeeds;
  the committed Native-backed cases use two-nozzle loaded presets for a
  clean Native comparison.
- Callers bind the merged pre-override raw config immediately before CLI
  overrides apply: `with_3mf_profiles`, `stl_settings::compose`,
  `ProjectPresetRefresh::apply_to_project`, saved CLI bytes' embedded and
  direct-catalog config application, and saved-settings export. Contexts
  without a bound merged view retain the existing typed nozzle-count
  fallback. Helpers split to keep touched modules under 400 lines:
  `project_slice/profile_project.rs`, `project_slice/source/input.rs`,
  `profiles/entry/load_settings/compose.rs`, and `effective_config.rs`.

## Included / deferred

Included: `--nozzle-diameter` extruder-count override ordering for the flush
matrix rebuild decision and its new-nozzle sizing; existing
`nozzle_volume_type` matching/changing rebuild behavior, colour-palette
growth and flush-volume CLI override paths stay unchanged.

Deferred: upstream's variant-index recomputation (`:3389-3409`) outside the
flush matrix, and GUI plater selection refresh paths that do not capture a
pre-override loaded config.

## Verification

Native-backed cases compare exit code, stdout, stderr, inventory,
`result.json` and complete generator-normalized G-code (plus exported
settings/archive settings where applicable):

- `k1_nozzle_diameter_override_preserves_saved_flush_matrix`:
  `k1-single-pla.3mf` + `--nozzle-diameter 0.4,0.4` keeps one matrix entry.
- `h2d_nozzle_diameter_fewer_nozzles_matches_native_refusal`: H2D two-nozzle
  project + `--nozzle-diameter 0.4` refusal parity.
- `k1_two_nozzles_with_nozzle_volume_type_matches_native`: k1 two-nozzle
  override with explicit `--nozzle-volume-type Standard,Standard`.
- `k1_head1_only_manual_map_with_nozzle_override_matches_native`: saved
  single-nozzle project with `filament_printable = 1`, manual map 2 and the
  two-nozzle override; pre-fix Ares rejected `-68`, Native resets the map and
  succeeds.
- `x2d_fewer_nozzles_manual_map_refusal_matches_native`: two-nozzle X2D
  project with `--nozzle-diameter 0.4` and manual map; pre-fix Ares succeeded
  while Native rejects `-66` for the object outside the mapped head's
  `extruder_printable_area`.
- `cli_nozzle_override_cases`: STL `--load-settings`/`--load-filaments` with
  `--nozzle-diameter 0.4,0.4` sliced and `--export-settings`, and saved
  project with replacement printer in `--load-settings` plus that override.
- `nozzle_diameter_override_keeps_project_settings_map_shape`:
  `--slice 1 --export-3mf out.3mf --nozzle-diameter 0.4,0.4` compares archive
  `Metadata/project_settings.config`.

Existing `cli_nozzle_volume_type`, `flush_volumes_matrix_cli_override`,
`flush_multiplier_cli_override` and expanded reader cases stay green.
