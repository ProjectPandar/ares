# STL Export Output Folder Handling

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:8480-8496` (`CLI::output_filepath`): checks `exists(subdir_path)` before creating the STL directory; a creation failure logs `output_filepath: failed to create output directory <subdir>: <error>` and returns an empty path.
- `OrcaSlicer/src/OrcaSlicer.cpp:8353-8356` (`CLI::export_models`): an empty path prints `Could not create output directory for STL export` to stderr and returns false, which `OrcaSlicer.cpp:6401-6404` maps to exit 245 (`CLI_EXPORT_STL_ERROR`) with result code -11 and error string `Failed exporting STL files.`.
- `OrcaSlicer/src/libslic3r/Format/STL.cpp:43-51` and `TriangleMesh.cpp:1793-1799`: when `subdir_path` already exists as a plain file, the existence check succeeds, directory creation is skipped, `its_write_stl_binary` fails to open the nested path (logging `its_write_stl_binary: Couldn't open ... for writing`), and `store_stl` still returns success, so the run exits 0 and writes only `result.json`.

## Rust Destination

- `crates/ares-cli/src/export_stl/output.rs`: new module holding artifact directory resolution and binary STL writes extracted from `crates/ares-cli/src/export_stl.rs` to keep every source file under 400 LOC.
- `crates/ares-cli/src/export_stl/output.rs` (`write_artifacts`): only call `create_dir_all` when the directory does not exist; on failure log the `output_filepath` diagnostic and return the directory failure; keep the existing separator/failed-open path skip.
- `crates/ares-cli/src/failure/export.rs` (`CliFailure::stl_export_output_directory`): return code -11, error string `Failed exporting STL files.`, and exact stderr `Could not create output directory for STL export`.

## Included Behavior

- `--outputdir out` with `out` blocked by a plain file: exit 245, stderr `Could not create output directory for STL export`, and an `output_filepath: failed to create output directory out/stl: ...` line in the debug log.
- `out/stl` already existing as a plain file: exit 0, empty stderr, no STL artifact written, and a success result report.
- A writable report path still records `return_code: -11` and `error_string: "Failed exporting STL files."` on output-directory failure.

## Deferred Behavior

- The exact Boost.Filesystem suffix after `output_filepath: failed to create output directory <dir>:` is platform-dependent; Ares logs the prefix plus its native filesystem error text.
- Other export routes keep their existing directory creation handling.
