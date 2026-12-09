# Print-host fields in CLI sliced exports of saved 3MFs

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) passes the CLI's `m_print_config` to `store_bbs_3mf` (`src/OrcaSlicer.cpp:8081,8391–8405`). `--min-save` adds `SaveStrategy::SkipModel` without changing the config argument. `_BBS_3MF_Exporter::_add_project_config_file_to_archive` writes the supplied config as `Metadata/project_settings.config` (`src/libslic3r/Format/bbs_3mf.cpp:6756–6767,8199–8204`).

The CLI preserves authored values for `print_host`, `print_host_webui`, `printhost_apikey`, `printhost_cafile`, `printhost_user`, `printhost_password`, and `printhost_port`, including explicit empty strings. The static FFF overlay does not synthesize these keys (`OrcaSlicer.cpp:4248–4259`, `PrintConfig.hpp:2187–2191`); the saved-preset completion also excludes them (`OrcaSlicer.cpp:3165–3199`, `Preset.cpp:1090–1118`). The two non-secret flags, `printhost_authorization_type` and `printhost_ssl_ignore_revoke`, retain their composed values.

The GUI's sliced file and print-job export use the same archive writer but pass `PresetBundle::full_config_secure` instead (`src/slic3r/GUI/Plater.cpp:19676,20493,20638,21240–21248`; `PresetBundle.cpp:5470–5482`). The seven strings must stay absent on that route; omitting model geometry is unrelated to redaction.

## Ares boundary

`ares_core::CliSavedSlicedProject::export` and `export_with_report` are CLI entry points in `crates/ares-core/src/project/export/sliced.rs`; `export_saved_sliced_3mf` is the entry point used by WASM `exportPlateSlicedFile`. Carry the choice of secure versus CLI serialization from these entry points to the saved archive settings writer (`project_slice/gcode_emit/archive.rs`, `project/export/project_settings.rs`). Keep the existing saved-sliced formatting and defaults in both cases. Replace the current unconditional saved-slice host suppression with secure-route suppression only. Do not infer redaction from `min_save`.

Leave ordinary secure project Save, direct STL exports, unsliced CLI exports, the eight non-host saved-unsliced differences, G-code, and all other members unchanged. Do not synthesize missing host strings on any route.

## Verification

Run the official and seeded Native oracles before comparing Ares. Test full and `--min-save` CLI slices of a saved project with all seven strings omitted, explicitly empty, and configured with synthetic values. Assert the Native field premise and compare the entire unnormalized raw settings member. As a separate passing control, call the core entry point used by WASM with a configured project and with the seven strings absent; assert identical raw members, the seven exclusions, and both non-default flags. The control exercises the Ares secure print-job route, not a Native desktop dialog.
