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

Native-backed test `k1_nozzle_diameter_override_preserves_saved_flush_matrix`
in `crates/ares-cli/tests/orca_parity/flush_volumes_matrix_cli_override.rs`
slices `k1-single-pla.3mf` with `--nozzle-diameter 0.4,0.4` and compares
exit code, stdout, stderr, inventory, diagnostic log, `result.json` and
complete generator-normalized G-code. Native keeps `flush_volumes_matrix = 0`
while the pre-fix Ares footer has `flush_volumes_matrix = 0,0`. Existing
`cli_nozzle_volume_type` and `flush_volumes_matrix_cli_override` tests stay
green.
