# Nozzle-Switch and Non-BBL Flush-Matrix Rebuild Triggers

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:1544, 1759, 1824-1838, 3441`: `current_extruder_count` is
  initialized to `1` and `current_nozzle_volume_type` to empty (`:1544`). Both
  are populated from the archive config only inside `if (is_bbl_3mf)`
  (`:1759, 1824-1838`). For a non-BBL 3MF (`is_bbl_3mf == false`),
  `current_extruder_count` remains `1` and `:3441` resizes
  `current_nozzle_volume_type` to `[nvtStandard]` (length 1).
- `src/OrcaSlicer.cpp:3337, 3865-3866, 3944-3960`: `new_extruder_count` is read
  from the merged `nozzle_diameter` vector (`:3337`). Whenever
  `current_extruder_count != new_extruder_count`, `:3866` triggers
  `flush_volumes_matrix` and `flush_multiplier` reconstruction (`:3944-4021`),
  both when switching a single-nozzle project onto a multi-nozzle machine and
  when loading a non-BBL multi-nozzle 3MF (`1 != new_extruder_count`).

## Ares destination boundary

- `crates/ares-core/src/options/flush_matrix/context.rs`:
  `PreparationContext::capture_for_project(raw, bbl_family_3mf, overrides)`
  reads `nozzle_diameter` and `nozzle_volume_type` from `raw` only when
  `bbl_family_3mf` is true, and otherwise initializes `current_nozzle_count = 1`
  and `current_volume_types = [Standard]`. Saved-project archive loaders
  (`project/load.rs`, `project_slice/source/load.rs`,
  `project_slice/profile_entry/load_helpers.rs`, `project_slice/inspect_project.rs`,
  `project/export/geometry/load/build.rs`, `project/export_stl/geometry/saved.rs`)
  route through `capture_for_project`, while in-memory plater slice paths
  (`project/domain/import_slice.rs`, `ProjectInput::Model`) keep `capture` so
  plater flush edits are preserved.
- `crates/ares-core/src/options/flush_matrix/preparation.rs`: adds
  `context.current_nozzle_count == new_nozzle_count` to the malformed-matrix
  decline guard (`requires_dataset && malformed_supplied && has_variant_without_type && context.current_nozzle_count == new_nozzle_count`),
  so the `o8-x2d-scalar-flush-context` refusal applies only when the nozzle
  count did not change while a nozzle-count switch rebuilds per `:3866`.

## Included vs deferred behavior

- **Included**:
  - Rebuilding `flush_volumes_matrix` and `flush_multiplier` when a saved
    single-nozzle project switches to a multi-nozzle machine with a short stored
    `nozzle_volume_type`.
  - Rebuilding `flush_volumes_matrix` for non-BBL multi-nozzle 3MFs across
    plain `--export-settings` / `--slice`, `--load-settings`, and
    `--load-filaments`, while preserving stored matrices on matching BBL
    multi-nozzle 3MFs.
- **Deferred**:
  - Same-nozzle malformed-matrix scalar refusal
    ([o8-x2d-scalar-flush-context.md](o8-x2d-scalar-flush-context.md)) and the
    past-end `nozzle_volume_type` boundary
    ([ard-0129-unmatched-nozzle-flush-dataset.md](ard-0129-unmatched-nozzle-flush-dataset.md))
    stay unchanged.
