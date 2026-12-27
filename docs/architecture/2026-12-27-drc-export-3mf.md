# Single and Mixed-Format Draco (`.drc`) `--export-3mf` Parity

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1728-1990`: reads positional `.drc` inputs via `Model::read_from_file` -> `Format/DRC.cpp:108-122` (`load_drc`), grounding them on the bed and accepting `.drc` in any positional slot alongside `.stl`, `.obj`, `.amf`, and `.3mf` (resetting `is_bbl_3mf = false` on trailing inputs at `:1740`).
- `OrcaSlicer/src/OrcaSlicer.cpp:4039-4056`: merges multiple positional models into one `Model` (`Model::add_object`, `Model.cpp:654`), preserving each object's mesh and `source.mesh_offset`.
- `OrcaSlicer/src/OrcaSlicer.cpp:6423,8081`: executes `--slice 0` / `--slice 1` / out-of-range `--slice N` before exporting the resulting project archive via `--export-3mf`.

## Rust Destination

- `crates/ares-core/src/project/export/saved_presets/settings.rs` & `crates/ares-core/src/project/export/saved_presets.rs`: extract `resolve_plain_settings` into `saved_presets/settings.rs` to keep `saved_presets.rs` under 400 LOC, and admit `.drc` inputs in `CliUnsliced3mf::admit_many`.
- `crates/ares-core/src/project/export/geometry/load.rs` & `crates/ares-core/src/project/export/geometry/many.rs`: load `.drc` inputs via `CliModel::drc` for single-file and multi-file unsliced `--export-3mf`.
- `crates/ares-cli/src/export_3mf/{preflight.rs,route.rs,models.rs}` & `crates/ares-cli/src/export_3mf.rs`: route single `.drc` (unsliced, `--slice 0`/`1`, and out-of-range `--slice > 1`) and mixed-format `.drc` multi-file inputs (`drc+stl`, `stl+drc`, `drc+obj`, `drc+amf`, `drc+drc`, `plain3mf+drc`, `saved3mf+drc`) through the same plain/sliced export paths as `.obj` and `.amf`.

## Included Behavior

- Single `.drc` unsliced `--export-3mf` (`cube_edgebreaker.drc`, `cube_sequential.drc`, `3DBenchy.drc`), `--slice 0` / `--slice 1 --export-3mf`, and out-of-range `--slice 2 --export-3mf`.
- Mixed-format `.drc` multi-file `--export-3mf`, both unsliced and `--slice 0` (`drc+stl`, `stl+drc`, `drc+obj`, `drc+amf`, `drc+drc`, `plain3mf+drc`, `saved3mf+drc`).

## Deferred Behavior

- Draco `--assemble --export-3mf` remains outside this slice (owned by the assembly-list track).
- Existing `export_3mf/models.rs` and `CliUnsliced3mf` dispatch remain temporary compatibility shells around the `OrcaSlicer.cpp` multi-model merge and export pipeline.
