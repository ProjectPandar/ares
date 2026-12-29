# Type 2 priming wipe with one primed tool

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`),
`src/libslic3r/GCode/WipeTower2.cpp:1287-1292`: `WipeTower2::prime` wipes the
last primed tool with `wipe_volumes[tools[idx_tool - 1]][tool]` only when
`idx_tool > 0`; with a single primed tool (`idx_tool == 0`) the wipe volume is
`0`. Commit `888e3151` (v2.5.5 #17565) fixes the out-of-range `tools[-1]`
access and keeps the wipe empty instead of using a locking-diagonal flush
volume.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/prime.rs`:
the last-tool wipe volume is `0.0` when `index == 0`, otherwise
`self.wipe_volumes[tools[index - 1]][tool]`; no out-of-range indexing.

## Verification

`crates/ares-cli/tests/orca_parity/type2_single_tool_priming_wipe.rs`: rewrites
`tests/parity/template-rng/flashforge-04.3mf` to one filament, one nozzle,
type 2, smooth timelapse, `single_extruder_multi_material_priming=1`, and
compares the `; CP PRIMING START`..`; CP PRIMING END` block with official
v2.5.5 for a nonzero diagonal `flush_volumes_matrix` and its zero control.
