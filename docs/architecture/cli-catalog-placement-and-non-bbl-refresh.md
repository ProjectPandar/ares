# CLI preset catalog placement and non-BBL refresh boundaries

Upstream reference: `OrcaSlicer@40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

1. **Generator tag (`is_bbl_3mf`)** — `src/libslic3r/Format/bbs_3mf.cpp:4160-4187`, `src/OrcaSlicer.cpp:1740, 1758-1768`:
   - `is_bbl_3mf` is reset to `false` before every positional input (`:1740`) and set only when the root 3MF metadata carries an `Application` tag prefixed with `BambuStudio-` or `OrcaSlicer-` or a parseable `OrcaSlicer` version tag.
2. **Non-BBL 3MF placement and config lifecycle** — `src/OrcaSlicer.cpp:1759, 1893-1896, 1924-1979, 2042-2046, 2793-2818, 3167-3205, 5619`:
   - When `is_bbl_3mf` is `false`, `need_arrange` becomes `true` (`:1926`), each loaded object is grounded via `ensure_on_bed()` (`:1978`), `plate_to_slice` resets to `0` (`:2042-2046`), and the arrange loop runs (`:5619`) unless `--arrange 0` disables it (`:5051-5066`).
   - System preset names (`current_printer_system_name`, `current_process_system_name`, `current_filaments_system_name`), `filament_count`, and `upward_compatible_machine` are populated only inside `if (is_bbl_3mf)` (`:1759-1896`). For a non-BBL 3MF, filament refresh (`:2793`) and `load_project_preset` (`:3168`, `if (system_name.empty()) return;`) do nothing, `upward_compatible_machine` is not created, and `different_settings_to_system` / `inherits_group` resize to `filament_count + 2 = 2` (`:3204-3205`).
   - Under `--uptodate` with `is_bbl_3mf == false`, `print_compatible_printers` is cleared (`:1895, 3366`) when no process preset is loaded; when no filaments are loaded (`filament_count == 0`), `:3511-3545, 3836-3846, 4255` resets `filament_self_index` to one entry (`1`) per `filament_extruder_variant` slot and lays per-variant filament options out across those variants.
3. **BBL 3MF bed recentering and arrangement** — `src/OrcaSlicer.cpp:4414-4443, 4602-4713, 5051-5066, 5619-6093`:
   - When system preset refresh (`--uptodate`) changes `printable_area`, `printable_height`, or `bed_exclude_area` on a BBL 3MF, upstream recenters the saved plates and shifts `wipe_tower_x`/`wipe_tower_y` before running any `--arrange 0` / `--arrange 1` placement.

## Rust destination

- **`crates/ares-core/src/project_slice/source/input.rs`**: add `ProjectInput::saved_cli_bytes` to construct `ProjectInput::SavedCliBytes` from `SlicerContext` in one place.
- **`crates/ares-core/src/project_slice/streaming.rs`**, **`crates/ares-core/src/profiles/entry.rs`** (`slice_validated_profile_source`), and **`crates/ares-core/src/project_slice/cli_plates.rs`** (`CliPlatesSettings::Embedded`, `RetainedRefresh`, `Catalog`): use `ProjectInput::saved_cli_bytes`. In `profiles/entry.rs`, switch to `SavedCliBytes` only when `context.cli_load_placement && source.refresh.is_some()` so WASM and plater callers (`cli_load_placement == false`) keep `ProjectInput::Bytes` unchanged.
- **`crates/ares-core/src/profiles/project_refresh.rs`** (`ProjectPresetRefresh::apply_to_project`, `ProjectPresetPolicy::Cli`): skip preset refresh and retained default fill when `!project.documents().bbl_family_3mf`, applying only non-empty CLI overrides.
- **`crates/ares-core/src/project/domain/profile_input/three_mf.rs`** (`Project::with_3mf_profiles`): filter `retained_refresh` by `project.documents.bbl_family_3mf` so partial `--load-settings` with `--project-preset-catalog` on a non-BBL 3MF does not refresh unreplaced preset kinds.
- **`crates/ares-core/src/project_slice/source/load.rs`**: guard the embedded-only override pass with `refresh.is_none()` so overrides apply once.
- **`crates/ares-core/src/project/load/profile_project.rs`** and **`crates/ares-core/src/profiles/entry/cli_presets.rs`**: apply unmarked `--uptodate` `print_compatible_printers` clearing and `filament_self_index` / variant layout normalization when no filaments are loaded.
- **`crates/ares-cli/src/assembly.rs`**, **`crates/ares-cli/src/slice_command.rs`**, **`crates/ares-cli/src/slice_plates/admission.rs`**, and **`crates/ares-cli/src/direct_project.rs`**: pass `--arrange` and arrange options on single-3MF `ares slice` routes onto `SlicerContext` instead of routing them to assembly validation, and apply unmarked `--uptodate` metadata handling consistently across direct and subcommand routes.

## Included vs deferred

- **Included**: CLI `--project-preset-catalog` placement (`SavedCliBytes`), bed/exclusion recentering across `--slice 0`/`1`/`2` and `--arrange 0`/`1`, non-BBL 3MF refresh skipping on both standalone and partial `--load-settings` catalog routes, and unmarked `--uptodate` `print_compatible_printers` + filament variant layout parity.
- **Deferred**: GUI/plater `ProjectPresetPolicy::Always` preset selection behavior and `--load-filaments` combined with `--project-preset-catalog` (which remains rejected by CLI argument conflicts).
