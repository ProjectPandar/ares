# Classify positional STL import failures before CLI actions

## Upstream boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), the positional input loop calls `Model::read_from_file` before executing the requested action (`src/OrcaSlicer.cpp:1724–1758`). The `.stl` branch (`src/libslic3r/Model.cpp:352–355`) calls `load_stl` (`src/libslic3r/Format/STL.cpp:18–30`), which calls `TriangleMesh::ReadSTLFile` (`src/libslic3r/TriangleMesh.cpp:228–235`). When import fails, `Model::read_from_file` throws `Loading of a model file failed.` (`Model.cpp:493–498`). The input-loop catch prints `<file>: <what>` and calls `flush_and_exit(CLI_DATA_FILE_ERROR)` (`OrcaSlicer.cpp:1999–2002`). `CLI_DATA_FILE_ERROR` is `−6` (`src/libslic3r/Utils.hpp:48`); on Linux the process exits with status `250` and `result.json` contains `return_code: -6` (`OrcaSlicer.cpp:487–494,535–555,8609`).

The 3MF writer is a separate action boundary. Its failure is `CLI_EXPORT_3MF_ERROR` (`−13`, shell status `243`), not a data-file failure (`Utils.hpp:56`; `OrcaSlicer.cpp:8081–8086,8405–8413`).

## Witnesses and route inventory

The input is one existing, readable positional `model.stl`. The three witnesses reach defined ADMesh rejection paths: a closed ASCII cube with one `endloop` replaced by `endloopX` (`deps_src/admesh/stlinit.cpp:257–270`), the 27-byte `solid short\nendsolid short\n` format probe (`stlinit.cpp:65–69`), and a binary cube with a high-bit probe byte and one extra byte after its 12 facet records (`stlinit.cpp:99–104`). The unmodified ASCII cube is the load control. Use valid presets where a route requires them.

Both official and seeded Native references rejected all three witnesses on each top-level action below with `250 / −6` and no action output. The Ares columns show the observed baseline Linux shell status and JSON `return_code`; “no report” means no `result.json` was produced.

| Ares route | Current malformed input status | Import and failure boundary | Required behavior |
| --- | --- | --- | --- |
| Unsliced `--export-3mf` | `243 / −13` | `export_3mf::run_direct` calls `export_3mf::export_stl`; `ImportedStl::read` errors are grouped with writer errors | `250 / −6` |
| `--slice 1 --export-3mf` with loaded presets | `243 / −13` | Same STL import, before sliced archive generation | `250 / −6` |
| Direct `--slice 1 --outputdir` with defaults | `250 / −6` | `direct_stl::run` uses the default option-STL entry point; `direct_stl::plates::slice_failure` maps `OptionStlModelRead` to `CliFailure::invalid_stl_input` | Preserve |
| Direct `--slice 1 --outputdir` with `--load-settings` and `--load-filaments` | `1 / no report` | `direct_stl::run` reaches `Project::from_stl_with_profiles` via the loaded-preset slice entry point; the STL error falls through to the legacy CLI failure | `250 / −6` |
| `--export-settings` with loaded presets | `1 / no report` | `direct_stl::run` calls `ares_core::export_stl_settings`; it flattens the error into an I/O error before writing | `250 / −6` |
| Standalone `--export-stl` | `250 / −6` | `export_stl::run_direct` already classifies decode failures as model-load failures | Preserve |
| Ares `slice --load-settings … --load-filaments … -o …` adapter | `1 / no report` | `load_settings::slice` reaches the same profile-backed STL import and maps its error through the generic slice-error path | `250 / −6` for the same import failure |
| Ares `slice --options … -o …` and `slice --export-stl` adapters | `250 / −6` | Option-STL admission and STL export already classify the error as a load failure | Preserve |

The Ares `slice` adapters are checked against the corresponding model-load contract, not against an Orca subcommand. The direct slice path that imports early for `--convert-unit` already maps import errors through `invalid_stl_input`. Resident slice sessions admit only 3MF and do not load positional STL.

## Rust destination and limits

Port the upstream input-loop error boundary into `crates/ares-cli/src/export_3mf.rs`, `direct_stl.rs` and its `plates` module, and `load_settings.rs`. Use `CliFailure::invalid_stl_input` in `crates/ares-cli/src/failure/report.rs` for errors originating at the STL import, with the route's input and report paths. The existing action dispatch stays in place; its generic export and legacy slice mappings are temporary compatibility paths, not owners of STL import classification. Carry the origin through the profile-backed core entry point if necessary, without giving core CLI status or filesystem responsibilities. Do not match diagnostic strings or classify every `InvalidInput` as an STL load failure.

This slice changes classification only for failure to import the positional STL after it has been read. No STL parsing or repair changes, report schema changes, or new CLI actions. Keep missing and unreadable paths, other formats, multiple inputs and assembly manifests, preset errors, placement and slicing failures, and output writers unchanged. It does not change validation order when more than one stage could fail. A sliced or unsliced `.3mf` writer failure must remain an export failure.

## Exit criteria

- Run the three malformed witnesses against the top-level actions in both Native reference lanes. For each corrected Ares route, verify Linux exit `250`, `result.json` `return_code: -6`, and absence of the requested archive, G-code, STL, or settings output. Already-correct routes must retain their observed classification. Run the Ares-only adapters against the same fixture bytes.
- Preserve each plain cube's control result. The loaded-preset direct slice, sliced 3MF export, settings export, and STL export succeed and produce their requested artifact. Unsliced 3MF export also preserves the byte-identical object and assembly XML members. Default direct slice admits the cube but separately fails layer G-code validation with `−51` in both implementations. The loaded-preset Ares adapter's observed downstream path-conflict result is `−102` with G-code written; it must not become a model-load failure.
- With the plain cube and an unsliced 3MF destination that is a nonempty directory, verify `243 / −13` and that the sentinel in that directory remains intact.
- Native's expected exception line ends in `model.stl: Loading of a model file failed.` The focused comparison deliberately excludes stderr text, including its path prefix, and compares status, structured return code, and output behavior. Diagnostic normalization is deferred.
