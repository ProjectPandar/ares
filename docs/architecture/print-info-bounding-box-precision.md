# Double-precision bounding box size in `ModelObject::print_info`

- **Upstream source:** `OrcaSlicer/src/libslic3r/Model.cpp:2564-2603` (`ModelObject::print_info`), `OrcaSlicer/src/libslic3r/TriangleMesh.cpp:54-60` (`update_bounding_box`), `OrcaSlicer/src/libslic3r/TriangleMesh.hpp` (`TriangleMesh::bounding_box`)
- **Ares destination:** `crates/ares-core/src/project/domain/print_info.rs` (`mesh_stats`)

## Upstream behavior

`ModelObject::print_info` queries the raw mesh bounding box as `BoundingBoxf3` (`Vec3d` / `f64` min and max promoted from `m_stats.min`/`m_stats.max`) and computes `Vec3d size = bb.size()` (`bb.max - bb.min`) in `f64` before formatting `size_x`, `size_y`, `size_z`, `min_*`, and `max_*` with fixed 6-decimal precision.

## Ares discrepancy and fix

`mesh_stats` in `crates/ares-core/src/project/domain/print_info.rs` previously accumulated `min` and `max` and computed `size = [max[0] - min[0], ...]` in `f32`. For coordinates such as `min_y = 9.138266_f32` and `max_y = 58.860577_f32` (`OrcaSlicer/tests/data/frog_legs.obj`), `f32` subtraction rounds to `49.722313`, whereas upstream `f64` subtraction yields `49.722311`.

Promote each vertex coordinate to `f64` inside `mesh_stats` so `min`, `max`, and `size` match `BoundingBoxf3` (`Vec3d`) precision.

## Deferred adjacent scope

Caching pre-centering `OBJ` `its_volume` (`OBJ.cpp:221`, `extruder_idler.obj`) is deferred to coordinate cleanly with `ProjectMesh` volume caching in `project/domain/mesh.rs`.

## Verification

Dual-lane (`official` and `seeded`) `--info` parity tests in `crates/ares-cli/tests/orca_parity/cli_info.rs` covering both a self-contained synthetic OBJ with `y ∈ [9.138266, 58.860577]` and `OrcaSlicer/tests/data/frog_legs.obj`.
