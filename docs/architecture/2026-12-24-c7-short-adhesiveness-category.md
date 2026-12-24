# C7: short `filament_adhesiveness_category` list

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Config.hpp:676-680` `ConfigOptionVector::get_at(i)` returns
  `values.front()` when `i >= values.size()` (no out-of-bounds read).
  `WipeTower.cpp:2093` uses `get_at(idx)` for `m_filpar[idx].category`, so a
  missing filament entry inherits the first filament's category.
- `src/libslic3r/Print.cpp:5447-5452` copies the actual category vector into
  `WipeTower::set_filament_categories`. `WipeTower.cpp:4481-4486`
  `get_filament_category(filament_id)` returns `0` when `filament_id` is beyond
  that vector; this is used for block generation/lookups
  (`WipeTower.cpp:3426-3457,4570-4592,4880-4897`).

Included: short-list category semantics for the wipe tower: `Plan::categories`
(block/category lookups) returns 0 for out-of-range filament indices while the
per-filament `Filament::category` keeps `get_at`'s first-entry fallback. The
upstream paths are all defined without UB.

Deferred: tower geometry/planning changes, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/plan.rs`
  filled `Plan::categories` for `0..count` with `at(&category, i)`, clamping
  to the first entry. Keep `Plan::categories` as `get_filament_category`
  (present entries, `0` past the vector length) and add
  `filament_categories` with the first-entry fallback for the
  `m_filpar[idx].category` paths (`calc_block_infill_gap`, `record_nozzle_depth`,
  `purge_gap`/`nozzle_gap`, contact block lookup, layer wall comparison, and
  wall skip-point depths).
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/filament.rs:89`
  already uses `at(...)` for `Filament::category`, matching `get_at`.
- Other `filament_adhesiveness_category` readers (footprint estimate `int_at`)
  already use the first-entry fallback.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c7_adhesiveness_category.rs`
slices the tracked `tests/parity/type1-finish-result-merge/smooth.3mf` project
with `--filament-adhesiveness-category=300` in both lanes and compares complete
G-code and reports against Native. Before this change the category plan differs
and the tower output differs from Native.
