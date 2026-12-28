# ARD — CLI locked-plate arrange and multi-plate `-102` retained G-code

Source-cited Rust rewrite slice of OrcaSlicer v2.5.0 (`40ecc66f7`).

## 1. Upstream boundary

1. **Geometric plate membership before CLI arrange**
   - `OrcaSlicer.cpp:4348-4360,4701`, `PartPlate.cpp:8537-8691` (at `:8551,:8562-8563,:8690`): `PartPlateList::load_from_3mf_structure` creates each plate with its `m_locked` flag, ignores the XML `<model_instance>` lists, and calls `reload_all_objects()` so membership is determined geometrically before `--arrange 1` runs `preprocess_arrange_polygon` (`OrcaSlicer.cpp:5689-5719`, `PartPlate.cpp:7609-7652`).
2. **Plate metadata renumbering and trailing-plate recycling**
   - `PartPlate.cpp:6787-6795` (`PartPlateList::delete_plate`), `:8374-8406` (`PartPlateList::rebuild_plates_after_arrangement`), `:8422-8441` (`PartPlateList::store_to_3mf_structure`): recycling scans from `m_plate_list.size() - 1` down to `1` (`--i` per iteration), deletes empty or outside-only plates, skips locked plates with printable instances (`continue`), renumbers surviving plates via `plate->set_index(i)`, and exports each surviving plate's `m_locked`, `plate_name`, `config`, and new index.
3. **Retained per-plate G-code on `-102` (`CLI_GCODE_PATH_IN_UNPRINTABLE_AREA`)**
   - `OrcaSlicer.cpp:7184-7208`: when `!outfile_dir.empty()`, Native writes `outfile = outfile_dir + "/plate_" + std::to_string(index + 1) + ".gcode"` via `print_fff->export_gcode` before checking `gcode_result->gcode_check_result.error_code` and exiting `-102` (exit status `154`), leaving `plate_{index+1}.gcode` and all earlier plates' G-code intact on disk while omitting `plate_{index+1}` from `sliced_plates` and skipping statistics.

## 2. Ares destination boundary

- `crates/ares-core/src/plater/arrange_job/cli.rs`: reload geometric plate membership (`reload_all_objects`) for saved projects before `arrange_job` in `arrange_cli_all_impl` and before `prepare_import_scope` in `arrange_cli_project_plate`; remove the redundant trailing empty-plate loop already covered by `finalize` -> `recycle_trailing_plates`.
- `crates/ares-core/src/project/domain/plater_edits.rs`: update/insert `plater_id = id` in `PlateSettings::metadata` when compacting plates in `Project::apply_plater_edits`, so `plate_record(records, plate.id())` preserves `locked`, `plater_name`, `bed_type`, maps, and plate options on surviving plates.
- `crates/ares-core/src/plater/plate_list/outside.rs`: return `index.saturating_sub(1)` from `recycle_trailing_plate` to match `PartPlate.cpp:8389`.
- `crates/ares-cli/src/slice_plates.rs` and `crates/ares-cli/src/direct_stl/plates.rs`: stage retained `-102` G-code to `plate_{plate}.gcode` instead of `result_path` (`plate_1.gcode`), preserving earlier plates' G-code files and writing the failing plate's file.

## 3. Included vs deferred

- **Included**: geometric membership reload before CLI arrange on saved 3MFs (`--slice 0`, `--slice N`, `--export-3mf`, `--export-stl`), `plater_id` renumbering in `apply_plater_edits`, `recycle_trailing_plate` loop decrement parity, and multi-plate `-102` retained G-code target path in `slice_plates.rs` and `direct_stl/plates.rs`.
- **Deferred**: `--slice N --export-3mf` non-selected plate `locked="false"` and `export_3mf/saved.rs:290` loose G-code path (tracked separately alongside export rework), GUI `PlaterSession::load` membership behavior, and `--load-settings --arrange 1 --slice 0` `ReplacementCliBytes` dispatch.

## 4. Non-negotiable decisions

1. **No GUI load regression**: geometric reload runs at the CLI arrange entry points (`arrange_cli_all_impl` / `arrange_cli_project_plate`), leaving GUI/web `PlaterSession::load` unchanged.
2. **E2E Native parity first**: every behavior is proven RED against Native in both `official` and `seeded` lanes before fixes are applied, asserting exit code, `result.json`, file set, and normalized 3MF/G-code digests.
3. **File hygiene**: every touched `.rs` file stays `<= 400` LOC with zero `#[allow]` or `#[expect]`.
