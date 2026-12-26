# Sliced Mixed-Format Multi-File `--slice 0 --export-3mf` Parity

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1728-1990` (`CLI::run`): reads each positional `.stl`, `.obj`, `.amf`, or `.3mf` input into `m_models`, resetting `is_bbl_3mf = false` (`:1740`) on every iteration and rejecting any trailing BBL-family 3MF with `CLI_FILELIST_INVALID_ORDER` (`:1761-1765`).
- `OrcaSlicer/src/OrcaSlicer.cpp:4039-4056`: merges `m_models` into one `Model` via `m.add_object(*o)` before plate arrangement and slicing.
- `OrcaSlicer/src/OrcaSlicer.cpp:6423,8081` and `OrcaSlicer/src/libslic3r/PartPlate.cpp:6589-6605,8422`: slices the arranged plates and writes the sliced 3MF package (`Metadata/plate_N.gcode`, `Metadata/plate_N.json`, `Metadata/slice_info.config`, `Metadata/model_settings.config`, `Metadata/project_settings.config`) and `result.json`.

## Rust Destination

- `crates/ares-cli/src/export_3mf/route.rs`: add `plain_multi_sliced` (`plain_multi && matches!(args.selection, Some(0 | 1))`), include it in `multi` and `orient_stl`.
- `crates/ares-cli/src/export_3mf/models.rs`: add `run_mixed_sliced` to admit mixed `.stl`/`.obj`/`.amf`/`.3mf` positional inputs into `Vec<CliModel>` (clearing `cli_bbl_3mf` on a leading saved 3MF per `OrcaSlicer.cpp:1740`) and dispatch through `slice_stl_models_with_load_settings` + `export_arranged_sliced_3mf`.
- `crates/ares-cli/src/export_3mf.rs`: dispatch `plain_multi_sliced` to `models::run_mixed_sliced`, using `ExportPresets::load` when the leading file is a saved 3MF and `ExportPresets::load_stl` otherwise, and propagating `upward_machines` into `result.json`.
- `crates/ares-core/src/project/export/arranged.rs`: compute `first_print_object_id` for merged mixed-format inputs (including leading saved 3MF ID accounting).

## Included Behavior

- `--slice 0 --export-3mf` parity for `stl+obj`, `stl+amf`, `obj+obj`, `plain3mf+stl`, and `saved3mf+stl` across `official` and `seeded` lanes, matching both archived 3MF members and `result.json`.

## Deferred Behavior

- Multi-file `--slice` with `.drc`/CAD inputs or multiple saved BBL 3MFs (which Native refuses with `CLI_FILELIST_INVALID_ORDER`) remains outside this slice.
