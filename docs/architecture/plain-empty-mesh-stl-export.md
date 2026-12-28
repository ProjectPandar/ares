# Empty plain 3MF object STL export

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/STL.cpp:43-63`: `store_stl` calls `TriangleMesh::write_binary` for every model object without rejecting an empty triangle mesh; the binary writer emits the 80-byte header and a zero `uint32` triangle count (84 bytes) and returns success.
- `Model.cpp:3650-3660` / CLI `OrcaSlicer.cpp:8332-8370`: the export loops over the loaded model objects, so a plain 3MF object with no triangles still produces one 84-byte STL artifact for `--export-stl` and `--export-stls`.

## Rust Destination Boundary
- `crates/ares-core/src/project/export_stl/geometry/mesh.rs::Mesh::plain`: accepts an empty vertex/face set instead of returning `empty STL export mesh`; the grounding pass skips the empty vertex set.
- `crates/ares-core/src/project/export_stl/helpers.rs::write_binary`: already writes the 80-byte header plus zero face count when `faces` is empty, so no writer change is needed.

## Included and Deferred Behavior
- **Included:** Plain 3MF objects without triangles on `--export-stl` and `--export-stls`; output filename and 84-byte content match Native, exit code 0.
- **Deferred:** Unchanged rejection of empty STL input files by the STL reader (`load_stl`).

## Verification
Public-API parity test exports an empty-mesh plain 3MF through both `--export-stl` and `--export-stls` and compares status, streams, artifact paths and the 84-byte binary STL against Native in both lanes.
