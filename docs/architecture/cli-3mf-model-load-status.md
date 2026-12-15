# Positional 3MF model-load failures

## Native boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
imports the positional file before running the action (`src/OrcaSlicer.cpp:1724–1758`).
`Model::read_from_file` delegates 3MF to `load_bbs_3mf` and throws on failure
(`src/libslic3r/Model.cpp:465–472,493–498`). This includes failure to open the
ZIP and failure to parse model XML (`Format/bbs_3mf.cpp:1841–1845,2685–2707`).
The CLI catch names the input and records `CLI_DATA_FILE_ERROR`, −6
(`OrcaSlicer.cpp:1999–2002`, `libslic3r/Utils.hpp:48`). A subsequent failure
to write the archive has its own `CLI_EXPORT_3MF_ERROR`, −13
(`OrcaSlicer.cpp:8081–8086,8405–8413`, `Utils.hpp:56`).

## Rust boundary

Keep the existing single read of the positional model. In `ares-core`, carry
import errors from `project/load.rs`, `project/load/profile_project.rs` and
`project/export/{saved_presets,sliced,geometry/load}.rs` through the preset
and export entry points. An explicitly selected 3MF goes through the archive
reader even if the ZIP header cannot identify it. Preserve format detection
for generic byte callers. Generalize the STL model-read error to describe
its origin across formats. In `ares-cli`, use the input path and the action's
report destination in `direct_project`, `settings_export` and `export_3mf`.
The existing legacy and archive-error mappings remain for other failures.
Never infer the failure stage from diagnostic text or from `InvalidInput`
alone.

Keep file I/O, version checks and `--allow-newer-file`, embedded script
admission, preset validation, placement, slicing and publication in their
existing order. Preserve the underlying byte API errors. Multi-input and
assembly actions, subcommand adapters, other formats and exact stderr
comparison are outside this change.

## Observable results

Compare Ares with both Native references on Linux. The two malformed inputs
in `tests/parity/model-load/` are hand-authored fixtures. `truncated.3mf`
ends inside a ZIP local header. `incomplete-model.3mf` is a readable package
whose `3D/3dmodel.model` ends inside the opening tag.

| Action | Input | Expected shell exit and report code |
| --- | --- | --- |
| Unsliced `--export-3mf` | Truncated ZIP | 250 / −6 |
| `--slice 1 --export-3mf` | Incomplete model | 250 / −6 |
| `--slice 1 --outputdir` | Truncated ZIP | 250 / −6 |
| `--export-settings` | Incomplete model | 250 / −6 |

Each failure leaves only the report among the requested outputs. The
unchanged `tests/parity/mesh-edge-pairing/cube-control.3mf` must produce
nonempty output and report 0 on each route. A nonempty directory at the
archive destination must still give 243 / −13 with its sentinel intact.
