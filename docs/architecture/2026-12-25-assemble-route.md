# CLI `--assemble` and `--load-assemble-list` Route Parity

Source-cited Rust rewrite slice aligning Ares's `--assemble` and `--load-assemble-list` command-line routes with OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundary

- **Transform and misc option definitions (`src/libslic3r/PrintConfig.cpp`):**
  - `CLITransformConfigDef::CLITransformConfigDef()` (`:12896-13044`) defines the 14 active transform keys collected into `m_transforms`: `arrange`, `repetitions`, `ensure_on_bed`, `assemble`, `convert_unit`, `orient`, `repair`, `rotate`, `rotate_x`, `rotate_y`, `ground_largest_face`, `ground_face_normal`, `ground_face_point`, `scale`.
  - `CLIMiscConfigDef::CLIMiscConfigDef()` (`:13119`) defines `load_assemble_list`.
- **CLI option order (`src/OrcaSlicer.cpp:8221-8226`):** `m_actions` and `m_transforms` record every CLI option key in command-line order.
- **`--load-assemble-list` admission and loading (`src/OrcaSlicer.cpp:1664-1668,1717-1722,2015-2040`, `src/libslic3r/Format/AssembleList.cpp:44-211`, `src/OrcaSlicer.cpp:732-1097`):**
  - `:1717-1722` rejects `--load-assemble-list` with `CLI_INVALID_PARAMS` (`-2`) when `m_input_files` or any entry in `m_transforms` is non-empty, logging `load_assemble_list should not be used with input model files to load and should not be sued with transforms` with empty stderr.
  - `load_assemble_plate_list` (`Format/AssembleList.cpp:44-211`) and `construct_assemble_list` (`OrcaSlicer.cpp:823-1097`) log errors via `BOOST_LOG_TRIVIAL(error)` and return `CLI_FILE_NOTFOUND` (`-3`), `CLI_CONFIG_FILE_ERROR` (`-5`), `CLI_INVALID_PARAMS` (`-2`), or `CLI_FILE_LOAD_ERROR` (`-6`) with empty stderr.
  - `construct_assemble_list` constructs `temp_model` and `model`, allocating `ObjectID`s for objects, volumes, and instances (`:732-760,823-1097`).
- **Input loading and plate reset (`src/OrcaSlicer.cpp:1724-2007,2036-2040`):**
  - `is_bbl_3mf` is reset to `false` on each file (`:1744`) and set `true` only for Bambu/Orca 3MFs (`:1767`). Non-BBL 3MFs (including PrusaSlicer 3MFs carrying `Metadata/model_settings.config`) keep `need_arrange = true` (`:1919`).
- **`--uptodate` preset refresh and variant logging (`src/OrcaSlicer.cpp:2530-3550`):**
  - `:3056-3066` (called at `:3212` and `:3378`) logs `operator():3062, can not get printer_extruder_variant or printer_extruder_id from new config` and `operator():3062, can not get print_extruder_variant or print_extruder_id from new config` whenever `up_config_to_date` is set and machine/process config names were not loaded.
  - `:4420-4424` logs printable-size reduction when the loaded machine bed is smaller than the saved bed.
  - Preserves the existing typed refusal when a project has more loaded than embedded filaments (ARD-0123).
