# CLI `--datadir`, `--load-defaultfila`, and Standalone `--export-slicedata` Parity

This slice aligns three CLI operational flags with `OrcaSlicer/src/OrcaSlicer.cpp`
(`CLI::run`) across direct STL, multi-STL, and non-slice saved-project routes.

## Upstream Source Boundary

1. **`--datadir` on all direct STL and multi-STL slice routes**
   (`OrcaSlicer/src/OrcaSlicer.cpp:1172,8237`):
   - `CLI::run` applies `set_data_dir(m_config.opt_string("datadir"))`
     unconditionally before model and action dispatch, regardless of input
     format, input count, or `--slice` plate index.
   - Ares previously refused `--datadir` whenever a direct route was not a
     saved 3MF or a single STL with `--slice 0`.

2. **`--load-defaultfila` across non-slice preset routes**
   (`OrcaSlicer/src/OrcaSlicer.cpp:1585-1587,2318-2332`):
   - `CLI::run` reads `load_defaultfila` (`use_first_fila_as_default`) globally
     before the preset-loading loop and fills blank `;`-separated entries in
     `--load-filaments` with the first non-empty filament file before running
     any action (`--export-settings`, `--export-stl`, `--info`,
     `--inspect-mesh`, `--export-3mf`, `--slice`).
   - Ares previously applied `apply_default_filament` only on direct project
     slicing and 3MF export, omitted it on `--export-settings`, `--info`, and
     `--inspect-mesh`, and rejected `--load-defaultfila` on `--export-stl`.

3. **Standalone `--export-slicedata <DIR>` without `--slice`**
   (`OrcaSlicer/src/OrcaSlicer.cpp:1399,6284,6433-6441`):
   - `CLI::run` registers `export_slicedata` as a standalone CLI action so it
     satisfies the action-presence check without `--slice`. When no `--slice`
     action is present, input admission and action-conflict checks (such as
     `--export-slicedata` + `--load-slicedata`) still execute, no slicedata
     files are written, and `result.json` records success (`return_code: 0`).

## Rust Destination Boundary

- `crates/ares-cli/src/direct_stl/inputs.rs` (`slice_selection`):
  - Ensure `datadir` unconditionally without rejecting `--slice 1` or
    multi-STL inputs.
- `crates/ares-cli/src/settings_export.rs`,
  `crates/ares-cli/src/inspect_load.rs`,
  `crates/ares-cli/src/export_stl/routes.rs`:
  - Call `crate::preset_sources::apply_default_filament` before reading
    `--load-filaments` and remove the `--load-defaultfila` refusal from
    `export_stl/routes.rs`.
- `crates/ares-cli/src/args.rs`,
  `crates/ares-cli/src/direct_stl.rs`,
  `crates/ares-cli/src/direct_stl/context.rs`:
  - Add `"export_slicedata"` to `selection`'s `required_unless_present_any`
    list and handle standalone no-slice runs (both 3MF and STL) via the shared
    admission + conflict + `result.json` path before entering `direct_project::run`.

## Included vs Deferred Behavior

- **Included**:
  - `--datadir` on single-STL `--slice 1` and multi-STL `--slice 0`.
  - `--load-defaultfila` on `--export-settings`, `--export-stl`, `--info`, and
    `--inspect-mesh`.
  - Standalone `--export-slicedata` without `--slice` on saved 3MF and STL
    inputs (including conflict rejection with `--load-slicedata`).
- **Deferred (next slices)**:
  - `--export-statistics` on `--slice ... --export-3mf` and `--export-stl`.
  - `--debug 2` `startup_version()` emission across non-slice routes.
