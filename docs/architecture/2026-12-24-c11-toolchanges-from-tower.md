# C11: `total_toolchanges` prefers the wipe tower count

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Print.cpp:5487,5603` stores
  `m_wipe_tower_data.number_of_toolchanges = wipe_tower.get_number_of_toolchanges()`
  when a wipe tower is generated; without a tower it remains `-1`
  (`Print.hpp:935`).
- `GCode.cpp:3225-3231` `resolve_total_toolchanges` uses the tower's count
  when `>= 0`, otherwise falls back to `total_toolchanges_from_ordering`
  (`:3210-3222`), clamping to non-negative. It feeds both the print
  statistics/comment (`:3244,:4947-4949`) and the `total_toolchanges`
  placeholder (`:3828`).

Included: the initial-filament/placeholder `total_toolchanges` prefers the
generated wipe tower count, falling back to ordering only when no tower data
exists; sequential prints remain 0. Deferred: tower counting itself, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/machine/first_filaments.rs:321-324`
  always uses `ordering.total_toolchanges()` for by-layer prints and ignores
  `schedule.tower`'s `tool_changes` count.
- Expose the wipe-tower `Data::tool_changes` count and use it when a tower
  exists; keep the ordering fallback and the by-object zero.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c11_toolchanges_tower.rs`
slices the tracked `tests/parity/sequential-fan-mover/small-layer-uniform.3mf`
project with `--enable-prime-tower=1` in both lanes and compares complete
G-code and reports against Native. Before this change `total_toolchanges` is 1
instead of 0.
