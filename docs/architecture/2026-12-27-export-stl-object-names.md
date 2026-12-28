# STL Export Object and Input Filename Parity

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:8440-8476` (`CLI::output_filepath`): builds `obj_<index>_<object.name or input_file>.stl` with no character validation or sanitization.
- `OrcaSlicer/src/OrcaSlicer.cpp:8480-8496`: creates only the STL output directory when it is missing; it never creates directories from an object name.
- `OrcaSlicer/src/libslic3r/Format/STL.cpp:43-51` (`store_stl`): ignores a failed binary write and returns success.
- `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:1793-1799` (`its_write_stl_binary`): logs `its_write_stl_binary: Couldn't open <path> for writing` when the file cannot be opened.

## Rust Destination

- `crates/ares-core/src/project/export_stl/geometry/saved.rs` and `geometry.rs`: stop rejecting saved/plain 3MF object names through `leaf_name`; pass names through unchanged.
- `crates/ares-core/src/project/export_stl/arranged.rs` and `crates/ares-core/src/project/export_stl.rs`: stop rejecting source basenames through `leaf_name`; input files such as `a:b.stl` keep the basename Native exports.
- `crates/ares-cli/src/export_stl.rs`: before opening each artifact, skip any filename containing a platform path separator (`std::path::is_separator`) without touching the filesystem, logging the same failed-open message; never create folders from object names.
- `crates/ares-core/src/project/export_stl/helpers.rs`: remove the obsolete `leaf_name` helper once no caller uses it.

## Included Behavior

- Saved 3MF object names `dir\part`, `a:b`, `a*b` write the literal Native filename on the host platform.
- Saved object names containing the platform separator (`a/b`, `../../x` on Unix; `a\b` on Windows) create no file, exit 0, and leave the result report succeeding.
- A fresh STL input named `a:b.stl` exports the same `obj_1_a:b.stl` as Native.

## Deferred Behavior

- Output directory creation failure diagnostics and existing non-directory output paths are handled in the following slice.
- Native's Boost filesystem error text for directory creation failures is not replicated byte-for-byte; the diagnostic keeps the `output_filepath: failed to create output directory ...` prefix.