- **Model merge, `--assemble` transform, arrangement, and action loop (`src/OrcaSlicer.cpp:4018-4032,4909-5330,5375-6269,6295-7405`):**
  - `:4018-4032` merges multiple `m_models` into `m_models[0]`.
  - `:4911-4936` executes `--assemble`: rejects `clone_objects` (`-2`, log only), merges all objects' volumes into a single `"Assembly"` `ModelObject` with one default instance, without shrinking `partplate_list`. Because transforms run in CLI argument order (`:8221-8226`), an `--orient 1` placed before `--assemble` marks objects that `--assemble` then replaces, so only `--orient 1` after `--assemble` orients the assembled object (`:4988-4996`).
  - `:1750` and `src/libslic3r/Format/bbs_3mf.cpp:2216-2222`: when `--slice N` selects a single plate of a multi-plate saved 3MF, `load_bbs_3mf` skips `ModelVolume` construction (14 `ObjectID`s per skipped volume) for objects outside plate `N` while still constructing their `ModelObject` and `ModelInstance`, shifting the post-`--assemble` `Assembly` instance label accordingly.
  - `:5375-5606` arranges or translates `assemble_plate_info_list` plates before actions run.
  - `:5626-5660` and `PartPlate::duplicate_all_instance` (`src/slic3r/GUI/PartPlate.cpp:4785-4821`): under `--slice N --assemble --repetitions K` on a multi-object saved plate, `partplate_list` retains the pre-assemble `obj_to_instance_set` entries `{(0,0), (1,0), ...}`. `valid_instance(obj_id, instance_id)` checks bounds (`obj_id < objects.size()`), so duplicating entry `(0,0)` grows `objects` with `Assembly_1..Assembly_{K-1}` and makes subsequent pre-assemble indices valid defined entries that are duplicated in turn.
  - `:5814-6093` and `PartPlate::get_extruders_under_cli` (`src/slic3r/GUI/PartPlate.cpp`) collect extruders from the plate's objects and clamp `wipe_tower_x`/`wipe_tower_y` when arranging a selected saved plate.
  - `:6295-7405` runs actions (`--info` `:6335`, `--export-stl`/`--export-stls` `:6364`, `--export-3mf` `:6389,:7340-7405`, `--slice` `:6424-7385`). `:6426` re-reads the original `--slice N` and `:6510-6515` skips plates where `plate_to_slice != 0 && plate_to_slice != index + 1`.
  - **3MF packaging (`src/libslic3r/Format/bbs_3mf.cpp:6418,8585-8601,9211-9213`):**
    - `--assemble --export-3mf`: emits a single `Assembly` object (`3D/Objects/Assembly_1.model`, `name="Assembly"`, per-part `extruder`) with `identify_id` from `ObjectIdCounter::assemble_label`. When sliced, `PrintObject` IDs start at `identify_id + 4 + arranged_offset + single_3mf_backup`, where `arranged_offset` is `2` for `Model original_model` (`OrcaSlicer.cpp:5627`) and `single_3mf_backup` is `2` when a single `.3mf` input triggers `BackupManager` initialization on `m_models.clear()` (`OrcaSlicer.cpp:4935`, `bbs_3mf.cpp:9211-9213`).
    - `--load-assemble-list --export-3mf`: writes all constructed plates (`plater_name`, `plate_origin` build transforms, per-object `identify_id`s from `construct_assemble_list`), attaching `Metadata/plate_N.gcode`, `.md5`, `Metadata/plate_N.json`, and `Metadata/slice_info.config` entries for sliced plate(s) only, with `PrintObject` IDs starting at `max_identify_id + 10 + 4 * plate_count`.

## Ares Destination Boundary

- `crates/ares-cli/src/assembly.rs`, `crates/ares-cli/src/assembly/actions.rs`, `crates/ares-cli/src/assembly/export_3mf.rs`, `crates/ares-cli/src/export_3mf.rs`, `crates/ares-cli/src/export_3mf/assemble.rs`, `crates/ares-cli/src/dispatch.rs`, `crates/ares-cli/src/args.rs`, `crates/ares-cli/src/args/saved_transform.rs`, `crates/ares-cli/src/direct_stl.rs`, `crates/ares-cli/src/direct_stl/ground.rs`, `crates/ares-cli/src/direct_project.rs`: BBL-family detection on `ares slice`, complete `CLITransformConfigDef` conflict guard for `--load-assemble-list`, multi-plate `--slice` selection, action dispatch (`--info`, `--export-stl`/`--export-stls`, `--export-3mf`, `--slice`) for `--load-assemble-list`, `--assemble --export-3mf` packaging and UB3 refusal (`CLI_PROJECT_EXPORT_ERROR`, exit `243`), and `--orient` vs `--assemble` CLI transform order.
- `crates/ares-core/src/project/domain/assembly/{assemble.rs,list.rs,list/append.rs}`, `crates/ares-core/src/project/domain/{clone_object.rs,import_scope.rs,object_id.rs}`, `crates/ares-core/src/project/export/assemble.rs`, `crates/ares-core/src/profiles/entry/load_settings/assembly.rs`: list diagnostics, `construct_assemble_list` object IDs, plate-scoped skipped-volume `ObjectID` accounting, saved multi-plate preservation and pre-assemble plate-entry repetition under `--assemble`, assembly STL/info helpers, and unsliced/sliced 3MF packaging for `--assemble` and `--load-assemble-list`.
- `crates/ares-core/src/plater/plate_list/extruders.rs`: `get_extruders_under_cli` behavior for assembled saved plates before arrange.
- `crates/ares-cli/src/diagnostics/vendor.rs`, `crates/ares-cli/src/direct_stl.rs`, `crates/ares-cli/src/cli_info.rs`: `--uptodate` `:3062` logs, multi-input saved-3MF refresh, bed-reduction log, clone+assemble log, and merged `--assemble --info` for `3MF + STL`.

