# AMF and Mixed-Format Unsliced `--export-3mf` Parity

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1728-1990` (`CLI::run`): reads each positional `.stl`, `.obj`, `.amf`, or `.3mf` file into `m_models`; line `1740` resets `is_bbl_3mf = false` on every loop iteration so any trailing non-BBL input leaves `is_bbl_3mf == false`.
- `OrcaSlicer/src/OrcaSlicer.cpp:2539,2770,2793`: gates retained system-preset/catalog filament refresh on `is_bbl_3mf`, so a saved BBL 3MF followed by another positional file preserves its embedded `project_settings.config` and `upward_compatible_printers` without running single-saved catalog expansion.
- `OrcaSlicer/src/OrcaSlicer.cpp:4039-4056` and `OrcaSlicer/src/libslic3r/Model.cpp:625,643,654`: when `m_models.size() > 1`, merges all loaded models into one `Model` via `m.add_object(*o)`, assigning default `extruder = 1` to every merged object; single-file `AMF.cpp` uses the 0-argument `Model::add_object()` overload and leaves `extruder` unset.
- `OrcaSlicer/src/OrcaSlicer.cpp:6423,8081`: slices and exports `.amf` inputs on `--slice 0/1 --export-3mf` and exports unsliced `.amf` and mixed-format positional inputs on `--export-3mf`.

## Rust Destination

- `crates/ares-core/src/project/amf/context.rs`: record `source_provenance` (`input_file`, `object_index`, `volume_index`, and centering `offset`) on imported AMF volumes, matching `obj.rs`.
- `crates/ares-core/src/project/domain/multipart/cli_stl.rs`: when merging multiple CLI models (`models.len() > 1`), populate default `extruder = 1` on AMF objects lacking an explicit slot (`Model.cpp:654`).
- `crates/ares-core/src/project/export/saved_presets.rs`: accept `.obj` and `.amf` in `CliUnsliced3mf::admit_many`, and gate `CliUnsliced3mf::is_bbl_family_3mf()` on `self.many.is_none()` so trailing inputs skip single-saved catalog refresh (`OrcaSlicer.cpp:1740,2770,2793`).
- `crates/ares-core/src/project/export/geometry/{load.rs,many.rs,load/build.rs}` and `crates/ares-core/src/project/export/geometry.rs`: load `.amf` in `load_with_presets`, load `.obj` and `.amf` in `load_many_with_presets`, and omit default `extruder = 1` metadata for unmerged single-file AMF objects.
- `crates/ares-cli/src/export_3mf/{route.rs,preflight.rs,stl.rs}` and `crates/ares-cli/src/export_3mf.rs`: admit single `.amf` (unsliced and `--slice 0/1/2`) and mixed `.stl`/`.obj`/`.amf`/`.3mf` unsliced positional inputs on `--export-3mf`.

## Included Behavior

- Single `.amf` unsliced `--export-3mf` (`cube.amf`, `shifted.amf`, `multi.amf`) and single `.amf` sliced `--slice 0 --export-3mf` (`cube.amf`, `multi.amf`).
- Unsliced mixed-format multi-file `--export-3mf` across `.stl`, `.obj`, `.amf`, plain `.3mf`, and leading saved `.3mf` (`stl+obj`, `stl+amf`, `obj+obj`, `obj+stl`, `amf+stl`, `plain3mf+obj`, `saved3mf+obj`).
- Leading saved BBL `.3mf` + trailing `.stl` unsliced `--export-3mf` preserving embedded `project_settings.config` without single-saved catalog filament expansion.

## Deferred Behavior

- Sliced mixed-format multi-file `--slice 0 --export-3mf` (`stl+obj`, `stl+amf`, `obj+obj`, `plain3mf+stl`, `saved3mf+stl`) is handled in the following slice so unsliced/single-AMF routing and multi-file sliced routing stay cleanly separated.
