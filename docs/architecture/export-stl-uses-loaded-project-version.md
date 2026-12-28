# `--export-stl` uses the version read while loading the project

Upstream boundary: `_BBS_3MF_Importer::_load_model_from_file` reads the root
model identity/application version while parsing the archive
(`Format/bbs_3mf.cpp:1537-1551,1944-1947`), and the CLI checks/reports the
version before actions run (`OrcaSlicer.cpp:1758-1779,4254-4262`). Ares already
performs this check once in `CliPresetProject::open_3mf` ->
`LoadedProfileProject::open` -> `prefetch_and_check_version`
(`project/load/profile_project.rs:23-50`), which reads the root model bytes and
validates them with `ModelIdentity` while checking the loaded project.

Current duplicate: `export_stl::export` (`crates/ares-cli/src/export_stl.rs:125`)
calls `validate::reject_newer_project`, which calls
`ares_core::validate_project_version(bytes, allow_newer_file)`; that reopens the
archive, inflates the root model XML again and runs `ModelIdentity` through
`validate_xml`/serde. On a project whose root model holds the mesh this adds a
second full XML validation to `--export-stl` (painted fixture: 4.37 s vs 2.73 s
for `--info`).

Destination boundary: keep `reject_newer_project` at its existing call site in
the export error order (after input collection/technology check, before saved /
plain dispatch), and pass the admission state:
- if `--allow-newer-file` is enabled, return `Ok` (same as before);
- if the first input is not a `.3mf`, return `Ok` (same as before);
- if admission has the loaded first project, return `Ok`: its version check was
  already performed during load, so no archive/root-XML read occurs;
- if admission has no project (`Admission::none` or a non-admission caller),
  retain the old `validate_project_version` fallback at the same point so its
  error class/order is unchanged.

Included: newer-version rejection order and messages, allow-newer semantics,
empty-project/newer fallback path, no second root XML parse when admission
loaded the project. Deferred: changing `preset_version` parsing or the archive
reader.
