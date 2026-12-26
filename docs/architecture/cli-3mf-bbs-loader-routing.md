# CLI Positional `.3mf` Loader Routing (`Model::read_from_file` vs `Model::read_from_archive`)

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1758`: CLI positional input loading calls `Model::read_from_file(file, ...)`.
- `OrcaSlicer/src/libslic3r/Model.cpp:470-476` (`Model::read_from_file`):
  ```cpp
  else if (boost::algorithm::iends_with(input_file, ".3mf"))
      result = load_bbs_3mf(input_file.c_str(), config, config_substitutions, &model,
                            plate_data, project_presets, is_xxx, nullptr, file_version,
                            proFn, options, project, plate_id);
  ```
  `Model::read_from_file` loads **every** `.3mf` positional input via `load_bbs_3mf`, never invoking `PrusaFileParser::check_3mf_from_prusa` or `load_3mf`.
- `OrcaSlicer/src/libslic3r/Model.cpp:533-544` (`Model::read_from_archive`): only the GUI/archive import entry point runs `PrusaFileParser::check_3mf_from_prusa` and dispatches PrusaSlicer `.3mf` archives to `load_3mf` (`Format/3mf.cpp`).

## Ares Destination Boundary

- `crates/ares-core/src/project/load/archive.rs:22-46, 108-109`:
  - `import_archive` (`request: Some(request)`) implements `Model::read_from_archive` and enables `PrusaFileParser` detection (`!paths.contains("3D/_rels/3dmodel.model.rels")`).
  - `read_cli_geometry` (`request: None`) implements CLI `Model::read_from_file` and must disable `PrusaFileParser` detection (`detector = request.is_some() && ...`) so non-BBL / PrusaSlicer `.3mf` positional inputs take `assemble::project_domain` (`load_bbs_3mf`) identically to upstream CLI.

## Included Upstream Behavior

- Positional `.3mf` inputs loaded through CLI (`read_cli_geometry`, e.g. a PrusaSlicer `.3mf` following an `.stl`) route through the `load_bbs_3mf` loader path (`assemble::project_domain`), matching Native CLI object naming, geometry transforms, plate assignment, and ignoring `Metadata/Slic3r_PE_model.config`.
- Archive import (`Project::import_3mf` -> `import_archive`, `request.is_some()`) continues to detect `ThreeMfOrigin::Prusa` and dispatch to `assemble::prusa_domain`.

## Deferred Upstream Behavior

- `Format/3mf.cpp` PrusaSlicer volume-type and metadata parity for `import_archive` (`assemble::prusa_domain`) is handled in the following slice.
