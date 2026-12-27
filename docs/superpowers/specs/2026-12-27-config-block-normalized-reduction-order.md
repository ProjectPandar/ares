# Config Block Normalized Values Keep Resolved Reductions

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintApply.cpp:1364-1369`: `Print::apply` first
  calls `new_full_config.normalize_fdm_1()` and `normalize_fdm_2(...)`.
- `OrcaSlicer/src/libslic3r/PrintApply.cpp:1421-1456`: the printer and
  filament variant materialization runs after normalization and reduces
  per-extruder / per-filament vectors to the active resolved layout.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8338-8351`: the config block serializes
  that reduced applied config; printing raw normalized vectors instead loses
  the reduction (for example `retract_when_changing_layer` and
  `filament_retract_when_changing_layer` under spiral mode with by-object
  ordering).

## Rust Destination Boundary

- `crates/ares-core/src/options/config_export/writer.rs` (`write_config_block`):
  keep every resolved `entries` entry in the config block. Use a normalized
  clone of the raw settings only for key presence and for keys absent from the
  resolved entries, so raw pre-reduction vectors never replace reduced
  resolved entries.
- `crates/ares-core/src/project/effective_config/phases.rs`: after
  `normalize_fdm_1`, lay out the materialized
  `filament_retract_when_changing_layer` vector across
  `filament_self_index` before variant materialization reduces it, matching
  `PrintConfig.cpp:11402-11457` and the normalize-before-reduce order above.
- `crates/ares-core/src/project/plate_config.rs` and `plate_selection.rs`:
  mirror a plate's own `spiral_mode` metadata into the project settings raw
  value so plate-only spiral mode materializes the same key as project mode.

## Included and Deferred Behavior

- **Included**:
  - Saved projects with spiral mode set globally or only on the plate keep
    Native's reduced `retract_when_changing_layer` and
    `filament_retract_when_changing_layer` values in the G-code config block.
- **Deferred**:
  - Unchanged unrelated config block keys keep the resolved serialization.
- **Compatibility Shells**:
  - None.
