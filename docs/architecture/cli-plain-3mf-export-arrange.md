# CLI Plain 3MF Sliced Export Load Placement and Auto-Arrange

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1545,1740-1767`: CLI model loading starts with `need_arrange = true` and clears it only when `Model::read_from_file` sets `is_bbl_3mf = true` (`OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4170-4187`). A non-Bambu/non-Orca 3MF that carries `Metadata/model_settings.config` (without an `Application` BambuStudio/OrcaSlicer tag or `OrcaSlicer:Version` metadata) leaves `is_bbl_3mf = false`.
- `OrcaSlicer/src/OrcaSlicer.cpp:1969-1978`: Non-BBL inputs are grounded to the bed on load before CLI transforms and arrangement.
- `OrcaSlicer/src/OrcaSlicer.cpp:5051-5066,5619-5627,7473`: Automatic arrangement runs on non-BBL 3MFs unless `--arrange 0` clears `need_arrange`; `--min-save` affects only 3MF package serialization (`STORE_PARAMS_MIN_SAVE`), not load grounding or arrangement.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/validated/replacement.rs`: Forward `context.cli_load_placement` into `ProjectInput::ReplacementCliBytes { plain_load, .. }` instead of hardcoding `plain_load: false`, matching `crates/ares-core/src/profiles/entry/load_settings.rs`.
- `crates/ares-core/src/project/export/sliced.rs`: Pass `context.with_cli_load_placement(upward.is_some())` into `slice_loaded_project_plate_with_archive` so CLI `--min-save` sliced exports keep CLI load grounding and auto-arrange semantics while library `export_saved_sliced_3mf` (`upward.is_none()`) stays unchanged.

## Included and Deferred Behavior

- **Included:** Load-time grounding (`ground_cli_load`) and auto-arrange (`arrange_plain`) for non-BBL 3MFs containing `Metadata/model_settings.config` sliced with `--load-settings` / `--load-filaments` and `--export-3mf` (including `--min-save` and `--arrange 0` control).
- **Deferred:** Plain non-BBL 3MFs without `Metadata/model_settings.config` under `--arrange 0` and Bambu/Orca-tagged 3MFs without `Metadata/model_settings.config` (tracked separately).

## Compatibility Shell

`ProjectInput::ReplacementCliBytes` remains a temporary compatibility carrier bridging CLI placement state into `project_slice::profile_entry`; forwarding `context.cli_load_placement` removes the divergence between loose-G-code slicing and sliced 3MF export.
