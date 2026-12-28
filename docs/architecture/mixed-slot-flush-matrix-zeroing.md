# Mixed-Slot Flush-Matrix Zeroing During CLI Reconstruction

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:3982-4021`: during CLI flush-matrix reconstruction
  (`:3865-4023`), OrcaSlicer reads `filament_is_mixed` from `m_extra_config`
  first and falls back to `m_print_config` only when `m_extra_config` does not
  carry the option (`:3984-3986`).
- `is_mixed_slot(idx)` (`:3987-3989`) checks
  `is_mixed_opt && idx < is_mixed_opt->values.size() && is_mixed_opt->values[idx]`:
  indices beyond the stored vector length evaluate to `false` (no repeating
  `get_at`).
- In the per-nozzle matrix fill loop (`:3991-4021`), every cell where
  `from_idx == to_idx || is_mixed_slot(from_idx) || is_mixed_slot(to_idx)` is
  set to `0.f` (`:4000-4001`) before checking `is_to_support` (`230`) or
  invoking `FlushVolCalculator` (`:4004-4016`).
- `filament_is_mixed` is not part of the `:3865-3866` rebuild trigger predicate.

## Ares destination boundary

- `crates/ares-core/src/options/flush_matrix/preparation.rs`: `rebuild_matrix`
  and its `mixed_slots` helper implement `OrcaSlicer.cpp:3982-4017`, checking
  `overrides.tokens("filament_is_mixed")` first (`m_extra_config`) before
  falling back to `raw.get("filament_is_mixed")` (`m_print_config`), and
  zeroing every cell touching a mixed slot before support-filament or
  `FlushVolCalculator` evaluation.
- Other flush-matrix builders already exclude mixed slots:
  - `crates/ares-core/src/options/flush_matrix/calculation.rs::initialize_slot`
    (`Plater.cpp:7029-7128`) skips mixed slots via its `mixed` slice.
  - `crates/ares-core/src/options/flush_matrix/table.rs::default_matrix`
    (`WipeTowerDialog.cpp:335-401`) operates only over physical slot indices.
  - `crates/ares-core/src/project/domain/flushing_volumes.rs::apply_flush_edit`
    (`WipeTowerDialog.cpp:693-705`) expands physical tables over stored segments
    while preserving mixed-slot cells.

## Included vs deferred behavior

- **Included**: zeroing mixed-slot rows and columns in CLI flush-matrix
  reconstruction across `--slice`, `--export-settings`, and `--export-3mf`,
  including `ConfigOverrides` (`--filament-is-mixed`) precedence over saved
  project values, short `filament_is_mixed` vectors, and support-filament
  matrices.
- **Deferred**: none within `OrcaSlicer.cpp:3982-4017`; `filament_is_mixed`
  stays outside the `:3865-3866` rebuild trigger predicate, matching upstream.