## Included vs Deferred

- **Included in this slice:**
  - Non-BBL 3MF arrange detection on `ares slice --assemble --slice 1`.
  - Plate selection (`--slice 0/1/N`) on `ares slice --assemble` and direct `--load-assemble-list`, plus `--info` and `--export-stl`/`--export-stls` on `--load-assemble-list`.
  - Full 14-key `CLITransformConfigDef` conflict guard for `--load-assemble-list`.
  - Log-file diagnostics and empty stderr for `--load-assemble-list` parse/load errors (defined cases match upstream text).
  - Multi-plate saved 3MF preservation on `--assemble --slice 2`, plate-scoped `Assembly` `ObjectID` accounting (`bbs_3mf.cpp:2216-2222`), and wipe-tower clamping on assembled multi-extruder saved 3MF with `--arrange 1`.
  - `--orient 1` vs `--assemble` argument-order handling (`--orient 1 --assemble` discards pre-assemble orientation; `--assemble --orient 1` orients the assembly).
  - Pre-assemble plate-entry duplication under `--slice N --assemble --repetitions K` (`PartPlate.cpp:4785-4821`).
  - `construct_assemble_list` `ObjectID` alignment.
  - `--uptodate` `:3062` logs, multi-input `3MF + STL` `--uptodate` refresh, bed-reduction log, and clone+assemble conflict log.
  - Merged `Assembly` output for `3MF + STL` with `--assemble --info`.
  - `--assemble --export-3mf` (unsliced and `--slice 1`) across single/multiple STLs, plain 3MF, saved BBL 3MF (single-object or `--arrange 1`, including 2-plate saved 3MF), and `3MF + STL`.
  - UB3 typed refusal (`CLI_PROJECT_EXPORT_ERROR`, exit `243`) on multi-object or multi-plate saved BBL 3MF `--assemble --export-3mf` without `--arrange 1`.
  - `--load-assemble-list --export-3mf` (unsliced and `--slice 0/1/N`) across single-plate and multi-plate assemble lists.
- **Deferred:**
  - None for `--assemble` / `--load-assemble-list` `--export-3mf` routes.
- **Deliberate Ares addition (kept):**
  - `.step`/`.stp` input with `--assemble` remains accepted (Native exits `-6`).

## Upstream Undefined Behavior (Not Ported)

Native exhibits four undefined-behavior paths in these routes. Ares does not port UB and handles them safely:

- **UB1 (`src/OrcaSlicer.cpp:1021-1024`):** In `construct_assemble_list`, when `count >= 2`, `pos_x.size() == count`, and `pos_y` or `pos_z` is shorter than `count` (e.g. omitted or length 1), Native indexes `pos_y[copy_index]` and `pos_z[copy_index]` out of bounds. Ares returns a typed refusal with `CLI_CONFIG_FILE_ERROR` (`-5`).
- **UB2 (`src/libslic3r/Format/AssembleList.cpp:74-76,83,93-96`):** `load_assemble_plate_list` calls `const json::operator[]` on missing required keys (`plate_name`, `need_arrange`, `path`, `count`), dereferencing `end()` in release `nlohmann::json` and emitting corrupted exception messages (such as `type must be number, but is number`). Ares returns a typed refusal with `CLI_CONFIG_FILE_ERROR` (`-5`) and logs its own clean message under `load_assemble_plate_list:` without imitating Native's corrupted text.
- **UB3 (`src/libslic3r/Format/bbs_3mf.cpp:8585-8601`):** Under `--assemble --export-3mf` without `--arrange 1` on a saved 3MF with multiple objects or plates, `OrcaSlicer.cpp:4911-4935` collapses `m_models[0]` to one object without updating `partplate_list`; `store_to_3mf_structure` emits stale `(obj_id >= 1, 0)` references and `bbs_3mf.cpp:8601` dereferences `objects_data.end()`, serializing garbage `object_id` values (`32767`). Ares returns a typed refusal (`CLI_PROJECT_EXPORT_ERROR`, exit `243`), never porting UB or inventing a clean export.
- **UB4 (`src/OrcaSlicer.cpp:1044-1046`):** Under `--debug 4`, when `assemble_index.size() >= 2` and `pos_x`/`pos_y`/`pos_z` has length 1, Native reuses `array_index` from `assemble_index` to log `pos_x[array_index]` out of bounds. Ares does not crash or refuse; it clamps/bounds the logged index safely without claiming parity for that debug line.
