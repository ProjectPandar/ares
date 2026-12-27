# Pre-Centering OBJ Mesh Volume Preservation

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/OBJ.cpp:221-235` (`load_obj`): constructs `TriangleMesh(std::move(its))`, which computes `m_stats.volume = its_volume(its)` on the uncentered OBJ vertex coordinates before flipping negative-volume meshes (`meshptr->flip_triangles()` negates `m_stats.volume`).
- `OrcaSlicer/src/libslic3r/Model.cpp:2793-2808` (`ModelVolume::center_geometry_after_creation`): translates the mesh by `-center` via `TriangleMesh::transform`.
- `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:353-363` (`TriangleMesh::transform`): multiplies `m_stats.volume` by the linear determinant (`1.0` for pure translation), so centering never recomputes `m_stats.volume` in floating point after shifting vertex coordinates.
- `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:1479-1495` (`its_volume`): evaluates `C.squaredNorm()` as `x + (y + z)`, `C.normalized()` via componentwise division `C / C.norm()`, and `normal.dot(triangle[0] - p0)` as `(x + y) + z`.
- `OrcaSlicer/src/libslic3r/Model.cpp:2564-2603` (`ModelObject::print_info`): prints `volume` from `TriangleMesh::volume()` (`m_stats.volume`), scaled by the instance/volume transform determinant.

## Rust Destination

- `crates/ares-core/src/project/obj.rs` (`load`): after `indexed_winding::flip_if_negative` and before `ProjectVolume::indexed_model_part` centers `positions`, compute `crate::its_volume::its_volume(&positions, triangles.iter().copied())` and store it in `volume.mesh.stats_volume`.
- `crates/ares-core/src/project/domain/mesh.rs` (`ProjectVolume::set_stats_volume`, `ProjectMesh::stats_volume`): exposes a crate-internal setter for cached volume and returns it on `--info` (and scales it under `--convert-unit` via `scale_stats_volume`).
- `crates/ares-core/src/its_volume.rs` (`its_volume`): matches Eigen's `squaredNorm()` (`x + (y + z)`), `normalized()` (`component / length`), and `normal.dot(triangle[0] - p0)` (`(x + y) + z`) evaluation order.

## Included Behavior

- Preserves pre-centering `f32` `its_volume` on OBJ import so `--info` and `--info --orient 1` match OrcaSlicer's `volume = ...` output down to the last printed decimal digit (including meshes with large coordinate offsets such as `extruder_idler.obj`).

## Deferred Behavior

- Pre-centering volume caching for other mesh importers (`.stl`, `.amf`, `.3mf`) is outside this slice because those paths already pass existing parity checks.
- Existing `ProjectVolume::indexed_model_part` centering layout remains the temporary compatibility shell until unified with `TriangleMesh` construction.
