# 3MF component cycles are model-load failures

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) rejects cyclic
component graphs while expanding a model object's component references in
`_BBS_3MF_Importer::_generate_current_object_list`
(`Format/bbs_3mf.cpp:5171-5209`). The work list is bounded by
`max_components`; exceeding it records
`invalid 3mf: cyclic or too many component references` and returns false,
which fails the 3MF model read. `Model::read_from_file` then throws
`Loading of a model file failed.` (`Model.cpp:542-558`) and the CLI reports
`CLI_DATA_FILE_ERROR` -6 (exit 250) with the input path and that message
(`OrcaSlicer.cpp:1758-1762,1999-2002`).

Ares detects cyclic component graphs earlier in
`project/load/assemble/component_graph.rs::validate_component_cycles`, but
returns `SliceError::InvalidInput("component graph contains a cycle")`.
`assemble::project_domain` propagates it without wrapping it as a model-load
failure, so the CLI emits the legacy `Error: invalid project model graph:
component graph contains a cycle` with exit 1 instead of the standard model
read failure.

The Rust destination is `project/load/assemble/component_graph.rs` (with the
existing `assemble.rs` invocation): keep the cycle and self-reference check,
but return the model-load failure error shape so the CLI maps it through the
same `CLI_DATA_FILE_ERROR` -6 path as Native (path-prefixed
`Loading of a model file failed.`, `run found error, return -6, exit...`, and
the standard `result.json`). The internal graph diagnostic remains available
as the wrapped error detail.

Included: direct self references and cycles across several objects, all CLI
routes that load a saved 3MF model, producing Native's exit 250, stdout,
stderr, output inventory, and `result.json`.

Deferred: the other 638 slices (version ordering is already in place before
this slice; literal relationships and case-insensitive lookup are complete).
Tests construct a valid plain 3MF with a one-object self reference and with a
three-object cycle (`1 -> 2 -> 3 -> 1`) and compare `--info`, `--export-stl`,
`--export-3mf`, and `--slice` against live OrcaSlicer in both lanes.
