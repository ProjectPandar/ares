# CLI flush multiplier override after flush matrix rebuild

## Scope

TODO 254: on a Bambu Lab H2D project with a saved scalar-sized
`nozzle_volume_type` (`["Standard"]`) or a missing saved
`flush_volumes_matrix`, `--flush-multiplier 0.45` leaves the Ares footer as
`; flush_multiplier = 0.45,1`, while Native writes `; flush_multiplier = 0.45`.
This note records the upstream ordering and the Ares boundary; Native behavior
is stable and defined, so this is a spec note rather than a crash ARD.

## Upstream behavior

- `src/OrcaSlicer.cpp:3865-3866`: the flush rebuild runs when the filament
  palette grew, a CLI filament colour was selected, the saved
  `flush_volumes_matrix` is missing, the extruder count changed, or the nozzle
  volume type vector changed.
- `src/OrcaSlicer.cpp:3944-3949`: the rebuild resizes
  `flush_volumes_matrix` to `filament_count^2 * new_extruder_count` and resizes
  `flush_multiplier` to `new_extruder_count` (default `1`).
- `src/OrcaSlicer.cpp:4168`: `m_print_config.apply(m_extra_config, true)` applies
  the command-line overrides **after** the rebuild. A scalar CLI
  `--flush-multiplier 0.45` therefore remains the one-element vector `[0.45]`
  even on a two-nozzle H2D.
- `src/libslic3r/GCode.cpp:8275-8296`: when the matrix size does not match the
  one-filament scaling shape, the one-filament exception leaves the matrix
  unchanged, and the footer serializes the applied `flush_multiplier` vector
  as-is (`0.45`, not `0.45,1`).

## Ares boundary and fix

Ares materializes CLI overrides into both the raw project settings and the typed
`ProjectSettings` during project load (`project/load/settings.rs`
`resolve_parts`, using `materialize_with_overrides`). The typed settings
therefore carry `flush_multiplier = [0.45]` before
`options/flush_matrix/preparation.rs::prepare` calls `rebuild_matrix`.

`rebuild_matrix` unconditionally resized
`settings.project.print.flush_multiplier` to the nozzle count, extending the
already-applied CLI scalar to `[0.45, 1]`. To match the upstream order, the
rebuild must not append per-nozzle defaults over a present CLI
`flush_multiplier` override; the override materialized into the typed settings
is the value Native would apply at `OrcaSlicer.cpp:4168`. The fix keeps the
resize for projects without a CLI multiplier override and leaves matrix override
handling to the separate short-matrix change.

## Test fixture

`tests/parity/flush-multiplier-cli-override/h2d-single-pla-missing-matrix.3mf`
is derived from the H2D witness project with `nozzle_volume_type` padded to two
`Standard` entries and the saved `flush_volumes_matrix` omitted. The missing
matrix triggers the rebuild in both engines, the two-entry volume type avoids
the Native-only diagnostic produced by a one-entry vector, and the resulting
`00000.log` is byte-identical while the footer reproduces the `0.45,1` vs
`0.45` divergence until this fix is applied.
