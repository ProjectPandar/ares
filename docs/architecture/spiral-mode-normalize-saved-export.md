# Normalize on the saved unsliced export route

## Boundary

Upstream: `DynamicPrintConfig::normalize_fdm` (`PrintConfig.cpp:10348-10423`)
has three CLI call sites:

- `OrcaSlicer.cpp:1353` — on `m_extra_config` (CLI override values), not on
  the config the saved export writes;
- `OrcaSlicer.cpp:2260` — inside `load_config_file`, on each
  `--load-settings` / `--load-filaments` file config; the plain saved route
  loads no such files (retained system presets resolve through the preset
  bundle instead);
- `OrcaSlicer.cpp:4226` — on the composed `m_print_config`, the exact map
  `export_project` → `save_to_json` writes. This is the call that reaches the
  saved export, with the default argument `used_filaments = 0`
  (`PrintConfig.hpp:933`).

Measured against Native (both lanes, single targeted in-test edits of a saved
fixture, plain `--export-3mf`): at `used_filaments = 0` the extruder
propagation, the resolution clamp, and the spiral block are all observable in
the written settings; the prime-tower block is gated on
`used_filaments > 0` (`PrintConfig.cpp:10401`) and does not fire. The slice
therefore applies the whole function with `used_filaments = 0`:

- legacy `extruder` key: removed; when non-zero, the six
  `*_filament_id` keys (`sparse_infill`, `outer_wall`, `inner_wall`,
  `internal_solid`, `top_surface`, `bottom_surface`) take its value where
  absent or `0` (`PrintConfig.cpp:10349-10374`);
- spiral block when `spiral_mode` is true: both layer-change retract keys
  forced to all-false at stored length (created at length one when absent),
  `wall_loops = 1`, `alternate_extra_wall = false`, `top_shell_layers = 0`,
  `sparse_infill_density = 0` (`PrintConfig.cpp:10376-10390`);
- `resolution` clamped up to `0.001` (`PrintConfig.cpp:10393-10395`);
- prime-tower block present in the function but inert at
  `used_filaments = 0`.

Ares destination: the raw-map port in
`crates/ares-core/src/project/settings_export.rs` (already used by the
`--export-settings` route), extended to the whole function and shared with
`export_saved` in `crates/ares-core/src/project/export/saved_presets.rs`,
which writes `documents().project_settings_raw` through `write_raw`. The
saved route previously never ran the normalize step on the written raw.

## Included

- The whole `normalize_fdm` at `used_filaments = 0` on the raw map both
  export routes serialize.
- One implementation shared by the saved unsliced export and the
  `--export-settings` route.

## Deferred

- Absent-key system fill and variant layout (separate slices on this stack);
  `model_settings.config` source offsets (already owned by the source-offset
  slice); the single-nozzle gate.
- The typed slicing ports (`normalize_fdm_1`/`_2` split in
  `options/project_fdm_normalization.rs`, and the `SliceOptions` JSON-map
  port) serve other representations and are untouched.

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing the touched keys in
`Metadata/project_settings.config`:

- `tests/parity/sliced-part-source-offsets/four-independent-parts.3mf`
  (present spiral values `['1']` / `['nil']` → `['0']`);
- `tests/parity/sliced-shared-mesh/owner-reuse.3mf` (same pair);
- single targeted in-test edit of the first fixture removing all six spiral
  keys: Native creates them, Ares must match;
- single targeted in-test edit listing `retract_when_changing_layer` (and
  `spiral_mode`, so the saved route's refresh keeps it on) in the dirty
  columns: the normalize rule still wins upstream (no dirty-key exemption
  in `normalize_fdm`), and Ares must match;
- single targeted in-test edit adding `extruder = 2`: the key is removed and
  the six filament-id keys take `2` (support filament untouched);
- single targeted in-test edit setting `resolution = 0.0001`: clamped to
  `0.001`;
- single targeted in-test edit with `enable_prime_tower = 1`: stays enabled
  at `used_filaments = 0`;
- `tests/parity/bbl-layer-object-labels/one-object.3mf` non-spiral control:
  retract keys pass through unchanged (`['1','1']`).
