# CLI Multi-3MF Positional Lists: Last-3MF Plate Data & First Plain 3MF Config (`OrcaSlicer.cpp:1739-2009`, `bbs_3mf.cpp:2087,2415-2423`, `PartPlate.cpp:8537-8694`)

## 1. Last-3MF `plate_data_src` Overwrite & Pre-Arrange Plate Membership

### Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1739-1768`: every positional input calls `Model::read_from_file(file, ..., &plate_data_src, ..., &is_bbl_3mf, ...)`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2087-2095`: for every `.3mf` input (even when `!first_file` where `LoadConfig` is unset), `_BBS_3MF_Importer::_load_model_from_file` parses `Metadata/model_settings.config` (`BBS_MODEL_CONFIG_FILE`) into `m_plater_data`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2415-2423`: `plate_data_list.clear()` unconditionally clears `plate_data_src` and repopulates it from that `.3mf`'s `m_plater_data`. Non-`.3mf` loaders (`load_stl`, `load_obj`, `load_amf`, `load_drc`) never modify `plate_data_src`. Thus, after the positional loop, `plate_data_src` holds the `<plate>` records of the **last `.3mf`** in the list (empty if there is no `.3mf` or if the last `.3mf` has no `<plate>` records).
- `OrcaSlicer/src/OrcaSlicer.cpp:4039-4056,4445-4458,4699-4714`: all `m_models` merge into `m_models[0]`, `partplate_list` is sized from `m_print_config`, and `if (plate_data_src.size() > 0)` calls `partplate_list.load_from_3mf_structure(plate_data_src)`.
- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:8537-8694`: `load_from_3mf_structure` creates `plate_data_list.size()` plates (carrying each plate's lock flag, name, and per-plate config) and calls `reload_all_objects()` (`:8690`) to assign all merged model instances spatially across those plates. When `plate_data_src` is empty, `load_from_3mf_structure` does not run and `partplate_list` stays at its single empty default plate.
- `OrcaSlicer/src/OrcaSlicer.cpp:5729-5812`: global CLI arrange counts `partplate_list.get_plate(p)->get_extruders_under_cli(true, m_print_config).size()` when `used_filament_set.empty()`. With empty `plate_data_src`, every plate counts `0` (no tower reserved during arrange); with non-empty `plate_data_src`, loaded plate membership drives tower reservation and `wipe_tower_x`/`wipe_tower_y` length.

### Ares Destination Boundary
- `crates/ares-core/src/project/load.rs` & `crates/ares-core/src/project/domain.rs`: record `project.has_plate_records = !metadata.plates.is_empty()` in `load_project_raw` (matching `project/load/archive.rs:196`) and expose `has_plate_records` within `ares-core`.
- `crates/ares-core/src/project/domain/multipart/{cli_saved.rs, cli_stl.rs}`: resolve effective `plate_data_src` from the **last `.3mf` (`CliModel::Saved` or `CliModel::Plain`)** in the positional list, replacing both `merge_saved_project` keeping the first saved project's plates and `cli_stl.rs` taking `.max()` across plain 3MFs.
- `crates/ares-core/src/plater/arrange_job/{cli.rs, wipe_tower.rs}` & `crates/ares-core/src/project_slice/profile_entry/load_helpers.rs`: gate `cli_plate_filament_counts` on `project.has_plate_records` (`OrcaSlicer.cpp:4699`) rather than `saved_project`, and run `reload_slice_plate_membership` after profiles/bed-size resolve when `has_plate_records` is true (`OrcaSlicer.cpp:4455,4701 -> PartPlate.cpp:8690`).

## 2. First Plain 3MF Embedded Settings in Multi-File Positional Lists

### Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:1740`: `is_bbl_3mf = false;` resets every iteration, so any multi-file list ends with `is_bbl_3mf == false`.
- `OrcaSlicer/src/OrcaSlicer.cpp:1742-1754`: `if (iends_with(file, ".3mf") && first_file)` sets `LoadStrategy::LoadModel | LoadConfig | AddDefaultInstances | LoadAuxiliary`; later inputs use `LoadModel | AddDefaultInstances` only.
- `OrcaSlicer/src/OrcaSlicer.cpp:1995-1996`: `config += std::move(m_print_config); m_print_config = std::move(config);` merges the first `.3mf`'s `Metadata/project_settings.config` into `m_print_config` unconditionally, whether `is_bbl_3mf` is `true` or `false`. Subsequent files load no config, so the first `.3mf`'s settings remain the base for standalone slicing (without `--load-settings`) and for `--load-settings`/`--load-filaments` overlays.
- `OrcaSlicer/src/OrcaSlicer.cpp:2042-2046`: `if (!is_bbl_3mf && plate_to_slice > 0) plate_to_slice = 0;`.
- `OrcaSlicer/src/OrcaSlicer.cpp:2770,2793`: retained system-preset refresh runs only when `is_bbl_3mf` is `true` (not for plain-first or multi-file lists).

### Ares Destination Boundary
- `crates/ares-core/src/project/load/archive.rs` (and sibling helper if needed to stay `<= 400` LOC) & `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: preserve embedded `Metadata/project_settings.config` (and `project_presets`/`config_substitutions`) on `CliModel::Plain` when loaded in position 0 (`first == true`), and carry those `documents`/`settings` onto the merged `Project` in `Project::from_cli_models_with_splits` (`bbl_family_3mf: false`).
- `crates/ares-core/src/project_slice/cli_stl.rs`: route any merged `Project` whose first input carried embedded 3MF settings (`project.documents().bbl_family_3mf || !project.documents().project_settings_raw.is_empty()`) through `ProjectInput::SavedModel(&project, cli_bbl_3mf)` with `cli_bbl_3mf = matches!(models.as_slice(), [CliModel::Saved(_)])` (false for all plain-first and multi-file lists), and reset `selection` to `0` when `!cli_bbl_3mf && selection > 0` (`OrcaSlicer.cpp:2042-2046`).

## 3. Included vs Deferred

- **Included**:
  - Last-3MF `plate_data_src` overwrite and `has_plate_records`-gated pre-arrange plate membership across `Saved + Plain(noplate)`, `Saved + Plain(1/2 plates)`, `Saved + Plain + STL`, `Saved + STL + Plain`, `Plain + Plain(noplate)`, and `STL + Plain(with/without plates)`.
  - First plain/foreign 3MF embedded `Metadata/project_settings.config` preserved and applied in multi-file positional lists with and without `--load-settings`/`--load-filaments`, plus pure-geometry 3MF + STL and STL + foreign 3MF controls.
- **Deferred**:
  - `--assemble` with 3MF + STL (tracked separately under the assembly parity slice).
  - CLI print-option overrides (e.g. `--enable-prime-tower=1`) on multi-file arranged lists (`args/print_options.rs`).
  - Multi-file export routes (`--export-3mf`, `--export-stl`, `--enable-timelapse` on export routes).
  - Native's uncaught `boost::filesystem::filesystem_error` abort (`rc=-6`) when slicing a pure-geometry 3MF (no `Metadata/project_settings.config`) + STL with zero loaded presets (Ares exits cleanly with `205`).
